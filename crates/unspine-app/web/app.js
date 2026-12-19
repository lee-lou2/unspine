// unspine — Zero-build ES Module Web Studio
// Strictly aligned with Axum 0.8 REST/SSE routes & unspine-core JSON contracts.

const I18N = {
  en: {
    addPdf: "Add PDF",
    downloadAll: "Download All (.zip)",
    settings: "Settings",
    downloadEpub: "Download EPUB",
    dropAnywhere: "Drop PDFs to start converting",
    eyebrow: "Optical PDF to EPUB 3.3 Studio",
    heroTitle: "Turn static PDFs into living books.",
    heroSub: "Watch every page scan, crop, verify, and reflow side by side — with human review only where it matters.",
    dropTitle: "Drop one or multiple PDFs here",
    dropHint: "or click to choose files · batch supported · up to 250 MB",
    dryRunLabel: "Preflight estimate first ($0)",
    trySample: "Try a sample — watch it scan live",
    recentQueue: "Active Queue",
    openStudio: "Open Studio →",
    originalPdf: "Original PDF",
    liveEpub: "Live EPUB",
    waitingPage: "Rendering page…",
    legendText: "Text",
    legendFigure: "Figure",
    legendTable: "Table / Math",
    legendSkip: "Header / Footer",
    themeLight: "Light",
    themeSepia: "Sepia",
    themeDark: "Dark",
    readerWaiting: "Converted headings, paragraphs, tables, and cropped figures will materialize here as the scanner sweeps each page.",
    bookReady: "Book assembled & verified",
    viewReport: "Report",
    report: "Report",
    structureProxy: "Structure Proxy",
    charCheck: "Char Check",
    pagesLabel: "Pages",
    costLabel: "Cost",
    followLive: "Follow Live",
    originalCrop: "Original PDF Halo Crop",
    showHalo: "24px Halo",
    proposedEpub: "Proposed EPUB Output",
    autoApproveSimilar: "Auto-approve similar",
    criticalLocked: "Critical issues cannot be auto-approved.",
    settingsTitle: "Engine Settings",
    presetLabel: "Quality Preset",
    hitlLabel: "Human Review Mode",
    visionLabel: "Vision LLM (OpenAI Schema)",
    decisionsLabel: "Decisions Engine",
    baseUrl: "Base URL",
    model: "Model",
    provider: "Provider",
    securityNote: "Keys are write-only and never returned by the API or stored in browser storage.",
    testConnection: "Test Connection",
    saveSettings: "Save",
    reportTitle: "Verification & Audit Report",
    needsReview: (n) => `Needs Review (${n})`,
  },
  ko: {
    addPdf: "PDF 추가",
    downloadAll: "전체 다운로드 (.zip)",
    settings: "설정",
    downloadEpub: "EPUB 다운로드",
    dropAnywhere: "PDF를 놓으면 변환을 시작합니다",
    eyebrow: "광학 PDF → EPUB 3.3 스튜디오",
    heroTitle: "고정된 PDF를 살아있는 책으로.",
    heroSub: "원본 스캔부터 그림 크롭, 검증, 리플로우까지 실시간으로 확인하고 필요한 부분만 간편하게 검수하세요.",
    dropTitle: "PDF 파일을 한 개 또는 여러 개 끌어다 놓으세요",
    dropHint: "또는 클릭해서 선택 · 다중 파일 일괄 변환 · 최대 250 MB",
    dryRunLabel: "비용 $0 사전 분석만 먼저 보기",
    trySample: "샘플로 1클릭 실시간 스캔 체험하기",
    recentQueue: "진행 중인 대기열",
    openStudio: "스튜디오 열기 →",
    originalPdf: "원본 PDF",
    liveEpub: "실시간 EPUB",
    waitingPage: "페이지 렌더링 중…",
    legendText: "텍스트",
    legendFigure: "이미지·차트",
    legendTable: "표·수식",
    legendSkip: "머리말·꼬리말",
    themeLight: "라이트",
    themeSepia: "세피아",
    themeDark: "다크",
    readerWaiting: "왼쪽 스캔 빔이 페이지를 훑어 내려가면 제목, 본문, 표, 잘라낸 이미지가 이곳에 실시간으로 채워집니다.",
    bookReady: "EPUB 조립 및 검증 완료",
    viewReport: "리포트",
    report: "리포트",
    structureProxy: "구조 프록시",
    charCheck: "문자 검증",
    pagesLabel: "페이지",
    costLabel: "비용",
    followLive: "실시간 따라가기",
    originalCrop: "원본 PDF 여백(헤일로) 크롭",
    showHalo: "24px 여백",
    proposedEpub: "EPUB 변환 결과",
    autoApproveSimilar: "유사 항목 자동 승인",
    criticalLocked: "심각(Critical) 항목은 자동 승인할 수 없습니다.",
    settingsTitle: "엔진 설정",
    presetLabel: "품질 프리셋",
    hitlLabel: "사람 검수 모드",
    visionLabel: "비전 LLM (OpenAI 스키마)",
    decisionsLabel: "Decisions 엔진",
    baseUrl: "Base URL",
    model: "모델",
    provider: "제공자",
    securityNote: "API 키는 쓰기 전용이며 API 응답이나 브라우저 저장소에 절대 노출되지 않습니다.",
    testConnection: "연결 테스트",
    saveSettings: "저장",
    reportTitle: "검증 및 감사 리포트",
    needsReview: (n) => `검수 필요 (${n})`,
  },
};

const READER_THEMES = {
  light: { bg: "#FFFEFC", fg: "#1F1C18" },
  sepia: { bg: "#F4ECD8", fg: "#3A2F23" },
  dark: { bg: "#1A1816", fg: "#EAE4DA" },
};

const DEFAULT_SAMPLES = [
  { id: "ko-essay", title: "한국어 에세이", language: "ko", description: "Header/footer & keep-all", pages: 3 },
  { id: "en-paper", title: "English Paper", language: "en", description: "Charts & HITL crop check", pages: 4 },
  { id: "ja-novel-vertical", title: "日本語 縦書き", language: "ja", description: "Vertical-rl & furigana", pages: 3 },
  { id: "zh-illustrated", title: "中文 图文", language: "zh", description: "Mixed figures & tables", pages: 3 },
];

const state = {
  lang: (navigator.language || "en").toLowerCase().startsWith("ko") ? "ko" : "en",
  studioTheme: "light",
  readerTheme: "light",
  readerFontPx: 16,
  speed: "auto", // auto | fast | instant
  playbackPaused: false,
  followLive: true,
  activeView: "hero",
  activeBatchId: null,
  activeJobId: null,
  jobs: new Map(), // jobId -> JobSnapshot
  pages: new Map(), // pageNum -> pageState
  chapters: [],
  selectedChapter: "__live__",
  epubCss: "",
  reviews: [],
  reviewIndex: 0,
  autoOpenedReviewForJob: new Set(),
  modalEditMode: null, // null | "crop" | "edit" | "chapter"
  spotlightPage: 0,
  beamY: 0,
  lastSeqByJob: new Map(),
  jobSse: null,
  globalSse: null,
  config: null,
  cropTimer: null,
  sequencerTimer: null,
  sequencerQueue: [],
  iframeDocReady: false,
  mobilePane: "original",
  latestReport: null,
};

const $ = (id) => document.getElementById(id);

function t(key) {
  return I18N[state.lang][key] ?? I18N.en[key] ?? key;
}

function escapeHtml(s) {
  return String(s ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function applyI18n() {
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    const val = t(key);
    if (typeof val === "string") el.textContent = val;
  });
  $("langToggleBtn").textContent = state.lang.toUpperCase();
  updateReviewTrayBadge();
}

function toast(msg, kind = "") {
  const el = document.createElement("div");
  el.className = `toast ${kind ? `is-${kind}` : ""}`;
  el.textContent = msg;
  $("toastRoot").appendChild(el);
  setTimeout(() => el.remove(), 3600);
}

async function apiFetch(path, opts = {}) {
  const res = await fetch(path, opts);
  if (!res.ok) {
    let msg = `HTTP ${res.status}`;
    try {
      const data = await res.json();
      if (data?.error?.message) msg = data.error.message;
    } catch {
      /* ignore non-json error */
    }
    const err = new Error(msg);
    err.status = res.status;
    throw err;
  }
  const ct = res.headers.get("content-type") || "";
  if (ct.includes("application/json")) return res.json();
  return res.text();
}

