//! AIMD concurrency controller and jittered retry helper.
//!
//! [`AimdLimiter`] starts at `initial_concurrency`, halves its limit on
//! HTTP `429`/`503` responses (honoring `Retry-After`), and recovers additively
//! after a configurable streak of consecutive successes. Backoff transitions
//! are broadcast as [`BackoffNotice`] values so the pipeline can forward them
//! directly to SSE `RateLimitBackoff` events.

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::{Notify, broadcast};
use tokio::time::Instant;
use unspine_core::error::Result;
use unspine_core::{AppError, JobEventKind};

static JITTER_SEQ: AtomicU64 = AtomicU64::new(0);

/// Emitted whenever [`AimdLimiter`] reacts to a rate-limit or overload signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackoffNotice {
    pub provider: String,
    pub wait_ms: u64,
    pub concurrency: usize,
}

impl BackoffNotice {
    /// Converts this notice into the canonical SSE event payload.
    pub fn into_event_kind(self) -> JobEventKind {
        JobEventKind::RateLimitBackoff {
            provider: self.provider,
            wait_ms: self.wait_ms,
            concurrency: self.concurrency,
        }
    }
}

#[derive(Debug)]
struct LimiterState {
    current_concurrency: usize,
    in_flight: usize,
    consecutive_successes: u32,
    backoff_until: Option<Instant>,
}

#[derive(Debug)]
struct LimiterInner {
    provider: String,
    min_concurrency: usize,
    max_concurrency: usize,
    recovery_streak_target: u32,
    default_backoff: Duration,
    state: Mutex<LimiterState>,
    notify: Notify,
    backoff_tx: broadcast::Sender<BackoffNotice>,
}

/// Owned concurrency permit released automatically on drop.
#[derive(Debug)]
pub struct AimdPermit {
    inner: Arc<LimiterInner>,
}

impl Drop for AimdPermit {
    fn drop(&mut self) {
        {
            let mut state = lock_unpoisoned(&self.inner.state);
            state.in_flight = state.in_flight.saturating_sub(1);
        }
        self.inner.notify.notify_waiters();
    }
}

/// Async AIMD concurrency controller shared across provider workers.
#[derive(Debug, Clone)]
pub struct AimdLimiter {
    inner: Arc<LimiterInner>,
}

impl AimdLimiter {
    /// Creates a new limiter with additive recovery after `recovery_streak_target`
    /// consecutive successes. Bounds are clamped safely so `min >= 1` and
    /// `min <= initial <= max`.
    pub fn new(
        provider: impl Into<String>,
        initial_concurrency: usize,
        min_concurrency: usize,
        max_concurrency: usize,
        recovery_streak_target: u32,
    ) -> Self {
        let min = min_concurrency.max(1);
        let max = max_concurrency.max(min);
        let initial = initial_concurrency.clamp(min, max);
        let (backoff_tx, _) = broadcast::channel(64);
        Self {
            inner: Arc::new(LimiterInner {
                provider: provider.into(),
                min_concurrency: min,
                max_concurrency: max,
                recovery_streak_target: recovery_streak_target.max(1),
                default_backoff: Duration::from_secs(1),
                state: Mutex::new(LimiterState {
                    current_concurrency: initial,
                    in_flight: 0,
                    consecutive_successes: 0,
                    backoff_until: None,
                }),
                notify: Notify::new(),
                backoff_tx,
            }),
        }
    }

    /// Returns the provider label attached to emitted [`BackoffNotice`] events.
    pub fn provider(&self) -> &str {
        &self.inner.provider
    }

    /// Returns the current allowed concurrency limit.
    pub fn current_concurrency(&self) -> usize {
        lock_unpoisoned(&self.inner.state).current_concurrency
    }

    /// Returns the number of permits currently checked out.
    pub fn in_flight(&self) -> usize {
        lock_unpoisoned(&self.inner.state).in_flight
    }

    /// Returns the remaining shared backoff duration, if any.
    pub fn backoff_remaining(&self) -> Option<Duration> {
        let until = lock_unpoisoned(&self.inner.state).backoff_until?;
        until.checked_duration_since(Instant::now())
    }

    /// Subscribes to rate-limit backoff notifications for SSE forwarding.
    pub fn subscribe_backoff(&self) -> broadcast::Receiver<BackoffNotice> {
        self.inner.backoff_tx.subscribe()
    }

