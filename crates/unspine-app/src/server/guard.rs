//! Public-deployment admission guard: Cloudflare/proxy-aware client IP extraction,
//! per-IP daily & concurrency quotas, global concurrency cap, UTC daily spend budget,
//! and fast PDF page-count validation.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use axum::http::HeaderMap;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::{Mutex, Notify, Semaphore};
use unspine_core::{AppError, ServerConfig};
use uuid::Uuid;

/// Process-wide bound on concurrent heavy upload decode/parse tasks (image packing
/// and PDF page counting) so simultaneous large uploads cannot OOM the container.
pub(crate) static UPLOAD_DECODE_SEMAPHORE: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(2)));
pub(crate) const UPLOAD_DECODE_PERMIT_TIMEOUT: Duration = Duration::from_secs(30);

/// Acquire an owned permit from `semaphore` and move it INSIDE `tokio::task::spawn_blocking`
/// so aborting or dropping the caller's async future (e.g. HTTP client disconnect) cannot
/// release the permit before the blocking thread finishes its work.
pub(crate) async fn run_blocking_with_decode_permit<F, T>(
    semaphore: &Arc<Semaphore>,
    timeout: Duration,
    busy_message: &'static str,
    f: F,
) -> Result<T, AppError>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let permit = match tokio::time::timeout(timeout, Arc::clone(semaphore).acquire_owned()).await {
        Ok(Ok(permit)) => permit,
        Ok(Err(_)) => {
            return Err(AppError::Other("upload decode limiter unavailable".into()));
        }
        Err(_) => {
            return Err(AppError::RateLimited {
                status: 429,
                retry_after_secs: Some(15),
                message: busy_message.into(),
            });
        }
    };
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        f()
    })
    .await
    .map_err(|err| AppError::Other(format!("upload decode task failed: {err}")))
}

tokio::task_local! {
    /// Per-request canonical client IP passed into `PipelineEngine::submit_sample_with_owner`
    /// without altering the frozen `EngineHandle` trait signature.
    pub(crate) static REQUEST_CLIENT_IP: String;
}

/// Format USD amounts with 4 decimals for small budgets (`< $0.10`) so `$0.001` never prints as `$0.00`.
pub(crate) fn format_usd(amount: f64) -> String {
    if amount > 0.0 && amount < 0.10 {
        format!("${amount:.4}")
    } else {
        format!("${amount:.2}")
    }
}

/// Returns `true` when `ip` belongs to a loopback or private/CGNAT proxy range
/// (safe to trust reverse-proxy headers from Cloudflare Tunnel / k3s ingress).
pub fn is_trusted_proxy_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_v4(v4),
        IpAddr::V6(v6) => is_private_v6(v6),
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        // Carrier-Grade NAT / Tailscale / tunnel proxy CIDR 100.64.0.0/10
        || (o[0] == 100 && (o[1] & 0b1100_0000) == 64)
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_private_v4(v4);
    }
    let seg0 = ip.segments()[0];
    ip.is_loopback()
        // Unique Local Addresses fc00::/7
        || (seg0 & 0xfe00) == 0xfc00
        // Link-local fe80::/10
        || (seg0 & 0xffc0) == 0xfe80
}