function isReducedMotion() {
  return window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function switchView(view) {
  state.activeView = view;
  const app = $("app");
  const isStudio = view === "studio";
  app.classList.toggle("view-hero", !isStudio);
  app.classList.toggle("view-studio", isStudio);
  $("heroView").hidden = isStudio;
  $("studioView").hidden = !isStudio;
  $("topQueueSlot").hidden = !isStudio && state.jobs.size === 0;
}

// --- Samples & Config Boot ---
async function loadSamples() {
  let samples = DEFAULT_SAMPLES;
  try {
    const fetched = await apiFetch("/api/samples");
    if (Array.isArray(fetched) && fetched.length > 0) samples = fetched;
  } catch {
    /* keep defaults */
  }
  const root = $("samplePills");
  root.innerHTML = "";
  for (const s of samples) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "sample-pill";
    btn.innerHTML = `<span class="sample-lang">${escapeHtml(s.language)}</span><span>${escapeHtml(s.title)}</span>`;
    btn.title = s.description || `${s.pages} pages`;
    btn.addEventListener("click", () => launchSample(s.id));
    root.appendChild(btn);
  }
}

async function loadConfig() {
  try {
    const cfg = await apiFetch("/api/config");
    state.config = cfg;
    populateConfigForm(cfg);
    updateProviderDot(cfg);
    applyServerLimits(cfg);
  } catch (err) {
    toast(`Config load failed: ${err.message}`, "error");
  }
}

function applyServerLimits(cfg) {
  const limits = cfg?.limits;
  if (!limits) return;

  const banner = $("budgetBanner");
  const bannerText = $("budgetBannerText");
  if (banner && bannerText) {
    if (limits.daily_budget_exhausted) {
      const spent = Number(limits.daily_spent_usd || 0).toFixed(2);
      const cap = Number(limits.daily_budget_usd || 0).toFixed(2);
      bannerText.textContent =
        state.lang === "ko"
          ? `오늘의 서버 변환 예산($${spent} / $${cap})이 모두 소진되어 새 PDF 변환이 일시 중단되었습니다. 00:00 UTC(한국시간 09:00)에 자동 초기화됩니다. 내장 샘플 리플레이는 계속 체험할 수 있습니다.`
          : `Today's server conversion budget ($${spent} / $${cap} USD) has been reached. New PDF conversions pause until 00:00 UTC — built-in sample replays remain available.`;
      banner.hidden = false;
    } else {
      banner.hidden = true;
    }
  }

  const dropHint = $("dropHintText");
  if (dropHint && limits.max_upload_mb) {
    const parts = [];
    parts.push(state.lang === "ko" ? `파일당 최대 ${limits.max_upload_mb} MB` : `up to ${limits.max_upload_mb} MB/file`);
    if (limits.max_pages_per_pdf > 0) {
      parts.push(state.lang === "ko" ? `최대 ${limits.max_pages_per_pdf}쪽` : `max ${limits.max_pages_per_pdf} pages`);
    }
    if (limits.max_files_per_upload > 0) {
      parts.push(state.lang === "ko" ? `한 번에 ${limits.max_files_per_upload}개` : `up to ${limits.max_files_per_upload} files`);
    }
    dropHint.textContent =
      state.lang === "ko"
        ? `클릭해서 선택하거나 파일을 놓으세요 · ${parts.join(" · ")}`
        : `or click to choose files · ${parts.join(" · ")}`;
  }

  const maxCostEl = $("cfgMaxCost");
  if (maxCostEl && limits.max_cost_usd_cap > 0) {
    maxCostEl.max = String(limits.max_cost_usd_cap);
  }

  const lockedIds = [
    "cfgMaxCost",
    "cfgVisionBase",
    "cfgVisionModel",
    "cfgVisionKey",
    "cfgVisionEffort",
    "cfgVisionMaxTokens",
    "cfgVisionConc",
    "cfgDecProvider",
    "cfgDecBase",
    "cfgDecModel",
    "cfgDecKey",
    "testConnBtn",
  ];
  for (const id of lockedIds) {
    const el = $(id);
    if (el) el.disabled = !!limits.public_mode;
  }
  const testBtn = $("testConnBtn");
  if (testBtn) testBtn.hidden = !!limits.public_mode;
}

function updateProviderDot(cfg) {
  const dot = $("providerStatusDot");
  if (!cfg) return;
  const ok = cfg.vision?.key_configured || cfg.decisions?.provider === "none";
  dot.className = `status-dot ${ok ? "dot-ok" : "dot-warn"}`;
  dot.title = ok ? "Provider configured" : "Configure API key for live PDFs (samples work without keys)";
}

function populateConfigForm(cfg) {
  if (!cfg) return;
  document.querySelectorAll('input[name="preset"]').forEach((r) => {
    r.checked = r.value === cfg.preset;
    r.closest(".preset-card")?.classList.toggle("is-selected", r.checked);
  });
  $("cfgHitlMode").value = cfg.hitl_mode || "ask_on_uncertain";
  $("cfgMaxCost").value = cfg.max_cost_usd ?? 5;
  $("cfgVisionBase").value = cfg.vision?.base_url || "";
  $("cfgVisionModel").value = cfg.vision?.model || "";
  $("cfgVisionKey").value = "";
  $("cfgVisionKeyHint").textContent = cfg.vision?.key_configured
    ? `saved ${cfg.vision.key_hint || ""}`
    : "not set";
  $("cfgVisionEffort").value = cfg.vision?.reasoning_effort || "";
  $("cfgVisionMaxTokens").value = cfg.vision?.max_tokens || 6144;
  $("cfgVisionConc").value = cfg.vision?.concurrency || 6;

  $("cfgDecProvider").value = cfg.decisions?.provider || "liquid";
  $("cfgDecBase").value = cfg.decisions?.base_url || "";
  $("cfgDecModel").value = cfg.decisions?.model || "";
  $("cfgDecKey").value = "";
  $("cfgDecKeyHint").textContent = cfg.decisions?.key_configured
    ? `saved ${cfg.decisions.key_hint || ""}`
    : "not set";
  const boxes = !!cfg.decisions?.supports_boxes;
  $("cfgBoxesBadge").textContent = boxes ? "boxes ✓" : "fallback boxes";
  $("cfgBoxesBadge").className = `badge mono ${boxes ? "badge-emerald" : "badge-neutral"}`;

  $("cfgReaderProfile").value = cfg.epub?.reader_profile || "universal";
  $("cfgHorizontalize").checked = !!cfg.epub?.horizontalize_vertical;
}

async function saveConfig(ev) {
  ev.preventDefault();
  const preset = document.querySelector('input[name="preset"]:checked')?.value || "balanced";
  const publicMode = !!state.config?.limits?.public_mode;
  if (publicMode) {
    // In public mode, server global config is read-only; keep visitor choices local per upload.
    state.localJobOpts = {
      preset,
      hitl_mode: $("cfgHitlMode").value,
      reader_profile: $("cfgReaderProfile").value,
      horizontalize_vertical: $("cfgHorizontalize").checked,
    };
    toast(
      state.lang === "ko"
        ? "내 브라우저 세션의 변환 옵션으로 저장되었습니다 (서버 전역 설정은 변경되지 않음)"
        : "Saved for your uploads in this browser session (server config is read-only)",
      "ok",
    );
    return;
  }
  const patch = {
    preset,
    hitl_mode: $("cfgHitlMode").value,
    max_cost_usd: Number($("cfgMaxCost").value),
    reader_profile: $("cfgReaderProfile").value,
    horizontalize_vertical: $("cfgHorizontalize").checked,
    vision_base_url: $("cfgVisionBase").value.trim() || null,
    vision_model: $("cfgVisionModel").value.trim() || null,
    vision_reasoning_effort: $("cfgVisionEffort").value || null,
    vision_max_tokens: Number($("cfgVisionMaxTokens").value) || null,
    vision_concurrency: Number($("cfgVisionConc").value) || null,
    decisions_provider: $("cfgDecProvider").value,
    decisions_base_url: $("cfgDecBase").value.trim() || null,
    decisions_model: $("cfgDecModel").value.trim() || null,
  };
  // Write-only secret handling: send keys ONLY when user typed a fresh value.
  const vKey = $("cfgVisionKey").value.trim();
  const dKey = $("cfgDecKey").value.trim();
  if (vKey) patch.vision_api_key = vKey;
  if (dKey) patch.decisions_api_key = dKey;

  try {
    const saved = await apiFetch("/api/config", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch),
    });
    state.config = saved;
    populateConfigForm(saved);
    updateProviderDot(saved);
    applyServerLimits(saved);
    toast("Settings saved", "ok");
  } catch (err) {
    toast(err.message, "error");
  }
}

async function testConnection() {
  const box = $("testResultBox");
  box.hidden = false;
  box.textContent = "Testing endpoints…";
  try {
    const res = await apiFetch("/api/config/test", { method: "POST" });
    box.innerHTML = `
      <div><strong>Vision:</strong> ${res.vision_ok ? "OK" : "FAIL"} (${res.vision_ms}ms) — ${escapeHtml(res.vision_detail)}</div>
      <div><strong>Decisions:</strong> ${res.decisions_ok ? "OK" : "FAIL"} (${res.decisions_ms}ms) — ${escapeHtml(res.decisions_detail)} · boxes: ${res.decisions_supports_boxes ? "yes" : "fallback"}</div>
    `;
  } catch (err) {
    box.textContent = `Test failed: ${err.message}`;
  }
}