    /// Waits until any active backoff expires and an in-flight slot is free.
    pub async fn acquire(&self) -> AimdPermit {
        loop {
            let (sleep_deadline, notified) = {
                let mut state = lock_unpoisoned(&self.inner.state);
                let now = Instant::now();
                if let Some(until) = state.backoff_until {
                    if until > now {
                        (Some(until), None)
                    } else {
                        state.backoff_until = None;
                        if state.in_flight < state.current_concurrency {
                            state.in_flight += 1;
                            return AimdPermit {
                                inner: Arc::clone(&self.inner),
                            };
                        }
                        (None, Some(self.inner.notify.notified()))
                    }
                } else if state.in_flight < state.current_concurrency {
                    state.in_flight += 1;
                    return AimdPermit {
                        inner: Arc::clone(&self.inner),
                    };
                } else {
                    (None, Some(self.inner.notify.notified()))
                }
            };

            if let Some(deadline) = sleep_deadline {
                tokio::time::sleep_until(deadline).await;
            } else if let Some(notified) = notified {
                notified.await;
            }
        }
    }

    /// Records a successful request, additively increasing concurrency once the
    /// consecutive success streak reaches `recovery_streak_target`.
    pub fn record_success(&self) {
        let grew = {
            let mut state = lock_unpoisoned(&self.inner.state);
            state.consecutive_successes = state.consecutive_successes.saturating_add(1);
            if state.consecutive_successes >= self.inner.recovery_streak_target
                && state.current_concurrency < self.inner.max_concurrency
            {
                state.consecutive_successes = 0;
                state.current_concurrency += 1;
                tracing::debug!(
                    provider = %self.inner.provider,
                    concurrency = state.current_concurrency,
                    "AIMD concurrency recovered"
                );
                true
            } else {
                false
            }
        };
        if grew {
            self.inner.notify.notify_waiters();
        }
    }

    /// Halves concurrency (floor `min_concurrency`), extends the shared backoff
    /// window, resets the success streak, and broadcasts a [`BackoffNotice`].
    pub fn record_rate_limit(&self, retry_after: Option<Duration>) -> BackoffNotice {
        let wait = retry_after.unwrap_or(self.inner.default_backoff);
        let new_deadline = Instant::now() + wait;
        let concurrency = {
            let mut state = lock_unpoisoned(&self.inner.state);
            state.consecutive_successes = 0;
            state.current_concurrency =
                (state.current_concurrency / 2).max(self.inner.min_concurrency);
            state.backoff_until = Some(match state.backoff_until {
                Some(existing) if existing > new_deadline => existing,
                _ => new_deadline,
            });
            state.current_concurrency
        };

        let notice = BackoffNotice {
            provider: self.inner.provider.clone(),
            wait_ms: wait.as_millis().min(u64::MAX as u128) as u64,
            concurrency,
        };
        tracing::warn!(
            provider = %notice.provider,
            wait_ms = notice.wait_ms,
            concurrency = notice.concurrency,
            "AIMD rate-limit backoff triggered"
        );
        let _ = self.inner.backoff_tx.send(notice.clone());
        notice
    }
}

/// Retry and backoff policy for [`with_retry`].
#[derive(Debug, Clone)]
pub struct RetryPolicy {
    /// Total attempts including the initial call (must be >= 1).
    pub max_attempts: u32,
    /// Initial exponential backoff delay before jitter.
    pub base_delay: Duration,
    /// Maximum delay for computed exponential backoff.
    pub max_delay: Duration,
    /// Ceiling applied to server-supplied `Retry-After` headers.
    pub max_retry_after: Duration,
    /// Fractional symmetric jitter in `[0.0, 0.5]` applied to computed delays.
    pub jitter_ratio: f64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 4,
            base_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(30),
            max_retry_after: Duration::from_secs(120),
            jitter_ratio: 0.25,
        }
    }
}

impl RetryPolicy {
    /// Computes the jittered exponential delay for 0-based `attempt`.
    pub fn backoff_delay(&self, attempt: u32) -> Duration {
        let factor = 1u64.checked_shl(attempt.min(30)).unwrap_or(u64::MAX);
        let raw_ms = self
            .base_delay
            .as_millis()
            .saturating_mul(factor as u128)
            .min(self.max_delay.as_millis()) as f64;
        let ratio = self.jitter_ratio.clamp(0.0, 0.5);
        let jitter = 1.0 + (pseudo_unit_f64(attempt) * 2.0 - 1.0) * ratio;
        let ms = (raw_ms * jitter)
            .max(0.0)
            .min(self.max_delay.as_millis() as f64);
        Duration::from_millis(ms.round() as u64)
    }
}

/// Returns `true` strictly for retryable upstream errors (`RateLimited` and `Transient`).
///
/// `AppError::NonRetryable` (HTTP 400/401/402/403/404/413/422) and local/domain
/// errors always return `false`.
pub fn is_retryable(err: &AppError) -> bool {
    matches!(err, AppError::RateLimited { .. } | AppError::Transient(_))
}