/// Extract the canonical client IP string.
///
/// Only honors `CF-Connecting-IP` (and leftmost `X-Forwarded-For` as secondary fallback) when
/// `trust_proxy_headers` is explicitly enabled AND the TCP peer is a loopback/private proxy IP.
pub fn extract_client_ip(
    headers: &HeaderMap,
    peer: Option<SocketAddr>,
    trust_proxy_headers: bool,
) -> String {
    let peer_ip = peer.map(|s| s.ip());
    let peer_trusted = peer_ip.is_some_and(is_trusted_proxy_ip);
    if trust_proxy_headers && peer_trusted {
        if let Some(cf) = headers
            .get("cf-connecting-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<IpAddr>().ok())
        {
            return cf.to_string();
        }
        if let Some(xff) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse::<IpAddr>().ok())
        {
            return xff.to_string();
        }
    }
    peer_ip
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

/// Fast PDF page count check in memory before admitting a job or touching any AI provider.
pub fn count_pdf_pages_fast(bytes: &[u8]) -> Result<u32, AppError> {
    unspine_pdf::inspect::count_pdf_pages_mem(bytes)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DailyBudgetFile {
    utc_day: String,
    spent_usd: f64,
    #[serde(default)]
    ip_jobs: HashMap<String, u32>,
    #[serde(default)]
    ip_free_jobs: HashMap<String, u32>,
    #[serde(default)]
    ip_chat_turns: HashMap<String, u32>,
}

#[derive(Debug)]
struct GuardState {
    utc_day: String,
    day_salt: [u8; 32],
    daily_spent_usd: f64,
    daily_reserved_usd: f64,
    ip_daily_jobs: HashMap<String, u32>,
    ip_daily_free_jobs: HashMap<String, u32>,
    ip_chat_turns: HashMap<String, u32>,
    /// Strictly in-memory session-keyed chat turn counts (never persisted to disk).
    session_chat_turns: HashMap<String, u32>,
    /// `job_id` -> `(client_ip, is_free_tier)` so rollback decrements the matching daily counter.
    active_by_job: HashMap<String, (String, bool)>,
    active_by_ip: HashMap<String, HashSet<String>>,
}

/// Token returned by `try_admit_chat_turn` and finalized via `reconcile_chat_turn`.
#[derive(Debug, Clone)]
pub struct ChatTurnReservation {
    pub ip_key: String,
    pub session_key: Option<String>,
    pub reserved_usd: f64,
    pub count_turn: bool,
}

fn fresh_day_salt() -> [u8; 32] {
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let mut salt = [0u8; 32];
    salt[..16].copy_from_slice(a.as_bytes());
    salt[16..].copy_from_slice(b.as_bytes());
    salt
}

/// Derive a non-reversible, per-UTC-day salted bucket key for a client IP.
/// Never stores or persists raw IP strings in memory dumps or `daily_budget.json`.
fn hash_client_ip(day_salt: &[u8; 32], client_ip: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"unspine-ip-v1:");
    hasher.update(day_salt);
    hasher.update(b":");
    hasher.update(client_ip.trim().as_bytes());
    let digest = hasher.finalize();
    let hex_str = hex::encode(&digest[..8]);
    format!("h_{hex_str}")
}

/// Shared admission, daily-budget, and concurrency guard for public server operation.
pub struct AdmissionGuard {
    state: Mutex<GuardState>,
    budget_file: PathBuf,
    idle_notify: Notify,
}

impl AdmissionGuard {
    pub fn new(data_dir: &Path) -> Self {
        let today = current_utc_day();
        let budget_file = data_dir.join("daily_budget.json");
        let mut daily_spent_usd = 0.0;
        let mut ip_daily_jobs = HashMap::new();
        let mut ip_daily_free_jobs = HashMap::new();
        let mut ip_chat_turns = HashMap::new();
        if let Ok(raw) = std::fs::read_to_string(&budget_file)
            && let Ok(parsed) = serde_json::from_str::<DailyBudgetFile>(&raw)
            && parsed.utc_day == today
        {
            daily_spent_usd = parsed.spent_usd.max(0.0);
            // Only keep already-hashed bucket keys (`h_...`); drop any legacy plaintext IPs.
            ip_daily_jobs = parsed
                .ip_jobs
                .into_iter()
                .filter(|(k, _)| k.starts_with("h_"))
                .collect();
            ip_daily_free_jobs = parsed
                .ip_free_jobs
                .into_iter()
                .filter(|(k, _)| k.starts_with("h_"))
                .collect();
            ip_chat_turns = parsed
                .ip_chat_turns
                .into_iter()
                .filter(|(k, _)| k.starts_with("h_"))
                .collect();
        }
        Self {
            state: Mutex::new(GuardState {
                utc_day: today,
                day_salt: fresh_day_salt(),
                daily_spent_usd,
                daily_reserved_usd: 0.0,
                ip_daily_jobs,
                ip_daily_free_jobs,
                ip_chat_turns,
                session_chat_turns: HashMap::new(),
                active_by_job: HashMap::new(),
                active_by_ip: HashMap::new(),
            }),
            budget_file,
            idle_notify: Notify::new(),
        }
    }

    fn rollover_if_needed(&self, st: &mut GuardState) {
        let today = current_utc_day();
        if st.utc_day != today {
            st.utc_day = today;
            st.day_salt = fresh_day_salt();
            st.daily_spent_usd = 0.0;
            st.daily_reserved_usd = 0.0;
            st.ip_daily_jobs.clear();
            st.ip_daily_free_jobs.clear();
            st.ip_chat_turns.clear();
            st.session_chat_turns.clear();
            self.persist_locked(st);
        }
    }

    fn persist_locked(&self, st: &GuardState) {
        if let Some(parent) = self.budget_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let payload = DailyBudgetFile {
            utc_day: st.utc_day.clone(),
            spent_usd: st.daily_spent_usd,
            ip_jobs: st.ip_daily_jobs.clone(),
            ip_free_jobs: st.ip_daily_free_jobs.clone(),
            ip_chat_turns: st.ip_chat_turns.clone(),
        };
        if let Ok(bytes) = serde_json::to_vec_pretty(&payload) {
            let tmp = self.budget_file.with_extension("json.tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &self.budget_file);
            }
        }
    }

    fn check_admission_locked(
        st: &GuardState,
        cfg: &ServerConfig,
        ip_key: &str,
        requested_jobs: usize,
        check_budget: bool,
    ) -> Result<(), AppError> {
        let is_free = !check_budget;
        if check_budget
            && cfg.daily_budget_usd > 0.0
            && st.daily_spent_usd + st.daily_reserved_usd >= cfg.daily_budget_usd
        {
            return Err(AppError::BudgetCapHit {
                spent_usd: st.daily_spent_usd,
                cap_usd: cfg.daily_budget_usd,
            });
        }

        let active_total = st.active_by_job.len() as u32;
        if cfg.max_concurrent_jobs > 0
            && active_total.saturating_add(requested_jobs as u32) > cfg.max_concurrent_jobs
        {
            return Err(AppError::RateLimited {
                status: 429,
                retry_after_secs: Some(15),
                message: format!(
                    "server_busy: Server is currently processing {active_total}/{} concurrent conversion job(s). Please retry shortly.",
                    cfg.max_concurrent_jobs
                ),
            });
        }

        let ip_active = st
            .active_by_ip
            .get(ip_key)
            .map(|s| s.len() as u32)
            .unwrap_or(0);
        if cfg.ip_max_concurrent_jobs > 0
            && ip_active.saturating_add(requested_jobs as u32) > cfg.ip_max_concurrent_jobs
        {
            return Err(AppError::RateLimited {
                status: 429,
                retry_after_secs: Some(15),
                message: format!(
                    "ip_concurrency_limit: You already have {ip_active} active conversion(s) (limit: {} at a time).",
                    cfg.ip_max_concurrent_jobs
                ),
            });
        }

        if is_free {
            let ip_free_today = st.ip_daily_free_jobs.get(ip_key).copied().unwrap_or(0);
            if cfg.ip_max_free_jobs_per_day > 0
                && ip_free_today.saturating_add(requested_jobs as u32)
                    > cfg.ip_max_free_jobs_per_day
            {
                return Err(AppError::RateLimited {
                    status: 429,
                    retry_after_secs: Some(60),
                    message: format!(
                        "ip_free_daily_limit: Daily sample/preview limit reached ({ip_free_today}/{} jobs today). Resets at 00:00 UTC.",
                        cfg.ip_max_free_jobs_per_day
                    ),
                });
            }
        } else {
            let ip_today = st.ip_daily_jobs.get(ip_key).copied().unwrap_or(0);
            if cfg.ip_max_jobs_per_day > 0
                && ip_today.saturating_add(requested_jobs as u32) > cfg.ip_max_jobs_per_day
            {
                return Err(AppError::RateLimited {
                    status: 429,
                    retry_after_secs: Some(60),
                    message: format!(
                        "ip_daily_limit: Daily conversion limit reached ({ip_today}/{} jobs today). Resets at 00:00 UTC.",
                        cfg.ip_max_jobs_per_day
                    ),
                });
            }
        }

        Ok(())
    }

    /// Check daily budget (when `check_budget`), global concurrency, per-IP concurrency, and per-IP daily quota.
    /// Does not reserve job IDs yet; prefer `try_admit_jobs_with_options` for race-free admission.
    pub async fn check_admission_with_options(
        &self,
        cfg: &ServerConfig,
        client_ip: &str,
        requested_jobs: usize,
        check_budget: bool,
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);
        let ip_key = hash_client_ip(&st.day_salt, client_ip);
        Self::check_admission_locked(&st, cfg, &ip_key, requested_jobs, check_budget)
    }

    /// Check daily budget, global concurrency, per-IP concurrency, and per-IP daily quota.
    /// Does not reserve job IDs yet; prefer `try_admit_jobs` for race-free admission.
    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn check_admission(
        &self,
        cfg: &ServerConfig,
        client_ip: &str,
        requested_jobs: usize,
    ) -> Result<(), AppError> {
        self.check_admission_with_options(cfg, client_ip, requested_jobs, true)
            .await
    }

    /// Atomically verify admission limits (using the separate free daily quota and skipping
    /// monetary budget when `check_budget == false` for zero-cost dry-run/replay jobs while STILL
    /// enforcing concurrency limits) and register all `job_ids` under one mutex lock.
    pub async fn try_admit_jobs_with_options(
        &self,
        cfg: &ServerConfig,
        client_ip: &str,
        job_ids: &[String],
        check_budget: bool,
    ) -> Result<(), AppError> {
        let is_free = !check_budget;
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);
        let ip_key = hash_client_ip(&st.day_salt, client_ip);
        Self::check_admission_locked(&st, cfg, &ip_key, job_ids.len(), check_budget)?;
        for job_id in job_ids {
            st.active_by_job
                .insert(job_id.clone(), (ip_key.clone(), is_free));
            st.active_by_ip
                .entry(ip_key.clone())
                .or_default()
                .insert(job_id.clone());
            if is_free {
                *st.ip_daily_free_jobs.entry(ip_key.clone()).or_insert(0) += 1;
            } else {
                *st.ip_daily_jobs.entry(ip_key.clone()).or_insert(0) += 1;
            }
        }
        self.persist_locked(&st);
        Ok(())
    }

    /// Atomically verify admission limits and register all `job_ids` under one mutex lock
    /// so simultaneous uploads cannot exceed concurrency or daily limits (no TOCTOU race).
    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn try_admit_jobs(
        &self,
        cfg: &ServerConfig,
        client_ip: &str,
        job_ids: &[String],
    ) -> Result<(), AppError> {
        self.try_admit_jobs_with_options(cfg, client_ip, job_ids, true)
            .await
    }

    /// Roll back admitted slots and daily counts when job creation fails after `try_admit_jobs`.
    pub async fn rollback_admitted_jobs(&self, job_ids: &[String]) {
        let mut st = self.state.lock().await;
        let mut changed = false;
        for job_id in job_ids {
            if let Some((ip, is_free)) = st.active_by_job.remove(job_id) {
                if let Some(set) = st.active_by_ip.get_mut(&ip) {
                    set.remove(job_id);
                    if set.is_empty() {
                        st.active_by_ip.remove(&ip);
                    }
                }
                let counter_map = if is_free {
                    &mut st.ip_daily_free_jobs
                } else {
                    &mut st.ip_daily_jobs
                };
                if let Some(cnt) = counter_map.get_mut(&ip) {
                    *cnt = cnt.saturating_sub(1);
                }
                changed = true;
            }
        }
        let now_idle = st.active_by_job.is_empty();
        if changed {
            self.persist_locked(&st);
        }
        drop(st);
        if now_idle {
            self.idle_notify.notify_waiters();
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn register_active_job(&self, job_id: &str, client_ip: &str) {
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);
        let ip_key = hash_client_ip(&st.day_salt, client_ip);
        st.active_by_job
            .insert(job_id.to_string(), (ip_key.clone(), false));
        st.active_by_ip
            .entry(ip_key.clone())
            .or_default()
            .insert(job_id.to_string());
        *st.ip_daily_jobs.entry(ip_key).or_insert(0) += 1;
        self.persist_locked(&st);
    }

    pub async fn finish_active_job(&self, job_id: &str) {
        let mut st = self.state.lock().await;
        if let Some((ip, _)) = st.active_by_job.remove(job_id)
            && let Some(set) = st.active_by_ip.get_mut(&ip)
        {
            set.remove(job_id);
            if set.is_empty() {
                st.active_by_ip.remove(&ip);
            }
        }
        let now_idle = st.active_by_job.is_empty();
        drop(st);
        if now_idle {
            self.idle_notify.notify_waiters();
        }
    }

    /// Deterministically wait until zero jobs remain active in the guard (zero sleep polling).
    #[cfg(test)]
    pub async fn wait_until_idle(&self) {
        loop {
            let notified = self.idle_notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                let st = self.state.lock().await;
                if st.active_by_job.is_empty() {
                    return;
                }
            }
            notified.await;
        }
    }

    /// Atomically reserve estimated spend against the daily UTC budget before dispatching
    /// concurrent provider calls. Returns `false` if the cap would be exceeded.
    pub async fn try_reserve_budget(&self, daily_budget_usd: f64, estimated_usd: f64) -> bool {
        let est = if estimated_usd.is_finite() {
            estimated_usd.max(0.0)
        } else {
            0.0
        };
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);
        if daily_budget_usd > 0.0 {
            let committed = st.daily_spent_usd + st.daily_reserved_usd;
            if committed >= daily_budget_usd {
                return false;
            }
            if st.daily_reserved_usd > 0.0 && committed + est > daily_budget_usd {
                return false;
            }
        }
        st.daily_reserved_usd += est;
        true
    }

    /// Release a prior budget reservation and optionally add actual incurred spend.
    pub async fn reconcile_budget(&self, reserved_usd: f64, actual_usd: f64) {
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);
        if reserved_usd.is_finite() && reserved_usd > 0.0 {
            st.daily_reserved_usd = (st.daily_reserved_usd - reserved_usd).max(0.0);
        }
        if actual_usd.is_finite() && actual_usd > 0.0 {
            st.daily_spent_usd += actual_usd;
            self.persist_locked(&st);
        }
    }

    pub async fn record_spend(&self, usd: f64) {
        if !usd.is_finite() || usd <= 0.0 {
            return;
        }
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);
        st.daily_spent_usd += usd;
        self.persist_locked(&st);
    }

    pub async fn status_snapshot(&self) -> (f64, u32) {
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);
        (st.daily_spent_usd, st.active_by_job.len() as u32)
    }

    /// Atomically enforce per-job turns, daily IP + session turns, per-job chat budget,
    /// and UTC daily spend budget before executing a conversational edit turn.
    #[allow(clippy::too_many_arguments)]
    pub async fn try_admit_chat_turn(
        &self,
        cfg: &ServerConfig,
        client_ip: &str,
        session_key: Option<&str>,
        job_turns: u32,
        job_chat_spent_usd: f64,
        est_cost_usd: f64,
    ) -> Result<ChatTurnReservation, AppError> {
        let est = if est_cost_usd.is_finite() {
            est_cost_usd.max(0.0)
        } else {
            0.0
        };
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);

        if cfg.chat_max_turns_per_job > 0 && job_turns >= cfg.chat_max_turns_per_job {
            return Err(AppError::RateLimited {
                status: 429,
                retry_after_secs: Some(60),
                message: format!(
                    "chat_rate_limited: maximum {} chat turns per job reached",
                    cfg.chat_max_turns_per_job
                ),
            });
        }
        if cfg.chat_max_cost_usd_per_job > 0.0
            && job_chat_spent_usd + est > cfg.chat_max_cost_usd_per_job
        {
            return Err(AppError::BudgetCapHit {
                spent_usd: job_chat_spent_usd,
                cap_usd: cfg.chat_max_cost_usd_per_job,
            });
        }

        let ip_key = hash_client_ip(&st.day_salt, client_ip);
        let sess_key_owned = session_key.map(str::to_string);

        if cfg.public_mode && cfg.chat_max_turns_per_day > 0 {
            let ip_used = st.ip_chat_turns.get(&ip_key).copied().unwrap_or(0);
            if ip_used >= cfg.chat_max_turns_per_day {
                return Err(AppError::RateLimited {
                    status: 429,
                    retry_after_secs: Some(300),
                    message: "chat_rate_limited: daily chat turn limit reached".into(),
                });
            }
            if let Some(sk) = sess_key_owned.as_deref() {
                let s_used = st.session_chat_turns.get(sk).copied().unwrap_or(0);
                if s_used >= cfg.chat_max_turns_per_day {
                    return Err(AppError::RateLimited {
                        status: 429,
                        retry_after_secs: Some(300),
                        message: "chat_rate_limited: daily chat turn limit reached".into(),
                    });
                }
            }
        }

        if est > 0.0 && cfg.daily_budget_usd > 0.0 {
            let committed = st.daily_spent_usd + st.daily_reserved_usd;
            if committed >= cfg.daily_budget_usd || committed + est > cfg.daily_budget_usd {
                return Err(AppError::BudgetCapHit {
                    spent_usd: st.daily_spent_usd,
                    cap_usd: cfg.daily_budget_usd,
                });
            }
        }

        let count_turn = cfg.public_mode && cfg.chat_max_turns_per_day > 0;
        if count_turn {
            *st.ip_chat_turns.entry(ip_key.clone()).or_insert(0) += 1;
            if let Some(ref sk) = sess_key_owned {
                *st.session_chat_turns.entry(sk.clone()).or_insert(0) += 1;
            }
            self.persist_locked(&st);
        }
        st.daily_reserved_usd += est;

        Ok(ChatTurnReservation {
            ip_key,
            session_key: sess_key_owned,
            reserved_usd: est,
            count_turn,
        })
    }

    /// Release a chat turn reservation, record actual spend, and roll back daily turn counters
    /// if the turn failed before calling the provider (`committed == false`).
    pub async fn reconcile_chat_turn(
        &self,
        reservation: ChatTurnReservation,
        actual_usd: f64,
        committed: bool,
    ) {
        let mut st = self.state.lock().await;
        self.rollover_if_needed(&mut st);
        if reservation.reserved_usd.is_finite() && reservation.reserved_usd > 0.0 {
            st.daily_reserved_usd = (st.daily_reserved_usd - reservation.reserved_usd).max(0.0);
        }
        let mut dirty = false;
        if !committed && reservation.count_turn {
            if let Some(c) = st.ip_chat_turns.get_mut(&reservation.ip_key) {
                *c = c.saturating_sub(1);
                if *c == 0 {
                    st.ip_chat_turns.remove(&reservation.ip_key);
                }
                dirty = true;
            }
            if let Some(sk) = reservation.session_key.as_deref()
                && let Some(c) = st.session_chat_turns.get_mut(sk)
            {
                *c = c.saturating_sub(1);
                if *c == 0 {
                    st.session_chat_turns.remove(sk);
                }
            }
        }
        if actual_usd.is_finite() && actual_usd > 0.0 {
            st.daily_spent_usd += actual_usd;
            dirty = true;
        }
        if dirty {
            self.persist_locked(&st);
        }
    }
}