// --- Multi-File Upload & Sample Launch ---
async function uploadFiles(fileList) {
  const pdfs = Array.from(fileList || []).filter((f) => f && f.size > 0);
  if (pdfs.length === 0) return;

  const form = new FormData();
  for (const f of pdfs) form.append("files[]", f, f.name);
  const params = new URLSearchParams();
  if ($("dryRunCheckbox").checked) params.set("dry_run", "true");
  if (state.localJobOpts) {
    if (state.localJobOpts.preset) params.set("preset", state.localJobOpts.preset);
    if (state.localJobOpts.hitl_mode) params.set("hitl_mode", state.localJobOpts.hitl_mode);
    if (state.localJobOpts.reader_profile) params.set("reader_profile", state.localJobOpts.reader_profile);
    if (state.localJobOpts.horizontalize_vertical !== undefined) {
      params.set("horizontalize_vertical", String(!!state.localJobOpts.horizontalize_vertical));
    }
  }
  const qs = params.toString();

  try {
    const batch = await apiFetch(`/api/jobs${qs ? `?${qs}` : ""}`, {
      method: "POST",
      body: form,
    });
    state.activeBatchId = batch.batch_id;
    for (const j of batch.jobs || []) state.jobs.set(j.job_id, j);
    renderQueue();
    // Reconnect global SSE so a newly minted public-mode owner cookie is sent on the stream.
    if (state.config?.server?.public_mode) connectGlobalSse();
    if (batch.jobs?.length) {
      selectJob(batch.jobs[0].job_id);
      switchView("studio");
    }
    toast(`Queued ${batch.jobs?.length || 0} PDF(s)`, "ok");
  } catch (err) {
    toast(err.message, "error");
    if (err.status === 429) loadConfig();
  } finally {
    $("fileInput").value = "";
  }
}

async function launchSample(sampleId) {
  try {
    const snap = await apiFetch("/api/jobs/sample", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ sample_id: sampleId, mode: "replay" }),
    });
    state.jobs.set(snap.job_id, snap);
    renderQueue();
    if (state.config?.server?.public_mode) connectGlobalSse();
    selectJob(snap.job_id);
    switchView("studio");
  } catch (err) {
    toast(err.message, "error");
  }
}

async function loadInitialJobs() {
  try {
    const jobs = await apiFetch("/api/jobs");
    if (Array.isArray(jobs)) {
      for (const j of jobs) state.jobs.set(j.job_id, j);
      renderQueue();
    }
  } catch {
    /* ignore */
  }
}

// --- Queue Rendering ---
function renderQueue() {
  const all = Array.from(state.jobs.values()).sort((a, b) => b.created_at_ms - a.created_at_ms);
  const hasJobs = all.length > 0;
  $("heroQueue").hidden = !hasJobs;
  $("topQueueSlot").hidden = !hasJobs && state.activeView === "hero";

  const makePills = (container) => {
    container.innerHTML = "";
    for (const j of all) {
      const pct = j.total_pages > 0 ? Math.min(1, j.completed_pages / j.total_pages) : 0;
      const circ = 2 * Math.PI * 6;
      const offset = circ * (1 - pct);
      const ringCls =
        j.status === "completed" ? "is-done" :
        j.pending_reviews > 0 ? "is-warn" :
        j.status === "failed" ? "is-fail" : "";
      const pill = document.createElement("button");
      pill.type = "button";
      pill.className = `queue-pill ${j.job_id === state.activeJobId ? "is-active" : ""}`;
      pill.innerHTML = `
        <svg class="ring-svg" viewBox="0 0 16 16" aria-hidden="true">
          <circle class="ring-bg" cx="8" cy="8" r="6"></circle>
          <circle class="ring-fg ${ringCls}" cx="8" cy="8" r="6" stroke-dasharray="${circ}" stroke-dashoffset="${offset}"></circle>
        </svg>
        <span class="queue-pill-name">${escapeHtml(j.filename)}</span>
        <span class="mono muted-text">${j.completed_pages}/${j.total_pages || "?"}</span>
        ${j.pending_reviews > 0 ? `<span class="badge badge-warn">!${j.pending_reviews}</span>` : ""}
      `;
      pill.addEventListener("click", () => {
        selectJob(j.job_id);
        switchView("studio");
      });
      container.appendChild(pill);
    }
  };

  makePills($("queuePills"));
  makePills($("heroQueuePills"));

  const batchJobs = all.filter((j) => state.activeBatchId && j.batch_id === state.activeBatchId && j.epub_ready);
  $("downloadBatchBtn").hidden = !(state.activeBatchId && batchJobs.length >= 2);
}

// --- Job Selection & SSE ---
function connectGlobalSse() {
  if (state.globalSse) state.globalSse.close();
  const es = new EventSource("/api/events");
  es.addEventListener("queue_snapshot", (ev) => {
    try {
      const list = JSON.parse(ev.data);
      for (const j of list) state.jobs.set(j.job_id, j);
      renderQueue();
    } catch { /* ignore */ }
  });
  for (const name of ["job_started", "page_completed", "review_required", "review_resolved", "job_completed", "job_failed", "usage_updated"]) {
    es.addEventListener(name, (ev) => {
      try {
        const parsed = JSON.parse(ev.data);
        const snap = state.jobs.get(parsed.job_id);
        if (!snap) return;
        if (name === "job_started") {
          snap.total_pages = parsed.payload.total_pages;
          snap.status = "running";
        } else if (name === "page_completed") {
          snap.completed_pages = parsed.payload.completed_pages;
          snap.total_pages = parsed.payload.total_pages;
        } else if (name === "usage_updated" && parsed.payload.ledger) {
          snap.cost_usd = parsed.payload.ledger.total_usd;
        } else if (name === "review_required") {
          snap.pending_reviews = (snap.pending_reviews || 0) + 1;
        } else if (name === "review_resolved") {
          snap.pending_reviews = Math.max(0, (snap.pending_reviews || 1) - 1);
        } else if (name === "job_completed") {
          snap.status = "completed";
          snap.epub_ready = true;
          if (parsed.payload.report?.structure_proxy_score != null) {
            snap.structure_proxy_score = parsed.payload.report.structure_proxy_score;
          }
        } else if (name === "job_failed") {
          snap.status = "failed";
          snap.error = parsed.payload.message;
        }
        renderQueue();
      } catch { /* ignore */ }
    });
  }
  state.globalSse = es;
}