/// Executes `op` under `limiter` with AIMD accounting and jittered retries.
///
/// - `AppError::NonRetryable` (400/401/402/403/404/413/422) and non-transient
///   domain errors return immediately on the first failure.
/// - `AppError::RateLimited` halves concurrency, respects `Retry-After` (capped
///   by `policy.max_retry_after`), broadcasts a [`BackoffNotice`], and retries.
/// - `AppError::Transient` retries with jittered exponential backoff without
///   halving concurrency.
pub async fn with_retry<T, F, Fut>(
    limiter: &AimdLimiter,
    policy: &RetryPolicy,
    mut op: F,
) -> Result<T>
where
    F: FnMut(u32) -> Fut,
    Fut: Future<Output = Result<T>>,
{
    let max_attempts = policy.max_attempts.max(1);
    let mut attempt = 0u32;
    loop {
        let permit = limiter.acquire().await;
        let outcome = op(attempt).await;
        // Release the permit before sleeping so backoff never stalls permit turnover.
        drop(permit);

        match outcome {
            Ok(value) => {
                limiter.record_success();
                return Ok(value);
            }
            Err(AppError::RateLimited {
                status,
                retry_after_secs,
                message,
            }) => {
                let wait = retry_after_secs
                    .map(Duration::from_secs)
                    .map(|d| d.min(policy.max_retry_after))
                    .unwrap_or_else(|| policy.backoff_delay(attempt));
                limiter.record_rate_limit(Some(wait));
                if attempt + 1 >= max_attempts {
                    return Err(AppError::RateLimited {
                        status,
                        retry_after_secs,
                        message,
                    });
                }
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
            }
            Err(AppError::Transient(msg)) => {
                if attempt + 1 >= max_attempts {
                    return Err(AppError::Transient(msg));
                }
                let wait = policy.backoff_delay(attempt);
                tracing::debug!(
                    provider = %limiter.provider(),
                    attempt = attempt + 1,
                    wait_ms = wait.as_millis() as u64,
                    error = %msg,
                    "retrying transient upstream error"
                );
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
            }
            Err(other) => return Err(other),
        }

        attempt += 1;
    }
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Fast non-crypto uniform `[0.0, 1.0)` sample using splitmix64 without extra crate deps.
fn pseudo_unit_f64(attempt: u32) -> f64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    let seq = JITTER_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut z = nanos
        .wrapping_add(seq.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add((attempt as u64) << 17);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 11) as f64) / ((1u64 << 53) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn aimd_halves_on_rate_limit_and_recovers_additively() {
        let limiter = AimdLimiter::new("liquid", 8, 1, 10, 3);
        let mut rx = limiter.subscribe_backoff();
        assert_eq!(limiter.current_concurrency(), 8);

        let notice = limiter.record_rate_limit(Some(Duration::from_millis(50)));
        assert_eq!(notice.provider, "liquid");
        assert_eq!(notice.wait_ms, 50);
        assert_eq!(notice.concurrency, 4);
        assert_eq!(limiter.current_concurrency(), 4);
        assert_eq!(rx.try_recv().expect("backoff notice"), notice);

        limiter.record_rate_limit(None);
        assert_eq!(limiter.current_concurrency(), 2);
        limiter.record_rate_limit(None);
        assert_eq!(limiter.current_concurrency(), 1);
        limiter.record_rate_limit(None);
        assert_eq!(limiter.current_concurrency(), 1); // respects floor

        // Needs 3 consecutive successes to increment by +1.
        limiter.record_success();
        limiter.record_success();
        assert_eq!(limiter.current_concurrency(), 1);
        limiter.record_success();
        assert_eq!(limiter.current_concurrency(), 2);

        // Rate limit resets streak.
        limiter.record_success();
        limiter.record_success();
        limiter.record_rate_limit(None);
        assert_eq!(limiter.current_concurrency(), 1);
        limiter.record_success();
        assert_eq!(limiter.current_concurrency(), 1);
        limiter.record_success();
        assert_eq!(limiter.current_concurrency(), 1);
        limiter.record_success();
        assert_eq!(limiter.current_concurrency(), 2);
    }

    #[test]
    fn non_retryable_status_codes_are_not_retryable() {
        for status in [400u16, 401, 402, 403, 404, 413, 422] {
            let err = AppError::NonRetryable {
                status,
                message: "nope".to_string(),
            };
            assert!(!is_retryable(&err), "status {status} must not retry");
        }
        assert!(is_retryable(&AppError::RateLimited {
            status: 429,
            retry_after_secs: Some(1),
            message: "slow down".to_string(),
        }));
        assert!(is_retryable(&AppError::Transient("timeout".to_string())));
        assert!(!is_retryable(&AppError::TokenBudgetExhausted {
            reasoning_tokens: Some(4096),
            completion_tokens: 4096,
            billed_cost: None,
        }));
        assert!(!is_retryable(&AppError::VlmInvalidOutput {
            kind: "repetition_loop".into(),
            message: "loop".into(),
            billed_cost: None,
        }));
    }

    #[tokio::test]
    async fn with_retry_fast_fails_on_non_retryable() {
        let limiter = AimdLimiter::new("vlm", 4, 1, 4, 2);
        let policy = RetryPolicy {
            max_attempts: 4,
            base_delay: Duration::from_millis(2),
            max_delay: Duration::from_millis(20),
            max_retry_after: Duration::from_secs(1),
            jitter_ratio: 0.0,
        };
        let calls = AtomicU32::new(0);

        let err = with_retry(&limiter, &policy, |_attempt| {
            let count = calls.fetch_add(1, Ordering::SeqCst);
            async move {
                Err::<u32, AppError>(AppError::NonRetryable {
                    status: 422,
                    message: format!("invalid call {count}"),
                })
            }
        })
        .await
        .expect_err("must fail fast");

        assert!(matches!(err, AppError::NonRetryable { status: 422, .. }));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(limiter.current_concurrency(), 4);
    }

    #[tokio::test]
    async fn with_retry_recovers_after_rate_limit_and_transient() {
        let limiter = AimdLimiter::new("liquid", 4, 1, 4, 1);
        let mut rx = limiter.subscribe_backoff();
        let policy = RetryPolicy {
            max_attempts: 4,
            base_delay: Duration::from_millis(2),
            max_delay: Duration::from_millis(20),
            max_retry_after: Duration::from_secs(1),
            jitter_ratio: 0.0,
        };
        let calls = AtomicU32::new(0);

        let value = with_retry(&limiter, &policy, |_attempt| {
            let idx = calls.fetch_add(1, Ordering::SeqCst);
            async move {
                match idx {
                    0 => Err(AppError::RateLimited {
                        status: 429,
                        retry_after_secs: None,
                        message: "limit".to_string(),
                    }),
                    1 => Err(AppError::Transient("502 bad gateway".to_string())),
                    _ => Ok(99u32),
                }
            }
        })
        .await
        .expect("should succeed on attempt 3");

        assert_eq!(value, 99);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        let notice = rx.try_recv().expect("backoff notice sent");
        assert_eq!(notice.concurrency, 2);
        // Success streak target=1 recovered concurrency from 2 -> 3.
        assert_eq!(limiter.current_concurrency(), 3);
    }

    #[tokio::test]
    async fn with_retry_stops_at_max_attempts_on_503() {
        let limiter = AimdLimiter::new("vlm", 4, 1, 4, 5);
        let policy = RetryPolicy {
            max_attempts: 2,
            base_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(5),
            max_retry_after: Duration::from_secs(1),
            jitter_ratio: 0.0,
        };
        let calls = AtomicU32::new(0);

        let err = with_retry(&limiter, &policy, |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            async move {
                Err::<(), AppError>(AppError::RateLimited {
                    status: 503,
                    retry_after_secs: Some(0),
                    message: "overloaded".to_string(),
                })
            }
        })
        .await
        .expect_err("exhausted");

        assert!(matches!(err, AppError::RateLimited { status: 503, .. }));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(limiter.current_concurrency(), 1);
    }

    #[test]
    fn backoff_notice_maps_to_job_event_kind() {
        let notice = BackoffNotice {
            provider: "liquid".to_string(),
            wait_ms: 1500,
            concurrency: 4,
        };
        match notice.into_event_kind() {
            JobEventKind::RateLimitBackoff {
                provider,
                wait_ms,
                concurrency,
            } => {
                assert_eq!(provider, "liquid");
                assert_eq!(wait_ms, 1500);
                assert_eq!(concurrency, 4);
            }
            other => panic!("unexpected event variant: {other:?}"),
        }
    }

    #[tokio::test]
    async fn permit_release_frees_in_flight_slot() {
        let limiter = AimdLimiter::new("test", 1, 1, 2, 10);
        let p1 = limiter.acquire().await;
        assert_eq!(limiter.in_flight(), 1);

        let l2 = limiter.clone();
        let waiter = tokio::spawn(async move {
            let _p2 = l2.acquire().await;
            l2.in_flight()
        });

        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(!waiter.is_finished());

        drop(p1);
        let observed = waiter.await.expect("waiter joined");
        assert_eq!(observed, 1);
        assert_eq!(limiter.in_flight(), 0);
    }
}