fn current_utc_day() -> String {
    Utc::now().format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn proxy_headers_trusted_only_when_enabled_and_peer_is_private() {
        let mut headers = HeaderMap::new();
        headers.insert("cf-connecting-ip", HeaderValue::from_static("203.0.113.42"));

        let public_peer: SocketAddr = "198.51.100.7:54321".parse().unwrap();
        let private_peer: SocketAddr = "10.42.0.5:54321".parse().unwrap();
        let loopback_peer: SocketAddr = "127.0.0.1:54321".parse().unwrap();

        // Disabled -> always ignores CF-Connecting-IP even from loopback.
        assert_eq!(
            extract_client_ip(&headers, Some(loopback_peer), false),
            "127.0.0.1"
        );
        // Enabled + public peer -> ignores spoofed CF-Connecting-IP!
        assert_eq!(
            extract_client_ip(&headers, Some(public_peer), true),
            "198.51.100.7"
        );
        // Enabled + private k3s/Cloudflare Tunnel peer -> uses CF-Connecting-IP.
        assert_eq!(
            extract_client_ip(&headers, Some(private_peer), true),
            "203.0.113.42"
        );
        // Malformed header falls back to peer IP.
        headers.insert(
            "cf-connecting-ip",
            HeaderValue::from_static("not-an-ip; drop table"),
        );
        assert_eq!(
            extract_client_ip(&headers, Some(private_peer), true),
            "10.42.0.5"
        );
    }

    #[tokio::test]
    async fn admission_guard_enforces_daily_budget_ip_and_global_limits() {
        let tmp = std::env::temp_dir().join(format!(
            "unspine_guard_test_{}",
            ulid::Ulid::generate().to_string().to_ascii_lowercase()
        ));
        let guard = AdmissionGuard::new(&tmp);
        let cfg = ServerConfig {
            daily_budget_usd: 1.0,
            max_concurrent_jobs: 2,
            ip_max_concurrent_jobs: 1,
            ip_max_jobs_per_day: 2,
            ..ServerConfig::default()
        };

        // 1st job for IP A admitted.
        assert!(guard.check_admission(&cfg, "203.0.113.1", 1).await.is_ok());
        guard.register_active_job("job_1", "203.0.113.1").await;

        // 2nd concurrent job for IP A rejected.
        let err = guard
            .check_admission(&cfg, "203.0.113.1", 1)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("ip_concurrency_limit"));

        // IP B admitted (active_total becomes 2).
        assert!(guard.check_admission(&cfg, "203.0.113.2", 1).await.is_ok());
        guard.register_active_job("job_2", "203.0.113.2").await;

        // IP C rejected by global concurrency cap (2/2).
        let err = guard
            .check_admission(&cfg, "203.0.113.3", 1)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("server_busy"));

        // Finish job_1 -> IP A can run its 2nd daily job, then hits daily quota.
        guard.finish_active_job("job_1").await;
        assert!(guard.check_admission(&cfg, "203.0.113.1", 1).await.is_ok());
        guard.register_active_job("job_3", "203.0.113.1").await;
        guard.finish_active_job("job_3").await;
        let err = guard
            .check_admission(&cfg, "203.0.113.1", 1)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("ip_daily_limit"));

        // Spend >= daily_budget_usd -> rejects fresh IP D too with BudgetCapHit (402).
        guard.finish_active_job("job_2").await;
        guard.record_spend(1.05).await;
        let err = guard
            .check_admission(&cfg, "203.0.113.4", 1)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::BudgetCapHit { .. }));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn atomic_budget_reservation_prevents_concurrent_overshoot() {
        let tmp = std::env::temp_dir().join(format!(
            "unspine_reserve_test_{}",
            ulid::Ulid::generate().to_string().to_ascii_lowercase()
        ));
        let guard = AdmissionGuard::new(&tmp);

        // Cap = $0.001, reserve = $0.0005 per page.
        assert!(guard.try_reserve_budget(0.001, 0.0005).await);
        assert!(guard.try_reserve_budget(0.001, 0.0005).await);
        // Third concurrent call must be denied while $0.001 is already reserved.
        assert!(!guard.try_reserve_budget(0.001, 0.0005).await);

        // Reconciling first reservation with $0.0006 actual leaves $0.0006 spent + $0.0005 reserved = $0.0011 >= $0.001.
        guard.reconcile_budget(0.0005, 0.0006).await;
        assert!(!guard.try_reserve_budget(0.001, 0.0005).await);

        // Releasing second reservation with $0.0001 actual leaves $0.0007 spent -> room for 1 more call.
        guard.reconcile_budget(0.0005, 0.0001).await;
        assert!(guard.try_reserve_budget(0.001, 0.0005).await);
        assert_eq!(format_usd(0.001), "$0.0010");
        assert_eq!(format_usd(10.0), "$10.00");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn try_admit_jobs_is_atomic_under_concurrency() {
        use std::sync::Arc;

        let tmp = std::env::temp_dir().join(format!(
            "unspine_admit_race_{}",
            ulid::Ulid::generate().to_string().to_ascii_lowercase()
        ));
        let guard = Arc::new(AdmissionGuard::new(&tmp));
        let cfg = ServerConfig {
            max_concurrent_jobs: 2,
            ip_max_concurrent_jobs: 2,
            ip_max_jobs_per_day: 5,
            ..ServerConfig::default()
        };

        let mut handles = Vec::new();
        for i in 0..8usize {
            let g = Arc::clone(&guard);
            let c = cfg.clone();
            handles.push(tokio::spawn(async move {
                g.try_admit_jobs(&c, "127.0.0.1", &[format!("job_{i}")])
                    .await
            }));
        }
        let mut ok_count = 0usize;
        let mut err_count = 0usize;
        for h in handles {
            match h.await.expect("join") {
                Ok(()) => ok_count += 1,
                Err(_) => err_count += 1,
            }
        }
        assert_eq!(ok_count, 2, "strictly 2 concurrent jobs must be admitted");
        assert_eq!(err_count, 6);
        let (_, active) = guard.status_snapshot().await;
        assert_eq!(active, 2);

        // Rollback frees slot and restores daily count.
        guard.rollback_admitted_jobs(&["job_0".to_string()]).await;
        let (_, active_after) = guard.status_snapshot().await;
        assert_eq!(active_after, 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn daily_budget_persists_salted_ip_hashes_never_plaintext_ips() {
        let tmp = std::env::temp_dir().join(format!(
            "unspine_ip_hash_test_{}",
            ulid::Ulid::generate().to_string().to_ascii_lowercase()
        ));
        let guard = AdmissionGuard::new(&tmp);
        let cfg = ServerConfig {
            max_concurrent_jobs: 4,
            ip_max_concurrent_jobs: 2,
            ip_max_jobs_per_day: 2,
            ..ServerConfig::default()
        };
        guard
            .try_admit_jobs(&cfg, "203.0.113.42", &["job_a".to_string()])
            .await
            .expect("admit 1");
        guard
            .try_admit_jobs(&cfg, "203.0.113.42", &["job_b".to_string()])
            .await
            .expect("admit 2");
        // Third job for the same IP must still hit the per-IP daily quota via its salted hash.
        let err = guard
            .try_admit_jobs(&cfg, "203.0.113.42", &["job_c".to_string()])
            .await
            .unwrap_err();
        assert!(err.to_string().contains("ip_concurrency_limit") || err.to_string().contains("ip_daily_limit"));

        let persisted = std::fs::read_to_string(tmp.join("daily_budget.json"))
            .expect("daily_budget.json persisted");
        assert!(
            !persisted.contains("203.0.113.42"),
            "raw client IP must never appear on disk: {persisted}"
        );
        assert!(
            persisted.contains("\"h_"),
            "expected salted hash key in daily_budget.json: {persisted}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn zero_cost_admission_skips_budget_only_while_enforcing_ip_and_concurrency() {
        let tmp = std::env::temp_dir().join(format!(
            "unspine_zero_cost_guard_{}",
            ulid::Ulid::generate().to_string().to_ascii_lowercase()
        ));
        let guard = AdmissionGuard::new(&tmp);
        let cfg = ServerConfig {
            daily_budget_usd: 0.01,
            max_concurrent_jobs: 2,
            ip_max_concurrent_jobs: 1,
            ip_max_jobs_per_day: 2,
            ..ServerConfig::default()
        };

        // Exhaust daily monetary budget completely.
        guard.record_spend(1.0).await;

        // Live admission (check_budget=true) fails with BudgetCapHit.
        let live_err = guard
            .try_admit_jobs_with_options(&cfg, "203.0.113.50", &["live_1".into()], true)
            .await
            .expect_err("live job must hit daily budget");
        assert!(matches!(live_err, AppError::BudgetCapHit { .. }));

        // Dry-run / replay admission (check_budget=false) skips ONLY budget check and succeeds!
        guard
            .try_admit_jobs_with_options(&cfg, "203.0.113.50", &["dry_1".into()], false)
            .await
            .expect("zero-cost job allowed when only budget is exhausted");

        // Second concurrent zero-cost job from same IP MUST STILL be rejected by ip_concurrency_limit!
        let conc_err = guard
            .try_admit_jobs_with_options(&cfg, "203.0.113.50", &["dry_2".into()], false)
            .await
            .expect_err("zero-cost job must still enforce ip concurrency limit");
        assert!(conc_err.to_string().contains("ip_concurrency_limit"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn p1_3_free_daily_quota_isolated_from_paid_quota_and_enforces_concurrency() {
        let tmp = std::env::temp_dir().join(format!(
            "unspine_free_quota_{}",
            ulid::Ulid::generate().to_string().to_ascii_lowercase()
        ));
        let guard = AdmissionGuard::new(&tmp);
        let cfg = ServerConfig {
            daily_budget_usd: 3.0,
            max_concurrent_jobs: 2,
            ip_max_concurrent_jobs: 1,
            ip_max_jobs_per_day: 5,
            ip_max_free_jobs_per_day: 20,
            ..ServerConfig::default()
        };
        let ip = "203.0.113.88";

        // 1. Run 20 zero-cost jobs (samples / dry_run): all 20 succeed and do NOT burn paid quota.
        for i in 0..20u32 {
            let id = format!("free_{i}");
            guard
                .try_admit_jobs_with_options(&cfg, ip, std::slice::from_ref(&id), false)
                .await
                .unwrap_or_else(|e| panic!("free job {i} should succeed: {e}"));
            // Concurrent second free job still rejected by ip_concurrency_limit.
            if i == 0 {
                let conc = guard
                    .try_admit_jobs_with_options(&cfg, ip, &["free_conc".into()], false)
                    .await
                    .expect_err("concurrent free job must hit ip_concurrency_limit");
                assert!(conc.to_string().contains("ip_concurrency_limit"));
            }
            guard.finish_active_job(&id).await;
        }

        // 2. 21st zero-cost job hits ip_free_daily_limit (20/20).
        let free_cap_err = guard
            .try_admit_jobs_with_options(&cfg, ip, &["free_20".into()], false)
            .await
            .expect_err("21st free job must hit ip_free_daily_limit");
        assert!(
            free_cap_err.to_string().contains("ip_free_daily_limit"),
            "{free_cap_err}"
        );

        // 3. All 5 paid conversions for the same IP are STILL completely untouched!
        for i in 0..5u32 {
            let id = format!("paid_{i}");
            guard
                .try_admit_jobs_with_options(&cfg, ip, std::slice::from_ref(&id), true)
                .await
                .unwrap_or_else(|e| panic!("paid job {i} must remain untouched: {e}"));
            guard.finish_active_job(&id).await;
        }
        let paid_cap_err = guard
            .try_admit_jobs_with_options(&cfg, ip, &["paid_5".into()], true)
            .await
            .expect_err("6th paid job must hit ip_daily_limit");
        assert!(
            paid_cap_err.to_string().contains("ip_daily_limit"),
            "{paid_cap_err}"
        );

        // 4. Rollback on free job decrements free counter only.
        let ip2 = "203.0.113.89";
        let cfg_small = ServerConfig {
            ip_max_free_jobs_per_day: 1,
            ip_max_jobs_per_day: 1,
            ..cfg
        };
        guard
            .try_admit_jobs_with_options(&cfg_small, ip2, &["free_rb".into()], false)
            .await
            .expect("admit free_rb");
        guard.rollback_admitted_jobs(&["free_rb".into()]).await;
        guard
            .try_admit_jobs_with_options(&cfg_small, ip2, &["free_after_rb".into()], false)
            .await
            .expect("free quota restored after rollback");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn p1_3_client_abort_retains_decode_semaphore_until_blocking_finishes() {
        let sem = Arc::new(Semaphore::new(1));
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel::<()>();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();

        let sem_for_task = Arc::clone(&sem);
        let handler_task = tokio::spawn(async move {
            let _ = run_blocking_with_decode_permit(
                &sem_for_task,
                Duration::from_secs(5),
                "busy",
                move || {
                    let _ = entered_tx.send(());
                    let _ = release_rx.recv();
                    let _ = done_tx.send(());
                },
            )
            .await;
        });

        // Wait until the blocking thread is actively running inside `spawn_blocking`.
        entered_rx.await.expect("blocking task entered");
        assert_eq!(sem.available_permits(), 0);

        // Simulate HTTP client disconnect: abort the async handler task!
        handler_task.abort();
        let _ = handler_task.await;

        // Permit MUST remain held while the detached blocking work is still running!
        assert_eq!(
            sem.available_permits(),
            0,
            "aborting async handler must NOT release owned decode permit early"
        );
        assert!(
            Arc::clone(&sem).try_acquire_owned().is_err(),
            "second decode must stay blocked until first blocking thread finishes"
        );

        // Now allow the blocking work to finish and verify permit is released cleanly.
        release_tx.send(()).expect("release blocking thread");
        done_rx.await.expect("blocking thread completed");
        // Yield briefly until the `spawn_blocking` closure exits and drops `_permit`.
        let permit = tokio::time::timeout(Duration::from_secs(5), Arc::clone(&sem).acquire_owned())
            .await
            .expect("permit released after blocking task completes")
            .expect("semaphore open");
        drop(permit);
        assert_eq!(sem.available_permits(), 1);
    }
}