async function selectJob(jobId) {
  if (state.activeJobId === jobId && state.jobSse) return;
  if (state.jobSse) {
    state.jobSse.close();
    state.jobSse = null;
  }

  state.activeJobId = jobId;
  state.pages.clear();
  state.chapters = [];
  state.selectedChapter = "__live__";
  state.reviews = [];
  state.sequencerQueue = [];
  state.spotlightPage = 0;
  state.beamY = 0;
  state.lastSeqByJob.delete(jobId);
  state.iframeDocReady = false;
  state.latestReport = null;

  $("regionLayer").innerHTML = "";
  $("pageImage").hidden = true;
  $("pagePlaceholder").hidden = false;
  $("scanBeam").hidden = true;
  $("completionSeal").hidden = true;
  $("statusBanner").hidden = true;
  $("openReportBtn").hidden = true;
  $("readerEmptyState").hidden = false;
  $("readerIframe").hidden = true;
  $("readerIframe").srcdoc = "";
  $("chapterSelect").innerHTML = `<option value="__live__">Live Stream</option>`;

  const snap = state.jobs.get(jobId);
  if (snap?.batch_id) state.activeBatchId = snap.batch_id;
  updateDownloadButton();
  renderQueue();

  try {
    const [fresh, css, chapters, reviews] = await Promise.all([
      apiFetch(`/api/jobs/${encodeURIComponent(jobId)}`),
      apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/epub/css`).catch(() => ""),
      apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/chapters`).catch(() => []),
      apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/reviews?status=pending`).catch(() => []),
    ]);
    state.jobs.set(jobId, fresh);
    state.epubCss = css || "";
    state.chapters = Array.isArray(chapters) ? chapters : [];
    state.reviews = Array.isArray(reviews) ? reviews : [];
    renderChapterSelect();
    updateTelemetry();
    updateReviewTrayBadge();
    renderFilmstrip();
    updateDownloadButton();
    if (fresh.status === "completed") {
      loadReport(jobId).catch(() => {});
    }
  } catch (err) {
    toast(err.message, "error");
  }

  // Open detailed SSE with replay cursor (always start at 0 when switching jobs cleanly).
  const es = new EventSource(`/api/jobs/${encodeURIComponent(jobId)}/events?after_seq=0`);
  const types = [
    "job_started", "preflight_ready", "page_rendered", "page_routed",
    "page_regions_detected", "page_scan_progress", "page_transcribed",
    "page_verified", "page_repair_started", "rate_limit_backoff",
    "review_required", "review_resolved", "page_completed",
    "book_assembled", "usage_updated", "job_completed", "job_failed",
  ];
  for (const type of types) {
    es.addEventListener(type, (ev) => {
      try {
        const event = JSON.parse(ev.data);
        handleJobEvent(event);
      } catch { /* ignore malformed frame */ }
    });
  }
  state.jobSse = es;
}

function getOrCreatePage(pageNum) {
  let p = state.pages.get(pageNum);
  if (!p) {
    p = {
      pageNum,
      previewUrl: null,
      route: null,
      bboxPrecision: "unavailable",
      regions: [],
      progressPct: 0,
      stage: "queued",
      htmlFragment: "",
      chapterId: null,
      chapterTitle: null,
      proxyScore: null,
      charCheckStatus: null,
      verifyState: null,
      completed: false,
      hasReview: false,
      repairLabel: null,
      revision: 0,
    };
    state.pages.set(pageNum, p);
  }
  return p;
}

function handleJobEvent(ev) {
  if (ev.job_id !== state.activeJobId) return;
  const last = state.lastSeqByJob.get(ev.job_id) || 0;
  if (ev.seq && ev.seq <= last) return;
  state.lastSeqByJob.set(ev.job_id, ev.seq || last);

  const snap = state.jobs.get(ev.job_id);
  const pl = ev.payload || {};

  switch (ev.type) {
    case "job_started":
      if (snap) {
        snap.filename = pl.filename || snap.filename;
        snap.total_pages = pl.total_pages || snap.total_pages;
        snap.status = "running";
      }
      renderFilmstrip();
      updateTelemetry();
      break;

    case "preflight_ready":
      showBanner(
        `Preflight ($0): ${pl.total_pages} pp · ${pl.estimated_native_pages} native fast-path · ${pl.estimated_vlm_pages} VLM · Est. $${Number(pl.estimated_cost_usd || 0).toFixed(4)}`,
        "is-info",
      );
      break;

    case "page_rendered": {
      const p = getOrCreatePage(pl.page_num);
      p.previewUrl = pl.preview_url || `/api/jobs/${encodeURIComponent(ev.job_id)}/pages/${pl.page_num}/image?variant=preview`;
      if (p.stage === "queued") p.stage = "rendered";
      // Silent preload for silky page-turn
      const pre = new Image();
      pre.src = p.previewUrl;
      if (state.spotlightPage === 0) spotlightPage(pl.page_num, false);
      if (state.spotlightPage === pl.page_num) renderLeftPage(p);
      renderFilmstrip();
      break;
    }

    case "page_routed": {
      const p = getOrCreatePage(pl.page_num);
      p.route = pl.route;
      if (state.spotlightPage === pl.page_num) renderLeftBadges(p);
      break;
    }

    case "page_regions_detected": {
      const p = getOrCreatePage(pl.page_num);
      p.bboxPrecision = pl.bbox_precision || "unavailable";
      p.regions = Array.isArray(pl.regions) ? pl.regions : [];
      if (state.spotlightPage === pl.page_num) renderRegionOverlays(p);
      break;
    }

    case "page_scan_progress": {
      const p = getOrCreatePage(pl.page_num);
      p.progressPct = Math.max(0, Math.min(100, Number(pl.progress_pct || 0)));
      p.stage = pl.stage || p.stage;
      if (state.followLive && !state.playbackPaused && state.spotlightPage === 0) {
        spotlightPage(pl.page_num, false);
      }
      if (state.spotlightPage === pl.page_num) {
        updateScanBeam(p.progressPct, p.stage, !!p.repairLabel);
      }
      renderFilmstrip();
      break;
    }

    case "page_repair_started": {
      const p = getOrCreatePage(pl.page_num);
      p.repairLabel = `Refining · ${pl.rung}`;
      if (state.spotlightPage === pl.page_num) {
        $("scanStageLabel").textContent = p.repairLabel;
        $("scanBeam").classList.add("is-repair");
      }
      break;
    }

    case "page_transcribed": {
      const p = getOrCreatePage(pl.page_num);
      if (ev.revision >= p.revision) {
        p.revision = ev.revision;
        p.chapterId = pl.chapter_id;
        p.chapterTitle = pl.chapter_title;
        p.htmlFragment = pl.html_fragment || "";
      }
      if (pl.chapter_id && !state.chapters.some((c) => c.id === pl.chapter_id)) {
        state.chapters.push({ id: pl.chapter_id, title: pl.chapter_title || pl.chapter_id });
        renderChapterSelect();
      }
      if (state.selectedChapter === "__live__" && state.spotlightPage === pl.page_num) {
        appendLiveFragment(p);
        if (pl.figure_count > 0 && !isReducedMotion() && state.speed !== "instant") {
          launchGhostFigureFlight();
        }
      }
      break;
    }

    case "page_verified": {
      const p = getOrCreatePage(pl.page_num);
      p.proxyScore = pl.proxy_score;
      p.charCheckStatus = pl.char_check_status;
      p.verifyState = pl.state;
      p.repairLabel = null;
      if (snap) snap.structure_proxy_score = pl.proxy_score;
      if (state.spotlightPage === pl.page_num) {
        $("scanBeam").classList.remove("is-repair");
        updateTelemetry();
      }
      renderFilmstrip();
      break;
    }

    case "rate_limit_backoff":
      showBanner(
        `${pl.provider} rate-limit backoff · waiting ${(pl.wait_ms / 1000).toFixed(1)}s · concurrency ${pl.concurrency}`,
        "",
      );
      break;

    case "review_required": {
      const item = pl.item;
      if (!item) break;
      const p = getOrCreatePage(item.page_num);
      p.hasReview = true;
      if (!state.reviews.some((r) => r.review_id === item.review_id)) {
        state.reviews.push(item);
        state.reviews.sort((a, b) => severityRank(b.severity) - severityRank(a.severity) || a.page_num - b.page_num);
      }
      if (snap) snap.pending_reviews = state.reviews.length;
      updateReviewTrayBadge();
      renderFilmstrip();
      if (state.spotlightPage === item.page_num) renderRegionOverlays(p);

      // Auto-open on short jobs / samples (<= 20 pages); non-blocking tray on long books!
      const total = snap?.total_pages || 0;
      const shouldAutoOpen = total > 0 && total <= 20 && !state.autoOpenedReviewForJob.has(ev.job_id);
      if (shouldAutoOpen && $("reviewBackdrop").hidden) {
        state.autoOpenedReviewForJob.add(ev.job_id);
        openReviewModal(0);
      }
      break;
    }

    case "review_resolved": {
      state.reviews = state.reviews.filter((r) => r.review_id !== pl.review_id);
      const p = getOrCreatePage(pl.page_num);
      p.hasReview = state.reviews.some((r) => r.page_num === pl.page_num);
      if (snap) snap.pending_reviews = state.reviews.length;
      updateReviewTrayBadge();
      renderFilmstrip();
      if (state.spotlightPage === pl.page_num) renderRegionOverlays(p);
      if (state.selectedChapter !== "__live__") loadSelectedChapter();
      break;
    }

    case "page_completed": {
      const p = getOrCreatePage(pl.page_num);
      p.completed = true;
      p.progressPct = 100;
      p.stage = "done";
      if (snap) {
        snap.completed_pages = pl.completed_pages;
        snap.total_pages = pl.total_pages;
      }
      if (state.followLive && !state.playbackPaused) {
        enqueueSpotlight(pl.page_num);
      }
      updateTelemetry();
      renderFilmstrip();
      renderQueue();
      break;
    }

    case "usage_updated":
      if (snap && pl.ledger) snap.cost_usd = pl.ledger.total_usd;
      updateTelemetry();
      break;

    case "book_assembled":
      if (snap) snap.epub_ready = true;
      updateDownloadButton();
      refreshChapters();
      break;

    case "job_completed":
      if (snap) {
        snap.status = "completed";
        snap.epub_ready = true;
        if (pl.report?.structure_proxy_score != null) {
          snap.structure_proxy_score = pl.report.structure_proxy_score;
        }
      }
      state.latestReport = pl.report || null;
      showCompletionSeal(pl.report);
      updateDownloadButton();
      updateTelemetry();
      renderQueue();
      refreshChapters();
      break;

    case "job_failed":
      if (snap) {
        snap.status = "failed";
        snap.error = pl.message;
      }
      showBanner(`Conversion failed: ${pl.message}`, "is-error");
      renderQueue();
      break;
  }
}

function severityRank(s) {
  return s === "critical" ? 3 : s === "warn" ? 2 : 1;
}

// --- Ordered Playback Sequencer (parallel backend -> calm spotlight) ---
function enqueueSpotlight(pageNum) {
  if (state.speed === "instant") {
    spotlightPage(pageNum, false);
    return;
  }
  if (!state.sequencerQueue.includes(pageNum)) {
    state.sequencerQueue.push(pageNum);
    state.sequencerQueue.sort((a, b) => a - b);
  }
  pumpSequencer();
}

function pumpSequencer() {
  if (state.sequencerTimer || state.playbackPaused || !state.followLive) return;
  if (state.sequencerQueue.length === 0) return;

  const backlog = state.sequencerQueue.length;
  // Auto-accelerate when pages finish ahead; zero fake sleeps on fast-path bursts.
  let delay = state.speed === "fast" ? 220 : 480;
  if (backlog >= 6) delay = 90;
  else if (backlog >= 3) delay = 200;

  state.sequencerTimer = setTimeout(() => {
    state.sequencerTimer = null;
    const next = state.sequencerQueue.shift();
    if (next != null) spotlightPage(next, true);
    pumpSequencer();
  }, isReducedMotion() ? 60 : delay);
}

function spotlightPage(pageNum, animateTurn) {
  const prev = state.spotlightPage;
  state.spotlightPage = pageNum;
  const p = getOrCreatePage(pageNum);

  if (animateTurn && prev > 0 && prev !== pageNum && !isReducedMotion() && state.speed !== "instant") {
    const card = $("pageCard");
    card.classList.add("is-turning-out");
    setTimeout(() => {
      card.classList.remove("is-turning-out");
      card.classList.add("is-turning-in");
      renderLeftPage(p);
      requestAnimationFrame(() => {
        requestAnimationFrame(() => card.classList.remove("is-turning-in"));
      });
    }, 180);
  } else {
    renderLeftPage(p);
  }

  if (state.selectedChapter === "__live__" && p.htmlFragment) {
    appendLiveFragment(p);
  }
  updateTelemetry();
  renderFilmstrip();
}

// --- Left Pane Optical Scanner ---
function renderLeftPage(p) {
  const snap = state.jobs.get(state.activeJobId);
  $("leftPageBadge").textContent = `p. ${p.pageNum} / ${snap?.total_pages || "—"}`;
  renderLeftBadges(p);

  const img = $("pageImage");
  if (p.previewUrl) {
    img.src = p.previewUrl;
    img.hidden = false;
    $("pagePlaceholder").hidden = true;
  } else {
    img.hidden = true;
    $("pagePlaceholder").hidden = false;
  }

  renderRegionOverlays(p);
  updateScanBeam(p.progressPct, p.stage, !!p.repairLabel);
}

function renderLeftBadges(p) {
  const routeEl = $("routeBadge");
  if (p.route) {
    const labels = {
      native_fast_path: "Native Fast",
      native_plus_vlm_region: "Hybrid Region",
      vlm_anchored: "VLM Anchored",
      vlm_image_only: "VLM Vision",
      fixed_layout_raster: "Fixed Layout",
      skip_blank: "Blank",
    };
    routeEl.textContent = labels[p.route] || p.route;
    routeEl.hidden = false;
  } else {
    routeEl.hidden = true;
  }
  $("scanStageLabel").textContent = p.repairLabel || (p.stage && p.stage !== "queued" ? p.stage : "");
}

function renderRegionOverlays(p) {
  const layer = $("regionLayer");
  layer.innerHTML = "";
  // Graceful degradation: zero phantom boxes when precision is unavailable.
  if (p.bboxPrecision === "unavailable" || !p.regions.length) return;

  for (const reg of p.regions) {
    const b = reg.snapped_bbox || reg.raw_bbox;
    if (!b) continue;
    const div = document.createElement("div");
    const kindCls = classifyRegionKind(reg.kind);
    const hasRev = state.reviews.some((r) => r.page_num === p.pageNum && r.region_id === reg.id);
    div.className = `region-box ${kindCls} ${b.top < 0.06 ? "near-top" : ""} ${hasRev ? "is-review" : ""}`;
    div.dataset.regionId = reg.id;
    div.dataset.top = String(b.top);
    div.style.top = `${b.top * 100}%`;
    div.style.left = `${b.left * 100}%`;
    div.style.width = `${Math.max(0.01, b.right - b.left) * 100}%`;
    div.style.height = `${Math.max(0.01, b.bottom - b.top) * 100}%`;

    const pct = Number.isFinite(reg.confidence) ? ` · ${Math.round(reg.confidence * 100)}%` : "";
    const tag = document.createElement("span");
    tag.className = "region-tag";
    tag.textContent = `${reg.kind.replace("_", " ")}${pct}`;
    div.appendChild(tag);

    div.addEventListener("click", () => {
      const idx = state.reviews.findIndex((r) => r.page_num === p.pageNum && r.region_id === reg.id);
      if (idx >= 0) openReviewModal(idx);
      else highlightReaderRegion(reg.id);
    });
    layer.appendChild(div);
  }
  syncRevealedBoxes(p.progressPct / 100);
}

function classifyRegionKind(kind) {
  if (["figure", "chart", "diagram"].includes(kind)) return "kind-figure";
  if (["table", "formula"].includes(kind)) return "kind-table";
  if (["header", "footer", "watermark"].includes(kind)) return "kind-skip";
  return "kind-text";
}

function updateScanBeam(pct, stage, isRepair) {
  const beam = $("scanBeam");
  const card = $("pageCard");
  if (stage === "done" && pct >= 100) {
    beam.hidden = true;
    syncRevealedBoxes(1.05);
    return;
  }
  beam.hidden = false;
  beam.classList.toggle("is-repair", !!isRepair);
  beam.classList.toggle("is-breathing", pct > 0 && pct < 100);
  const h = card.clientHeight || 520;
  const yNorm = Math.max(0, Math.min(1, pct / 100));
  state.beamY = yNorm;
  beam.style.setProperty("--beam-y", `${Math.round(yNorm * h - 54)}px`);
  syncRevealedBoxes(yNorm);
}

function syncRevealedBoxes(beamYNorm) {
  document.querySelectorAll("#regionLayer .region-box").forEach((el) => {
    const top = Number(el.dataset.top || 0);
    if (beamYNorm >= top - 0.02 || beamYNorm >= 1) {
      el.classList.add("is-revealed");
      if (el.classList.contains("kind-skip") && beamYNorm > top + 0.14) {
        el.classList.add("is-swept");
      }
    }
  });
}

function launchGhostFigureFlight() {
  const left = $("pageCard").getBoundingClientRect();
  const right = $("readerFrameWrap").getBoundingClientRect();
  if (!left.width || !right.width) return;

  const ghost = document.createElement("div");
  ghost.className = "ghost-flight";
  const sx = left.left + left.width * 0.55;
  const sy = left.top + left.height * Math.max(0.2, state.beamY);
  const ex = right.left + right.width * 0.5;
  const ey = right.top + right.height * 0.45;
  ghost.style.left = `${sx}px`;
  ghost.style.top = `${sy}px`;
  $("fxLayer").appendChild(ghost);
  requestAnimationFrame(() => {
    ghost.style.transform = `translate(${ex - sx}px, ${ey - sy}px) scale(0.7)`;
    ghost.style.opacity = "0";
  });
  setTimeout(() => ghost.remove(), 460);
}

// --- Right Pane Sandboxed EPUB Reader (Single-Source CSS Parity) ---
function ensureLiveIframe() {
  const iframe = $("readerIframe");
  if (state.iframeDocReady && !iframe.hidden) return;
  $("readerEmptyState").hidden = true;
  iframe.hidden = false;
  const theme = READER_THEMES[state.readerTheme] || READER_THEMES.light;
  const baseCss = `
    <meta charset="UTF-8">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:;">
    <base href="${escapeHtml(window.location.origin)}/">
    <style id="unspine-host-style">
      html, body { margin: 0; padding: 18px 24px 36px; background: ${theme.bg}; color: ${theme.fg}; font-size: ${state.readerFontPx}px; transition: background 200ms, color 200ms; }
      body { line-height: 1.72; word-break: keep-all; overflow-wrap: break-word; font-family: "Noto Serif KR", "AppleMyungjo", "Iowan Old Style", Georgia, serif; }
      img { max-width: 100%; height: auto; border-radius: 4px; }
      .page-chunk { margin-bottom: 1.4em; animation: matIn 320ms cubic-bezier(0.22,1,0.36,1) both; }
      .page-divider { display: inline-block; font: 600 10px ui-monospace, monospace; letter-spacing: .06em; opacity: .45; border: 1px solid currentColor; border-radius: 4px; padding: 1px 6px; margin-bottom: 8px; }
      .is-hl { outline: 2px solid #4F46E5; outline-offset: 4px; border-radius: 4px; }
      @keyframes matIn { from { opacity: 0; transform: translateY(10px); filter: blur(1.5px); } to { opacity: 1; transform: translateY(0); filter: blur(0); } }
      @media (prefers-reduced-motion: reduce) { .page-chunk { animation: none; } }
    </style>
    <style id="unspine-epub-css">${state.epubCss.replaceAll("</style", "<\\/style")}</style>
  `;
  iframe.srcdoc = `<!DOCTYPE html><html><head>${baseCss}</head><body id="liveRoot"></body></html>`;
  state.iframeDocReady = true;
}

function appendLiveFragment(p) {
  if (!p.htmlFragment) return;
  ensureLiveIframe();
  const iframe = $("readerIframe");
  const apply = () => {
    const doc = iframe.contentDocument;
    if (!doc || !doc.body) return;
    let sec = doc.querySelector(`[data-page="${p.pageNum}"]`);
    if (!sec) {
      sec = doc.createElement("section");
      sec.className = "page-chunk";
      sec.dataset.page = String(p.pageNum);
      doc.body.appendChild(sec);
    }
    sec.innerHTML = `<div class="page-divider">PAGE ${p.pageNum}</div>${p.htmlFragment}`;
    sec.scrollIntoView({ behavior: isReducedMotion() ? "auto" : "smooth", block: "end" });
  };
  if (iframe.contentDocument?.readyState === "complete" && iframe.contentDocument?.getElementById("liveRoot")) {
    apply();
  } else {
    iframe.addEventListener("load", apply, { once: true });
  }
}

function highlightReaderRegion(regionId) {
  const doc = $("readerIframe").contentDocument;
  if (!doc) return;
  doc.querySelectorAll(".is-hl").forEach((n) => n.classList.remove("is-hl"));
  const target = doc.querySelector(`[data-region-id="${CSS.escape(regionId)}"]`);
  if (target) {
    target.classList.add("is-hl");
    target.scrollIntoView({ behavior: "smooth", block: "center" });
  }
}

function applyReaderTheme() {
  $("readerFrameWrap").dataset.readerTheme = state.readerTheme;
  document.querySelectorAll("[data-reader-theme]").forEach((btn) => {
    if (btn.closest(".segmented")) {
      btn.classList.toggle("is-active", btn.dataset.readerTheme === state.readerTheme);
    }
  });
  const doc = $("readerIframe").contentDocument;
  if (doc?.documentElement && doc?.body) {
    const theme = READER_THEMES[state.readerTheme] || READER_THEMES.light;
    doc.documentElement.style.background = theme.bg;
    doc.documentElement.style.color = theme.fg;
    doc.body.style.background = theme.bg;
    doc.body.style.color = theme.fg;
    doc.body.style.fontSize = `${state.readerFontPx}px`;
  }
}

async function refreshChapters() {
  if (!state.activeJobId) return;
  try {
    const list = await apiFetch(`/api/jobs/${encodeURIComponent(state.activeJobId)}/chapters`);
    if (Array.isArray(list)) {
      state.chapters = list;
      renderChapterSelect();
    }
  } catch { /* ignore */ }
}

function renderChapterSelect() {
  const sel = $("chapterSelect");
  const cur = state.selectedChapter;
  sel.innerHTML = `<option value="__live__">Live Stream</option>`;
  for (const ch of state.chapters) {
    const opt = document.createElement("option");
    opt.value = ch.id;
    opt.textContent = ch.title || ch.id;
    sel.appendChild(opt);
  }
  sel.value = Array.from(sel.options).some((o) => o.value === cur) ? cur : "__live__";
}

async function loadSelectedChapter() {
  if (state.selectedChapter === "__live__") {
    state.iframeDocReady = false;
    const sorted = Array.from(state.pages.values())
      .filter((p) => p.htmlFragment)
      .sort((a, b) => a.pageNum - b.pageNum);
    for (const p of sorted) appendLiveFragment(p);
    return;
  }
  try {
    const html = await apiFetch(
      `/api/jobs/${encodeURIComponent(state.activeJobId)}/chapters/${encodeURIComponent(state.selectedChapter)}/html`,
    );
    $("readerEmptyState").hidden = true;
    const iframe = $("readerIframe");
    iframe.hidden = false;
    state.iframeDocReady = false;
    iframe.srcdoc = html;
    iframe.addEventListener("load", applyReaderTheme, { once: true });
  } catch (err) {
    toast(err.message, "error");
  }
}

// --- Filmstrip & Telemetry ---
function renderFilmstrip() {
  const strip = $("filmstrip");
  const snap = state.jobs.get(state.activeJobId);
  const total = Math.max(snap?.total_pages || 0, state.pages.size);
  const compact = total > 60;
  strip.innerHTML = "";
  for (let i = 1; i <= total; i++) {
    const p = state.pages.get(i);
    const btn = document.createElement("button");
    btn.type = "button";
    const cls = ["film-tile"];
    if (compact) cls.push("is-compact");
    if (i === state.spotlightPage) cls.push("is-active");
    if (p?.hasReview) cls.push("state-review");
    else if (p?.verifyState === "degraded" || p?.verifyState === "fallback_raster") cls.push("state-degraded");
    else if (p?.completed) cls.push("state-done");
    else if (p && p.stage !== "queued") cls.push("state-working");
    btn.className = cls.join(" ");
    btn.title = `Page ${i}${p?.stage ? ` · ${p.stage}` : ""}`;
    btn.textContent = compact ? "" : String(i);
    btn.addEventListener("click", () => {
      state.followLive = false;
      $("followLiveCheckbox").checked = false;
      spotlightPage(i, false);
    });
    strip.appendChild(btn);
  }
}

function formatProxyScore(score) {
  if (score == null || !Number.isFinite(Number(score))) return "—";
  const n = Number(score);
  const pct = n > 1 ? n : n * 100;
  return `${Math.round(pct)}%`;
}

function updateTelemetry() {
  const snap = state.jobs.get(state.activeJobId);
  const page = state.pages.get(state.spotlightPage);
  const score = page?.proxyScore ?? snap?.structure_proxy_score;
  $("proxyScoreVal").textContent = formatProxyScore(score);

  const checkBadge = $("charCheckBadge");
  const status = page?.charCheckStatus || (snap?.status === "completed" ? "Verified" : "—");
  checkBadge.textContent = status;
  checkBadge.className = `badge ${
    /match|verified/i.test(status) ? "badge-emerald" :
    /review|mismatch/i.test(status) ? "badge-warn" :
    "badge-neutral"
  }`;

  $("pageProgressVal").textContent = `${snap?.completed_pages || 0} / ${snap?.total_pages || 0}`;
  $("costVal").textContent = `$${Number(snap?.cost_usd || 0).toFixed(4)}`;
}

function updateDownloadButton() {
  const snap = state.jobs.get(state.activeJobId);
  const ready = !!snap?.epub_ready;
  $("downloadEpubBtn").disabled = !ready;
  if (ready) $("openReportBtn").hidden = false;
}

function updateReviewTrayBadge() {
  const n = state.reviews.length;
  const btn = $("reviewTrayBtn");
  btn.hidden = n === 0;
  $("reviewTrayLabel").textContent = t("needsReview")(n);
}

function showBanner(msg, cls = "") {
  const b = $("statusBanner");
  b.className = `status-banner ${cls}`;
  b.innerHTML = `<span>${escapeHtml(msg)}</span><button class="btn btn-ghost btn-xs" type="button">✕</button>`;
  b.querySelector("button").addEventListener("click", () => { b.hidden = true; });
  b.hidden = false;
}

function showCompletionSeal(report) {
  const seal = $("completionSeal");
  const score = report?.structure_proxy_score != null
    ? `Proxy ${formatProxyScore(report.structure_proxy_score)}`
    : "EPUB Ready";
  const cost = report?.cost_by_tier_usd?.total_usd != null
    ? `$${report.cost_by_tier_usd.total_usd.toFixed(4)}`
    : "";
  $("sealMeta").textContent = [score, cost].filter(Boolean).join(" · ");
  seal.hidden = false;
  $("openReportBtn").hidden = false;
}

// --- HITL Review Modal ---
function openReviewModal(index = 0) {
  if (state.reviews.length === 0) return;
  state.reviewIndex = Math.max(0, Math.min(state.reviews.length - 1, index));
  state.modalEditMode = null;
  renderReviewModal();
  $("reviewBackdrop").hidden = false;
}

function closeReviewModal() {
  $("reviewBackdrop").hidden = true;
}

function currentReview() {
  return state.reviews[state.reviewIndex] || null;
}

function renderReviewModal() {
  const rev = currentReview();
  if (!rev) {
    closeReviewModal();
    return;
  }

  $("reviewTitle").textContent = `Page ${rev.page_num} · ${rev.kind.replaceAll("_", " ")}`;
  $("reviewCounter").textContent = `${state.reviewIndex + 1} / ${state.reviews.length}`;
  const sev = $("reviewSeverityBadge");
  sev.textContent = rev.severity.toUpperCase();
  sev.className = `badge ${rev.severity === "critical" ? "badge-danger" : rev.severity === "warn" ? "badge-warn" : "badge-indigo"}`;
  $("reviewReasonText").textContent = rev.reason_short;
  $("reviewConfBadge").textContent = rev.confidence != null ? `conf ${Math.round(rev.confidence * 100)}%` : "—";
  $("reviewKindBadge").textContent = rev.recommended_action.replaceAll("_", " ");

  const b = rev.bbox || { top: 0.1, bottom: 0.5, left: 0.1, right: 0.9 };
  $("cropTop").value = b.top;
  $("cropBottom").value = b.bottom;
  $("cropLeft").value = b.left;
  $("cropRight").value = b.right;
  updateCropSliderLabels();
  refreshReviewCropImage(rev);

  const proposed = rev.proposed_text || rev.diff_after || "(Visual figure region)";
  $("reviewProposedView").textContent = proposed;
  $("reviewEditArea").value = proposed;
  $("reviewProposedView").hidden = state.modalEditMode === "edit";
  $("reviewEditArea").hidden = state.modalEditMode !== "edit";
  $("chapterStartFields").hidden = state.modalEditMode !== "chapter";
  $("chapterTitleInput").value = proposed.slice(0, 60);

  const evRoot = $("reviewEvidence");
  evRoot.innerHTML = "";
  for (const ck of rev.tier_evidence || []) {
    const badge = document.createElement("span");
    badge.className = `badge mono ${ck.passed ? "badge-emerald" : "badge-warn"}`;
    badge.textContent = `T${ck.tier} ${ck.name}${ck.score != null ? ` ${ck.score.toFixed(2)}` : ""}`;
    evRoot.appendChild(badge);
  }

  const isCritical = rev.severity === "critical";
  $("actAutoRestBtn").disabled = isCritical;
  $("criticalWarnText").hidden = !isCritical;
}

function readCropSliders() {
  let top = Number($("cropTop").value);
  let bottom = Number($("cropBottom").value);
  let left = Number($("cropLeft").value);
  let right = Number($("cropRight").value);
  if (bottom <= top + 0.01) bottom = Math.min(1, top + 0.02);
  if (right <= left + 0.01) right = Math.min(1, left + 0.02);
  return { top, bottom, left, right };
}

function updateCropSliderLabels() {
  const b = readCropSliders();
  $("cropTopVal").textContent = b.top.toFixed(2);
  $("cropBottomVal").textContent = b.bottom.toFixed(2);
  $("cropLeftVal").textContent = b.left.toFixed(2);
  $("cropRightVal").textContent = b.right.toFixed(2);
}

function refreshReviewCropImage(rev) {
  if (!rev) return;
  const b = readCropSliders();
  const halo = $("haloToggle").checked ? 24 : 0;
  $("reviewCropImg").src =
    `/api/jobs/${encodeURIComponent(rev.job_id)}/pages/${rev.page_num}/crop` +
    `?top=${b.top.toFixed(3)}&bottom=${b.bottom.toFixed(3)}&left=${b.left.toFixed(3)}&right=${b.right.toFixed(3)}&halo=${halo}`;
}

async function submitReviewAction(actionPayload) {
  const rev = currentReview();
  if (!rev) return;
  try {
    const out = await apiFetch(
      `/api/jobs/${encodeURIComponent(rev.job_id)}/reviews/${encodeURIComponent(rev.review_id)}/resolve`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(actionPayload),
      },
    );
    const removed = new Set([rev.review_id, ...(out.auto_resolved_ids || [])]);
    state.reviews = state.reviews.filter((r) => !removed.has(r.review_id));
    // Re-sync pending reviews (picks up server-rebased expected_revision on same-page siblings)
    // and refresh job status (WaitingReview -> Completed).
    try {
      const [freshReviews, freshJob] = await Promise.all([
        apiFetch(`/api/jobs/${encodeURIComponent(rev.job_id)}/reviews?status=pending`),
        apiFetch(`/api/jobs/${encodeURIComponent(rev.job_id)}`),
      ]);
      if (Array.isArray(freshReviews)) state.reviews = freshReviews;
      if (freshJob?.job_id) {
        state.jobs.set(freshJob.job_id, freshJob);
        renderQueue();
      }
    } catch { /* keep optimistic state */ }
    updateReviewTrayBadge();
    renderFilmstrip();
    toast(
      out.auto_resolved_ids?.length
        ? `Resolved (+${out.auto_resolved_ids.length} auto-approved)`
        : "Review resolved",
      "ok",
    );
    if (state.reviews.length === 0) closeReviewModal();
    else openReviewModal(Math.min(state.reviewIndex, state.reviews.length - 1));
  } catch (err) {
    toast(err.message, "error");
    if (err.status === 409) {
      // Refresh review list cleanly on stale revision / critical lock and reopen if needed.
      try {
        state.reviews = await apiFetch(`/api/jobs/${encodeURIComponent(rev.job_id)}/reviews?status=pending`);
        updateReviewTrayBadge();
        if (state.reviews.length === 0) closeReviewModal();
        else openReviewModal(Math.min(state.reviewIndex, state.reviews.length - 1));
      } catch { /* ignore */ }
    }
  }
}

// --- Report Slide-Over ---
async function loadReport(jobId) {
  const report = await apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/report`);
  state.latestReport = report;
  return report;
}

async function openReportDrawer() {
  if (!state.activeJobId) return;
  $("reportBackdrop").hidden = false;
  $("reportBody").textContent = "Loading report…";
  try {
    const r = await loadReport(state.activeJobId);
    const epubStatus = r.epubcheck_status?.status || "unknown";
    const degraded = (r.degraded_pages || [])
      .map((d) => `<div class="report-kv"><span>p.${d.page_num} (${escapeHtml(d.reason)})</span><span>${escapeHtml(d.detail)}</span></div>`)
      .join("");
    const caveats = (r.caveats || [])
      .map((c) => `<li>${escapeHtml(c)}</li>`)
      .join("");
    $("reportBody").innerHTML = `
      <div class="report-card">
        <h3>Structure Proxy Score ${r.is_proxy_score ? "(NOT ground-truth CER)" : ""}</h3>
        <strong style="font-size:28px" class="mono">${formatProxyScore(r.structure_proxy_score)}</strong>
        <div class="muted-text">Basis: ${escapeHtml(r.ground_truth_basis || "—")}</div>
      </div>
      <div class="report-card">
        <h3>Structural Checks</h3>
        <div class="report-kv"><span>Slot ledger</span><strong>${r.slot_ledger_ok ? "OK" : "Violation"}</strong></div>
        <div class="report-kv"><span>Orphan placeholders</span><span class="mono">${r.orphan_placeholders}</span></div>
        <div class="report-kv"><span>Orphan assets</span><span class="mono">${r.orphan_assets}</span></div>
        <div class="report-kv"><span>EPUB Tier-A validator</span><strong>${r.epub_tier_a_passed ? "Passed" : "Failed"}</strong></div>
        <div class="report-kv"><span>EPUBCheck</span><span class="mono">${escapeHtml(epubStatus)}</span></div>
      </div>
      <div class="report-card">
        <h3>Cost Breakdown (USD)</h3>
        <div class="report-kv"><span>Planning</span><span class="mono">$${(r.cost_by_tier_usd?.planning_usd || 0).toFixed(4)}</span></div>
        <div class="report-kv"><span>Transcription</span><span class="mono">$${(r.cost_by_tier_usd?.transcription_usd || 0).toFixed(4)}</span></div>
        <div class="report-kv"><span>Verification</span><span class="mono">$${(r.cost_by_tier_usd?.verification_usd || 0).toFixed(4)}</span></div>
        <div class="report-kv"><span>Escalation</span><span class="mono">$${(r.cost_by_tier_usd?.escalation_usd || 0).toFixed(4)}</span></div>
        <div class="report-kv"><strong>Total</strong><strong class="mono">$${(r.cost_by_tier_usd?.total_usd || 0).toFixed(4)}</strong></div>
      </div>
      ${degraded ? `<div class="report-card"><h3>Degraded Pages</h3>${degraded}</div>` : ""}
      ${caveats ? `<div class="report-card"><h3>Caveats</h3><ul style="margin:0;padding-left:18px;font-size:12px">${caveats}</ul></div>` : ""}
    `;
  } catch (err) {
    $("reportBody").textContent = `Report unavailable: ${err.message}`;
  }
}

// --- Event Wiring ---
function wireEvents() {
  $("brandBtn").addEventListener("click", () => switchView("hero"));
  $("openStudioBtn").addEventListener("click", () => switchView("studio"));
  $("addMoreBtn").addEventListener("click", () => $("fileInput").click());
  $("dropzone").addEventListener("click", () => $("fileInput").click());
  $("dryRunToggleLabel").addEventListener("click", (e) => e.stopPropagation());
  $("dropzone").addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      $("fileInput").click();
    }
  });
  $("fileInput").addEventListener("change", (e) => uploadFiles(e.target.files));

  // Full-viewport drag and drop
  let dragDepth = 0;
  window.addEventListener("dragenter", (e) => {
    e.preventDefault();
    dragDepth++;
    $("dragOverlay").hidden = false;
    $("dropzone").classList.add("is-dragover");
  });
  window.addEventListener("dragover", (e) => e.preventDefault());
  window.addEventListener("dragleave", () => {
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) {
      $("dragOverlay").hidden = true;
      $("dropzone").classList.remove("is-dragover");
    }
  });
  window.addEventListener("drop", (e) => {
    e.preventDefault();
    dragDepth = 0;
    $("dragOverlay").hidden = true;
    $("dropzone").classList.remove("is-dragover");
    if (e.dataTransfer?.files?.length) uploadFiles(e.dataTransfer.files);
  });

  // Theme & Language
  $("langToggleBtn").addEventListener("click", () => {
    state.lang = state.lang === "en" ? "ko" : "en";
    applyI18n();
  });
  $("themeToggleBtn").addEventListener("click", () => {
    state.studioTheme = state.studioTheme === "light" ? "dark" : "light";
    document.documentElement.dataset.studioTheme = state.studioTheme;
  });

  // Downloads
  const dlEpub = () => {
    if (!state.activeJobId) return;
    window.location.href = `/api/jobs/${encodeURIComponent(state.activeJobId)}/epub`;
  };
  $("downloadEpubBtn").addEventListener("click", dlEpub);
  $("sealDownloadBtn").addEventListener("click", dlEpub);
  $("downloadBatchBtn").addEventListener("click", () => {
    if (!state.activeBatchId) return;
    window.location.href = `/api/batches/${encodeURIComponent(state.activeBatchId)}/download`;
  });

  // Job Pause / Resume
  $("jobPauseBtn").addEventListener("click", async () => {
    if (!state.activeJobId) return;
    const snap = state.jobs.get(state.activeJobId);
    const act = snap?.status === "paused" ? "resume" : "pause";
    try {
      const updated = await apiFetch(`/api/jobs/${encodeURIComponent(state.activeJobId)}/${act}`, { method: "POST" });
      state.jobs.set(updated.job_id, updated);
      toast(updated.status === "paused" ? "Job paused" : "Job resumed");
    } catch (err) {
      toast(err.message, "error");
    }
  });

  // Playback Controls
  $("playPauseSeqBtn").addEventListener("click", () => {
    state.playbackPaused = !state.playbackPaused;
    $("playPauseSeqBtn").textContent = state.playbackPaused ? "▶" : "❚❚";
    if (!state.playbackPaused) pumpSequencer();
  });
  document.querySelectorAll("[data-speed]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.speed = btn.dataset.speed;
      document.querySelectorAll("[data-speed]").forEach((b) => b.classList.toggle("is-active", b === btn));
      if (state.speed === "instant" && state.sequencerQueue.length) {
        const last = state.sequencerQueue.pop();
        state.sequencerQueue = [];
        spotlightPage(last, false);
      }
    });
  });
  $("followLiveCheckbox").addEventListener("change", (e) => {
    state.followLive = e.target.checked;
    if (state.followLive) pumpSequencer();
  });

  // Reader Controls
  document.querySelectorAll("[data-reader-theme]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.readerTheme = btn.dataset.readerTheme;
      applyReaderTheme();
    });
  });
  $("fontDownBtn").addEventListener("click", () => {
    state.readerFontPx = Math.max(12, state.readerFontPx - 1);
    applyReaderTheme();
  });
  $("fontUpBtn").addEventListener("click", () => {
    state.readerFontPx = Math.min(24, state.readerFontPx + 1);
    applyReaderTheme();
  });
  $("chapterSelect").addEventListener("change", (e) => {
    state.selectedChapter = e.target.value;
    loadSelectedChapter();
  });

  // Mobile Pane Tabs
  document.querySelectorAll(".mobile-tab").forEach((tab) => {
    tab.addEventListener("click", () => {
      state.mobilePane = tab.dataset.pane;
      document.querySelectorAll(".mobile-tab").forEach((t) => t.classList.toggle("is-active", t === tab));
      $("splitStage").classList.toggle("show-original", state.mobilePane === "original");
      $("splitStage").classList.toggle("show-epub", state.mobilePane === "epub");
    });
  });

  // Settings & Report Drawers
  $("settingsBtn").addEventListener("click", () => {
    loadConfig();
    $("settingsBackdrop").hidden = false;
  });
  $("settingsCloseBtn").addEventListener("click", () => { $("settingsBackdrop").hidden = true; });
  $("settingsBackdrop").addEventListener("click", (e) => {
    if (e.target === $("settingsBackdrop")) $("settingsBackdrop").hidden = true;
  });
  $("settingsForm").addEventListener("submit", saveConfig);
  $("testConnBtn").addEventListener("click", testConnection);
  document.querySelectorAll('input[name="preset"]').forEach((r) => {
    r.addEventListener("change", () => {
      document.querySelectorAll(".preset-card").forEach((c) => c.classList.remove("is-selected"));
      r.closest(".preset-card")?.classList.add("is-selected");
    });
  });

  $("openReportBtn").addEventListener("click", openReportDrawer);
  $("sealReportBtn").addEventListener("click", openReportDrawer);
  $("reportCloseBtn").addEventListener("click", () => { $("reportBackdrop").hidden = true; });
  $("reportBackdrop").addEventListener("click", (e) => {
    if (e.target === $("reportBackdrop")) $("reportBackdrop").hidden = true;
  });

  // Review Tray & Modal
  $("reviewTrayBtn").addEventListener("click", () => openReviewModal(0));
  $("reviewCloseBtn").addEventListener("click", closeReviewModal);
  $("reviewBackdrop").addEventListener("click", (e) => {
    if (e.target === $("reviewBackdrop")) closeReviewModal();
  });
  $("reviewPrevBtn").addEventListener("click", () => openReviewModal(state.reviewIndex - 1));
  $("reviewNextBtn").addEventListener("click", () => openReviewModal(state.reviewIndex + 1));

  for (const id of ["cropTop", "cropBottom", "cropLeft", "cropRight"]) {
    $(id).addEventListener("input", () => {
      updateCropSliderLabels();
      clearTimeout(state.cropTimer);
      state.cropTimer = setTimeout(() => refreshReviewCropImage(currentReview()), 120);
    });
  }
  $("haloToggle").addEventListener("change", () => refreshReviewCropImage(currentReview()));

  $("actApproveBtn").addEventListener("click", () => submitReviewAction({ action: "approve" }));
  $("actKeepImageBtn").addEventListener("click", () =>
    submitReviewAction({ action: "keep_as_image", bbox: readCropSliders(), caption_text: null, alt_text: null }),
  );
  $("actCropBtn").addEventListener("click", () =>
    submitReviewAction({ action: "crop_override", bbox: readCropSliders(), pad_px: 0 }),
  );
  $("actEditBtn").addEventListener("click", () => {
    if (state.modalEditMode === "edit") {
      submitReviewAction({ action: "edit_text", content: $("reviewEditArea").value, re_verify_tier0: true });
    } else {
      state.modalEditMode = "edit";
      renderReviewModal();
      $("reviewEditArea").focus();
    }
  });
  $("actChapterBtn").addEventListener("click", () => {
    if (state.modalEditMode === "chapter") {
      submitReviewAction({
        action: "mark_chapter_start",
        title: $("chapterTitleInput").value.trim() || "New Chapter",
        level: Number($("chapterLevelSelect").value) || 1,
      });
    } else {
      state.modalEditMode = "chapter";
      renderReviewModal();
      $("chapterTitleInput").focus();
    }
  });
  $("actSkipBtn").addEventListener("click", () =>
    submitReviewAction({ action: "skip_region", reason: "user_skipped" }),
  );
  $("actAutoRestBtn").addEventListener("click", () => {
    const rev = currentReview();
    if (!rev || rev.severity === "critical") return;
    submitReviewAction({
      action: "auto_approve_rest",
      auto_rule_key: rev.auto_rule_key,
      min_fidelity_floor: 0.65,
    });
  });

  // Keyboard shortcuts when Review Modal is open
  window.addEventListener("keydown", (e) => {
    if ($("reviewBackdrop").hidden) return;
    const tag = document.activeElement?.tagName;
    if (e.key === "Escape") {
      closeReviewModal();
      return;
    }
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
    const k = e.key.toLowerCase();
    if (k === "a") $("actApproveBtn").click();
    else if (k === "i") $("actKeepImageBtn").click();
    else if (k === "c") $("actCropBtn").click();
    else if (k === "e") $("actEditBtn").click();
    else if (k === "m") $("actChapterBtn").click();
    else if (k === "s") $("actSkipBtn").click();
    else if (e.key === "ArrowLeft") openReviewModal(state.reviewIndex - 1);
    else if (e.key === "ArrowRight") openReviewModal(state.reviewIndex + 1);
  });

  window.addEventListener("resize", () => {
    if (state.spotlightPage > 0) {
      const p = state.pages.get(state.spotlightPage);
      if (p) updateScanBeam(p.progressPct, p.stage, !!p.repairLabel);
    }
  });
}

// --- Init ---
applyI18n();
wireEvents();
loadSamples();
loadConfig();
loadInitialJobs();
connectGlobalSse();
