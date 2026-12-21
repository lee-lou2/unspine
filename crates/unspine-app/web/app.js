// unspine — Zero-build ES Module Optical Studio
// Cleanly aligned with Axum 0.8 REST/SSE routes & unspine-core JSON contracts.

const I18N = {
  en: {
    addPdf: "Add File",
    downloadAll: "All (.zip)",
    settings: "Settings",
    downloadEpub: "Download EPUB",
    cancelJob: "Cancel",
    pauseJob: "Pause",
    resumeJob: "Resume",
    dropAnywhere: "Drop PDFs or images to start converting",
    eyebrow: "PDF & Image → EPUB 3.3 Optical Studio",
    heroTitle: "Turn rigid PDFs into living books.",
    heroSub: "Scan PDFs, book photos, and screenshots side by side — into validated, reflowable EPUB 3.3.",
    dropTitle: "Drop PDF or image files here",
    dropHint: "PDF · PNG · JPG · WebP · multiple images combine into 1 EPUB",
    chooseFiles: "Choose PDF / Image",
    modeConvert: "Convert directly",
    modePreflight: "Estimate only ($0)",
    trySample: "Or try an instant showcase ($0 · pre-analyzed)",
    recentQueue: "Recent Conversions",
    openStudio: "Open Studio →",
    hlReflow: "Side-by-side optical scan & reflow",
    hlLayout: "Tables, figures & CJK vertical-rl",
    hlValid: "EPUB 3.3 validated",
    originalPdf: "Original",
    liveEpub: "EPUB Preview",
    liveStream: "Live Stream",
    waitingPage: "Rendering page…",
    legendText: "Text",
    legendFigure: "Figure",
    legendTable: "Table",
    legendSkip: "H/F",
    themeLight: "Light",
    themeSepia: "Sepia",
    themeDark: "Dark",
    readerWaiting: "Converted text, tables, and figures will stream here in real time.",
    bookReady: "Ready to read",
    verifiedBadge: "EPUB 3.3 Verified",
    rasterFallbackNotice: (n) => `${n} page(s) included as original image`,
    textLayerFallbackNotice: (n) => `${n} page(s) fell back to PDF text layer`,
    mixedFallbackNotice: (r, tx) => `${r} image fallback · ${tx} text-layer fallback`,
    blankSkippedNote: (n) => `${n} blank page(s) skipped`,
    intentionalRasterNote: (n) => `${n} image page(s) preserved`,
    viewReport: "Report",
    qualityLabel: "Quality",
    pagesLabel: "Pages",
    followLive: "Follow",
    originalCrop: "Original PDF Region",
    showHalo: "Margin halo",
    proposedEpub: "Converted Result",
    autoApproveSimilar: "Auto-approve similar",
    criticalLocked: "Critical issues require individual review.",
    settingsTitle: "Settings",
    publicModeNote: "Server AI engine is connected. Adjust your personal conversion options below.",
    presetLabel: "Quality Preset",
    presetFast: "Fast",
    presetFastSub: "Text-first",
    presetBalanced: "Balanced",
    presetBalancedSub: "Recommended",
    presetMax: "Max",
    presetMaxSub: "Deep audit",
    hitlLabel: "Review Mode",
    hitlAuto: "Auto (minimal pauses)",
    hitlUncertain: "Ask when uncertain",
    hitlComplex: "Review complex pages",
    hitlReviewLater: "Review later (non-blocking)",
    readerProfileLabel: "Reader Profile",
    horizontalizeLabel: "Convert vertical CJK to horizontal",
    visionLabel: "Vision LLM (OpenAI Schema)",
    baseUrl: "Base URL",
    model: "Model",
    provider: "Provider",
    securityNote: "Keys are write-only and never returned by the API or stored in browser storage.",
    testConnection: "Test Connection",
    saveSettings: "Save",
    reportTitle: "Quality & Audit Report",
    actApprove: "Approve",
    actKeepImage: "Keep as Image",
    actAdjustCrop: "Adjust Crop",
    actEditText: "Edit Text",
    actMarkChapter: "Mark Chapter",
    actSkip: "Skip",
    applyChange: "Apply",
    cancelChange: "Cancel",
    cropTop: "Top",
    cropBottom: "Bottom",
    cropLeft: "Left",
    cropRight: "Right",
    needsReview: (n) => `Needs Review (${n})`,
    analyzingPages: (done, total) => total > 0 ? `Analyzing ${done}/${total}` : "Analyzing…",
    pausedStatus: "Paused",
    cancelledStatus: "Conversion cancelled.",
    preflightSummary: (p, nf, vlm, cost) =>
      `Estimate ($0): ${p} pages · ${nf} fast text · ${vlm} AI vision · Est. $${cost}`,
    queuedToast: (n) => `Started ${n} conversion${n > 1 ? "s" : ""}`,
    queuedImagesToast: (n) => `Combining ${n} images into 1 EPUB`,
    pageDivider: (n) => `PAGE ${n}`,
    confLabel: (pct) => `Confidence ${pct}%`,
    visualFigurePlaceholder: "(Visual figure / cropped region)",
    textCheckHint: "Some digits or symbols differ slightly from the source PDF. Inspect the left crop and click Approve or Edit Text.",
    reviewWaitingPill: (n) => `Review (${n})`,
    reviewLaterPill: (n) => `Optional Review (${n})`,
    reviewFoundToast: (n) => `${n} region${n > 1 ? "s" : ""} flagged for quick review`,
    routes: {
      native_fast_path: "Fast Text",
      native_plus_vlm_region: "Hybrid",
      vlm_anchored: "AI Anchored",
      vlm_image_only: "AI Vision",
      fixed_layout_raster: "Fixed Page",
      skip_blank: "Blank",
    },
    stages: {
      queued: "Queued",
      rendered: "Rendering…",
      planning: "Detecting layout…",
      transcribing: "Reading content…",
      verifying: "Verifying…",
      done: "Done",
    },
    regions: {
      text: "Text",
      paragraph: "Text",
      heading: "Heading",
      figure: "Figure",
      chart: "Chart",
      diagram: "Diagram",
      table: "Table",
      formula: "Math",
      header: "Header",
      footer: "Footer",
      watermark: "Watermark",
      footnote: "Footnote",
      callout: "Callout",
      caption: "Caption",
    },
    moreOptions: "More ▾",
    reviewKinds: {
      figure_crop: "Figure Crop",
      table_crop: "Table Crop",
      tier0_mismatch: "Number / Text Check",
      reading_order: "Reading Order",
      length_exhausted: "Long Page Check",
      chapter_break: "Chapter Break",
    },
    sevLabels: {
      critical: "Critical",
      warn: "Review",
      info: "Info",
    },
  },
  ko: {
    addPdf: "파일 추가",
    downloadAll: "전체 (.zip)",
    settings: "설정",
    downloadEpub: "EPUB 다운로드",
    cancelJob: "취소",
    pauseJob: "일시정지",
    resumeJob: "재개",
    dropAnywhere: "PDF나 이미지를 놓으면 바로 변환합니다",
    eyebrow: "PDF · 이미지 → EPUB 3.3 광학 스튜디오",
    heroTitle: "고정된 PDF와 이미지를 살아있는 책으로.",
    heroSub: "PDF·스캔 사진·스크린샷의 표·그림·한글/CJK 조판을 실시간 분석해 깔끔한 EPUB 3.3으로 변환합니다.",
    dropTitle: "PDF 또는 이미지를 끌어다 놓으세요",
    dropHint: "PDF · PNG · JPG · WebP · 여러 이미지는 한 권의 EPUB으로 묶입니다",
    chooseFiles: "PDF · 이미지 선택",
    modeConvert: "바로 변환",
    modePreflight: "사전 견적만 ($0)",
    trySample: "또는 사전 분석된 샘플로 즉시 체험하기 ($0)",
    recentQueue: "최근 변환 작업",
    openStudio: "스튜디오 열기 →",
    hlReflow: "원본·EPUB 나란히 실시간 비교",
    hlLayout: "표·그림·다단·세로쓰기 자동 구조화",
    hlValid: "EPUB 3.3 자동 검증",
    originalPdf: "원본",
    liveEpub: "EPUB 미리보기",
    liveStream: "실시간 전체 보기",
    waitingPage: "페이지 렌더링 중…",
    legendText: "본문",
    legendFigure: "그림",
    legendTable: "표·수식",
    legendSkip: "머리말/꼬리말",
    themeLight: "라이트",
    themeSepia: "세피아",
    themeDark: "다크",
    readerWaiting: "왼쪽에서 페이지를 스캔하면 제목, 본문, 표, 그림이 이곳에 실시간으로 채워집니다.",
    bookReady: "EPUB 준비 완료",
    verifiedBadge: "EPUB 3.3 검증 완료",
    rasterFallbackNotice: (n) => `${n}쪽은 원본 이미지로 포함됨 (텍스트 추출 불가)`,
    textLayerFallbackNotice: (n) => `${n}쪽은 PDF 원문 텍스트 레이어로 대체됨`,
    mixedFallbackNotice: (r, tx) => `원본 이미지 ${r}쪽 · 텍스트 레이어 대체 ${tx}쪽`,
    blankSkippedNote: (n) => `빈 쪽 ${n}쪽 건너뜀`,
    intentionalRasterNote: (n) => `표지·그림 ${n}쪽 원판 유지`,
    viewReport: "상세 리포트",
    qualityLabel: "품질",
    pagesLabel: "쪽",
    followLive: "자동 따라가기",
    originalCrop: "원본 PDF 영역",
    showHalo: "주변 여백 포함",
    proposedEpub: "변환 결과",
    autoApproveSimilar: "비슷한 항목 모두 승인",
    criticalLocked: "심각 항목은 개별 확인이 필요합니다.",
    settingsTitle: "설정",
    publicModeNote: "서버 AI 엔진이 연결되어 있습니다. 아래 개인 변환 옵션만 자유롭게 조정하세요.",
    presetLabel: "품질 프리셋",
    presetFast: "빠름",
    presetFastSub: "텍스트 우선",
    presetBalanced: "균형",
    presetBalancedSub: "권장 기본값",
    presetMax: "정밀",
    presetMaxSub: "전체 심층 검증",
    hitlLabel: "검수 방식",
    hitlAuto: "자동 (최소 개입)",
    hitlUncertain: "불확실한 영역만 확인",
    hitlComplex: "복잡한 페이지 확인",
    hitlReviewLater: "나중에 확인 (즉시 완료)",
    readerProfileLabel: "리더 프로필",
    horizontalizeLabel: "세로쓰기 문서를 가로쓰기로 변환",
    visionLabel: "비전 LLM (OpenAI 스키마)",
    baseUrl: "Base URL",
    model: "모델",
    provider: "제공자",
    securityNote: "API 키는 쓰기 전용이며 API 응답이나 브라우저 저장소에 저장·노출되지 않습니다.",
    testConnection: "연결 테스트",
    saveSettings: "저장",
    reportTitle: "품질 및 검증 리포트",
    actApprove: "승인",
    actKeepImage: "이미지로 유지",
    actAdjustCrop: "영역 조정",
    actEditText: "텍스트 수정",
    actMarkChapter: "장 시작 지정",
    actSkip: "건너뛰기",
    applyChange: "적용",
    cancelChange: "취소",
    cropTop: "위",
    cropBottom: "아래",
    cropLeft: "왼쪽",
    cropRight: "오른쪽",
    needsReview: (n) => `검수 필요 (${n})`,
    analyzingPages: (done, total) => total > 0 ? `분석 중 ${done}/${total}쪽` : "분석 중…",
    pausedStatus: "일시정지됨",
    cancelledStatus: "변환이 취소되었습니다.",
    preflightSummary: (p, nf, vlm, cost) =>
      `사전 견적 ($0): 총 ${p}쪽 · 고속 텍스트 ${nf}쪽 · AI 비전 ${vlm}쪽 · 예상 비용 $${cost}`,
    queuedToast: (n) => `${n}건 변환을 시작했습니다`,
    queuedImagesToast: (n) => `이미지 ${n}장을 한 권의 EPUB으로 변환합니다`,
    pageDivider: (n) => `${n}쪽`,
    confLabel: (pct) => `신뢰도 ${pct}%`,
    visualFigurePlaceholder: "(이미지·그림 영역)",
    textCheckHint: "원본과 일부 숫자·기호 차이가 감지되었습니다. 왼쪽 원본을 확인한 뒤 승인하거나 텍스트를 수정하세요.",
    reviewWaitingPill: (n) => `검수 대기 (${n})`,
    reviewLaterPill: (n) => `선택 검수 (${n})`,
    reviewFoundToast: (n) => `확인이 필요한 영역 ${n}건이 감지되었습니다`,
    routes: {
      native_fast_path: "고속 텍스트",
      native_plus_vlm_region: "하이브리드",
      vlm_anchored: "AI 정밀 분석",
      vlm_image_only: "AI 비전 스캔",
      fixed_layout_raster: "이미지 유지",
      skip_blank: "빈 페이지",
    },
    stages: {
      queued: "대기 중",
      rendered: "렌더링 중…",
      planning: "레이아웃 감지 중…",
      transcribing: "내용 추출 중…",
      verifying: "품질 검증 중…",
      done: "완료",
    },
    regions: {
      text: "본문",
      paragraph: "본문",
      heading: "제목",
      figure: "그림",
      chart: "차트",
      diagram: "다이어그램",
      table: "표",
      formula: "수식",
      header: "머리말",
      footer: "꼬리말",
      watermark: "워터마크",
      footnote: "각주",
      callout: "콜아웃",
      caption: "캡션",
    },
    moreOptions: "기타 옵션 ▾",
    reviewKinds: {
      figure_crop: "그림 자르기 확인",
      table_crop: "표 자르기 확인",
      tier0_mismatch: "숫자·글자 누락 확인",
      reading_order: "읽는 순서 확인",
      length_exhausted: "긴 페이지 누락 확인",
      chapter_break: "장 구분 확인",
    },
    sevLabels: {
      critical: "필수 확인",
      warn: "확인 권장",
      info: "참고",
    },
  },
};

const READER_THEMES = {
  light: { bg: "#FFFEFC", fg: "#1C1A17" },
  sepia: { bg: "#F5EFE1", fg: "#372D21" },
  dark: { bg: "#181715", fg: "#EAE6DE" },
};

const DEFAULT_SAMPLES = [
  { id: "ko-annual-report", title: "2026 지속가능경영 연차보고서", language: "ko", description: "KPI cards, bar chart figure extraction, and rowspan/colspan ESG table", pages: 2 },
  { id: "en-math-code", title: "Lecture 7: Variational Inference & Sparse Attention", language: "en", description: "Equations, dark code block, and spanned benchmark table", pages: 2 },
  { id: "ja-tategaki-ruby", title: "夕暮れの古書店で", language: "ja", description: "Japanese vertical-rl novel with furigana ruby annotations", pages: 2 },
  { id: "ko-aged-scan", title: "도서관과 기억의 기록", language: "ko", description: "Yellowed, skewed archival scan restored into 3 chapters, blockquote, and footnotes", pages: 3 },
  { id: "img-ko-novel-phone", title: "바닷마을의 편지 (사진 4장)", language: "ko", description: "4 smartphone photos with EXIF rotation restored into clean reflowable prose", pages: 4 },
  { id: "img-ko-blog-shots", title: "엔지니어링 노트 (스크린샷 2장)", language: "ko", description: "Light mobile article and dark desktop Rust code with callouts and nested TOC", pages: 2 },
];

const state = {
  lang: (navigator.language || "en").toLowerCase().startsWith("ko") ? "ko" : "en",
  studioTheme: "light",
  readerTheme: "light",
  readerFontPx: 16,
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
  localJobOpts: null,
  cropTimer: null,
  sequencerTimer: null,
  sequencerQueue: [],
  iframeDocReady: false,
  liveRenderPending: false,
  mobilePane: "original",
  latestReport: null,
  samples: DEFAULT_SAMPLES,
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

function isPublicMode() {
  return !!state.config?.limits?.public_mode;
}

const SAMPLE_LOCALIZED = {
  "ko-annual-report": {
    ko: { badge: "PDF · 표/차트", title: "지속가능경영 연차보고서", description: "KPI 카드 · 막대 차트 추출 · 병합 표" },
    en: { badge: "PDF · Chart", title: "Korean ESG Report", description: "KPI cards, bar chart & spanned table" },
  },
  "en-math-code": {
    ko: { badge: "PDF · 수식/코드", title: "CS 강의노트 (수식·코드)", description: "수식 · 다크 코드 블록 · 벤치마크 표" },
    en: { badge: "PDF · Math/Code", title: "CS Lecture Notes", description: "Equations, code block & benchmark table" },
  },
  "ja-tategaki-ruby": {
    ko: { badge: "PDF · 세로/루비", title: "일본어 세로쓰기 소설", description: "세로 조판 · 후리가나 루비 완벽 복원" },
    en: { badge: "PDF · Ruby", title: "Japanese Vertical Novel", description: "Vertical-rl prose & furigana ruby" },
  },
  "ko-aged-scan": {
    ko: { badge: "PDF · 낡은 스캔", title: "오래된 도서관 스캔본", description: "변색·기울어짐 · 3장 분리 · 인용·각주" },
    en: { badge: "PDF · Scan", title: "Aged Archival Scan", description: "Skewed 0-char scan · 3 chapters & notes" },
  },
  "img-ko-novel-phone": {
    ko: { badge: "사진 4장 · EXIF", title: "책 촬영 사진 (바닷마을의 편지)", description: "회전된 폰 사진 4장을 한 권의 본문으로" },
    en: { badge: "4 Photos · EXIF", title: "Phone Book Photos", description: "EXIF-rotated desk photos → clean EPUB" },
  },
  "img-ko-blog-shots": {
    ko: { badge: "스크린샷 · 코드", title: "기술 블로그 캡처 2장", description: "라이트 모바일 글 · 다크 Rust 코드 · 콜아웃" },
    en: { badge: "Shots · Code", title: "Blog Screenshots", description: "Light article + dark Rust code & callouts" },
  },
};

function normalizeSampleMeta(s) {
  const idKey = String(s.id || "").replaceAll("_", "-");
  const mapped = SAMPLE_LOCALIZED[idKey] || SAMPLE_LOCALIZED[s.id];
  const pages = Number(s.pages || 0);
  const tag = pages > 0
    ? (state.lang === "ko" ? `${pages}쪽 · 즉시` : `${pages}p · Instant`)
    : (state.lang === "ko" ? "즉시" : "Instant");
  if (mapped) {
    const loc = mapped[state.lang] || mapped.en;
    return { badge: loc.badge, tag, title: loc.title, description: loc.description };
  }
  const rawLang = String(s.language || "").toUpperCase();
  const badge = rawLang.startsWith("ZH") ? "ZH" : rawLang.slice(0, 2) || "PDF";
  return { badge, tag, title: s.title || s.id, description: s.description || (pages ? `${pages} pp` : "") };
}

function applyI18n() {
  document.documentElement.lang = state.lang;
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    const val = t(key);
    if (typeof val === "string") el.textContent = val;
  });
  $("langToggleBtn").textContent = state.lang.toUpperCase();
  renderSamples();
  applyServerLimits(state.config);
  renderChapterSelect();
  updateJobControls();
  updateTelemetry();
  updateReviewTrayBadge();
  if (!$("completionSeal").hidden && state.latestReport) {
    showCompletionSeal(state.latestReport);
  }
  const activePage = state.pages.get(state.spotlightPage);
  if (activePage) {
    renderLeftBadges(activePage);
    renderRegionOverlays(activePage);
  }
  if (!$("reviewBackdrop").hidden) renderReviewModal();
}

function toast(msg, kind = "") {
  const root = $("toastRoot");
  // Keep toast stack clean: replace any previous toast so rapid actions never pile up.
  root.innerHTML = "";
  const el = document.createElement("div");
  el.className = `toast ${kind ? `is-${kind}` : ""}`;
  el.textContent = msg;
  root.appendChild(el);
  setTimeout(() => { if (el.parentNode === root) el.remove(); }, 2800);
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
  $("studioFileBar").hidden = !isStudio;
  $("downloadEpubBtn").hidden = !isStudio;
  if (!isStudio) {
    $("jobControlGroup").hidden = true;
    $("topReviewPillBtn").hidden = true;
    $("verifiedPillBtn").hidden = true;
    $("topProgressTrack").hidden = true;
  } else {
    updateJobControls();
  }
}

// --- Samples & Config Boot ---
async function loadSamples() {
  try {
    const fetched = await apiFetch("/api/samples");
    if (Array.isArray(fetched) && fetched.length > 0) state.samples = fetched;
  } catch {
    /* keep defaults */
  }
  renderSamples();
}

function renderSamples() {
  const root = $("samplePills");
  root.innerHTML = "";
  for (const s of state.samples) {
    const meta = normalizeSampleMeta(s);
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "sample-card";
    btn.dataset.sampleId = s.id;
    btn.innerHTML = `
      <div class="sample-card-top">
        <span class="sample-lang">${escapeHtml(meta.badge)}</span>
        <span class="sample-meta">
          <span class="sample-instant">${escapeHtml(meta.tag)}</span>
          <span class="sample-arrow" aria-hidden="true">→</span>
        </span>
      </div>
      <div class="sample-text">
        <span class="sample-title">${escapeHtml(meta.title)}</span>
        ${meta.description ? `<span class="sample-desc">${escapeHtml(meta.description)}</span>` : ""}
      </div>
    `;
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
          ? `오늘의 서버 변환 예산($${spent} / $${cap})이 모두 소진되어 새 변환이 일시 중단되었습니다. 00:00 UTC에 자동 초기화되며, 내장 샘플은 계속 체험할 수 있습니다.`
          : `Today's server budget ($${spent} / $${cap} USD) has been reached. New conversions resume at 00:00 UTC — built-in samples remain available.`;
      banner.hidden = false;
    } else {
      banner.hidden = true;
    }
  }

  const dropHint = $("dropHintText");
  if (dropHint && limits.max_upload_mb) {
    const parts = [];
    parts.push(state.lang === "ko" ? `최대 ${limits.max_upload_mb} MB` : `up to ${limits.max_upload_mb} MB`);
    if (limits.max_pages_per_pdf > 0) {
      parts.push(state.lang === "ko" ? `최대 ${limits.max_pages_per_pdf}쪽` : `max ${limits.max_pages_per_pdf} pages`);
    }
    if (limits.max_files_per_upload > 0) {
      parts.push(state.lang === "ko" ? `한 번에 ${limits.max_files_per_upload}개` : `up to ${limits.max_files_per_upload} files`);
    }
    dropHint.textContent =
      state.lang === "ko"
        ? `PDF · PNG · JPG · WebP (여러 이미지는 한 권으로 합쳐짐) · ${parts.join(" · ")}`
        : `PDF · PNG · JPG · WebP (multiple images combine into 1 EPUB) · ${parts.join(" · ")}`;
  }

  const maxCostEl = $("cfgMaxCost");
  if (maxCostEl && limits.max_cost_usd_cap > 0) {
    maxCostEl.max = String(limits.max_cost_usd_cap);
  }

  const pub = !!limits.public_mode;
  $("publicModeNotice").hidden = !pub;
  $("providerConfigGroup").hidden = pub;
  $("testConnBtn").hidden = pub;
  const pauseBtn = $("jobPauseBtn");
  if (pauseBtn) pauseBtn.hidden = pub;
  $("providerConfigGroup").querySelectorAll("input, select, textarea").forEach((el) => {
    el.disabled = pub;
  });
}

function updateProviderDot(cfg) {
  const dot = $("providerStatusDot");
  if (!cfg) return;
  const ok = cfg.vision?.key_configured || cfg.limits?.public_mode;
  dot.className = `status-dot ${ok ? "dot-ok" : "dot-warn"}`;
  dot.title = ok
    ? (state.lang === "ko" ? "AI 엔진 연결됨" : "AI engine ready")
    : (state.lang === "ko" ? "라이브 변환을 위해 API 키 설정 필요 (샘플은 바로 체험 가능)" : "Configure API key for live PDFs (samples work without keys)");
}

function populateConfigForm(cfg) {
  if (!cfg) return;
  const activePreset = state.localJobOpts?.preset || cfg.preset || "balanced";
  document.querySelectorAll('input[name="preset"]').forEach((r) => {
    r.checked = r.value === activePreset;
    r.closest(".preset-card")?.classList.toggle("is-selected", r.checked);
  });
  $("cfgHitlMode").value = state.localJobOpts?.hitl_mode || cfg.hitl_mode || "review_later";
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

  $("cfgReaderProfile").value = state.localJobOpts?.reader_profile || cfg.epub?.reader_profile || "universal";
  $("cfgHorizontalize").checked =
    state.localJobOpts?.horizontalize_vertical !== undefined
      ? !!state.localJobOpts.horizontalize_vertical
      : !!cfg.epub?.horizontalize_vertical;
}

async function saveConfig(ev) {
  ev.preventDefault();
  const preset = document.querySelector('input[name="preset"]:checked')?.value || "balanced";
  if (isPublicMode()) {
    state.localJobOpts = {
      preset,
      hitl_mode: $("cfgHitlMode").value,
      reader_profile: $("cfgReaderProfile").value,
      horizontalize_vertical: $("cfgHorizontalize").checked,
    };
    $("settingsBackdrop").hidden = true;
    toast(
      state.lang === "ko"
        ? "개인 변환 옵션이 적용되었습니다"
        : "Personal conversion options saved",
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
  };
  const vKey = $("cfgVisionKey").value.trim();
  if (vKey) patch.vision_api_key = vKey;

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
    $("settingsBackdrop").hidden = true;
    toast(state.lang === "ko" ? "설정이 저장되었습니다" : "Settings saved", "ok");
  } catch (err) {
    toast(err.message, "error");
  }
}

async function testConnection() {
  const box = $("testResultBox");
  box.hidden = false;
  box.textContent = state.lang === "ko" ? "연결 확인 중…" : "Testing endpoints…";
  try {
    const res = await apiFetch("/api/config/test", { method: "POST" });
    box.innerHTML = `
      <div><strong>Vision:</strong> ${res.vision_ok ? "OK" : "FAIL"} (${res.vision_ms}ms) — ${escapeHtml(res.vision_detail)}</div>
    `;
  } catch (err) {
    box.textContent = `Test failed: ${err.message}`;
  }
}

// --- Multi-File Upload & Sample Launch ---
async function uploadFiles(fileList) {
  const picked = Array.from(fileList || []).filter((f) => f && f.size > 0);
  if (picked.length === 0) return;

  const isImgFile = (f) =>
    (f.type && f.type.startsWith("image/")) ||
    /\.(png|jpe?g|webp|gif|bmp|tiff?)$/i.test(f.name || "");
  const imgCount = picked.filter(isImgFile).length;
  const pdfCount = picked.length - imgCount;

  const form = new FormData();
  for (const f of picked) form.append("files[]", f, f.name);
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
    if (isPublicMode()) connectGlobalSse();
    if (batch.jobs?.length) {
      selectJob(batch.jobs[0].job_id);
      switchView("studio");
    }
    if (imgCount > 1 && pdfCount === 0) {
      toast(t("queuedImagesToast")(imgCount), "ok");
    } else {
      toast(t("queuedToast")(batch.jobs?.length || 1), "ok");
    }
  } catch (err) {
    toast(err.message, "error");
    if (err.status === 429 || err.status === 402) loadConfig();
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
    if (isPublicMode()) connectGlobalSse();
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

  const makePills = (container) => {
    container.innerHTML = "";
    for (const j of all) {
      const pct = j.total_pages > 0 ? Math.min(1, j.completed_pages / j.total_pages) : 0;
      const circ = 2 * Math.PI * 5.5;
      const offset = circ * (1 - pct);
      const ringCls =
        j.status === "completed" ? "is-done" :
        j.pending_reviews > 0 ? "is-warn" :
        j.status === "failed" || j.status === "cancelled" ? "is-fail" : "";
      const pill = document.createElement("button");
      pill.type = "button";
      pill.className = `queue-pill ${j.job_id === state.activeJobId ? "is-active" : ""}`;
      pill.innerHTML = `
        <svg class="ring-svg" viewBox="0 0 15 15" aria-hidden="true">
          <circle class="ring-bg" cx="7.5" cy="7.5" r="5.5"></circle>
          <circle class="ring-fg ${ringCls}" cx="7.5" cy="7.5" r="5.5" stroke-dasharray="${circ}" stroke-dashoffset="${offset}"></circle>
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
  $("downloadBatchBtn").hidden = !(state.activeView === "studio" && state.activeBatchId && batchJobs.length >= 2);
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
          const rep = parsed.payload.report;
          if (rep?.structure_proxy_score != null) {
            snap.structure_proxy_score = rep.structure_proxy_score;
          }
          if (Array.isArray(rep?.degraded_raster_pages)) {
            snap.degraded_raster_pages = rep.degraded_raster_pages;
          }
          if (Array.isArray(rep?.intentional_raster_pages)) {
            snap.intentional_raster_pages = rep.intentional_raster_pages;
          }
          if (Array.isArray(rep?.blank_skipped_pages)) {
            snap.blank_skipped_pages = rep.blank_skipped_pages;
          }
          if (Array.isArray(rep?.text_layer_fallback_pages)) {
            snap.text_layer_fallback_pages = rep.text_layer_fallback_pages;
          }
        } else if (name === "job_failed") {
          snap.status = "failed";
          snap.error = parsed.payload.message;
        }
        renderQueue();
        if (parsed.job_id === state.activeJobId) updateJobControls();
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
  if (state.sequencerTimer) {
    clearTimeout(state.sequencerTimer);
    state.sequencerTimer = null;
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
  state.followLive = true;
  $("followLiveCheckbox").checked = true;

  $("regionLayer").innerHTML = "";
  $("legendPill").hidden = true;
  $("pageImage").hidden = true;
  $("pagePlaceholder").hidden = false;
  $("scanBeam").hidden = true;
  $("completionSeal").hidden = true;
  $("statusBanner").hidden = true;
  $("readerEmptyState").hidden = false;
  $("readerIframe").hidden = true;
  $("readerIframe").srcdoc = "";
  const mobDot = $("mobileEpubReadyDot");
  if (mobDot) mobDot.hidden = true;
  renderChapterSelect();

  const snap = state.jobs.get(jobId);
  if (snap?.batch_id) state.activeBatchId = snap.batch_id;
  updateDownloadButton();
  updateJobControls();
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
    updateJobControls();
    if (fresh.status === "completed") {
      loadReport(jobId).then((r) => {
        if (fresh.epub_ready) showCompletionSeal(r);
        updateJobControls();
      }).catch(() => {});
    }
  } catch (err) {
    toast(err.message, "error");
  }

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
        handleJobEvent(JSON.parse(ev.data));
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
      updateJobControls();
      break;

    case "preflight_ready":
      // Show preflight banner ONLY when user explicitly ran dry-run (estimate only) or while estimating before pages complete.
      if (pl.dry_run || $("dryRunCheckbox").checked) {
        showBanner(
          t("preflightSummary")(
            pl.total_pages,
            pl.estimated_native_pages,
            pl.estimated_vlm_pages,
            Number(pl.estimated_cost_usd || 0).toFixed(4),
          ),
          "is-info",
        );
      }
      break;

    case "page_rendered": {
      const p = getOrCreatePage(pl.page_num);
      p.previewUrl = pl.preview_url || `/api/jobs/${encodeURIComponent(ev.job_id)}/pages/${pl.page_num}/image?variant=preview`;
      if (p.stage === "queued") p.stage = "rendered";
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
      if (state.followLive && state.spotlightPage === 0) {
        spotlightPage(pl.page_num, false);
      }
      if (state.spotlightPage === pl.page_num) {
        renderLeftBadges(p);
        updateScanBeam(p.progressPct, p.stage, !!p.repairLabel);
      }
      renderFilmstrip();
      break;
    }

    case "page_repair_started": {
      const p = getOrCreatePage(pl.page_num);
      p.repairLabel = state.lang === "ko" ? `정밀 보정 중…` : `Refining…`;
      if (state.spotlightPage === pl.page_num) {
        renderLeftBadges(p);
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
      // Always stream every transcribed page in page order so nothing is ever skipped!
      if (state.selectedChapter === "__live__") {
        appendLiveFragment(p, state.followLive && state.spotlightPage === pl.page_num);
        if (pl.figure_count > 0 && state.spotlightPage === pl.page_num && !isReducedMotion()) {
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
        renderLeftBadges(p);
        updateTelemetry();
      }
      renderFilmstrip();
      break;
    }

    case "rate_limit_backoff":
      showBanner(
        state.lang === "ko"
          ? `요청 속도 조절 중 · ${(pl.wait_ms / 1000).toFixed(1)}초 후 자동 재시도합니다`
          : `${pl.provider} rate-limit backoff · retrying in ${(pl.wait_ms / 1000).toFixed(1)}s`,
        "is-warn",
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
      updateJobControls();
      renderFilmstrip();
      if (state.spotlightPage === item.page_num) renderRegionOverlays(p);

      // Non-blocking review notification (never hijack the screen mid-view).
      if (!state.autoOpenedReviewForJob.has(ev.job_id)) {
        state.autoOpenedReviewForJob.add(ev.job_id);
        toast(t("reviewFoundToast")(state.reviews.length));
      }
      break;
    }

    case "review_resolved": {
      state.reviews = state.reviews.filter((r) => r.review_id !== pl.review_id);
      const p = getOrCreatePage(pl.page_num);
      p.hasReview = state.reviews.some((r) => r.page_num === pl.page_num);
      if (snap) snap.pending_reviews = state.reviews.length;
      updateReviewTrayBadge();
      updateJobControls();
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
      if (state.followLive) {
        enqueueSpotlight(pl.page_num);
      }
      updateTelemetry();
      updateJobControls();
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
        if (pl.report?.pages_total) snap.completed_pages = pl.report.pages_total;
        if (!pl.dry_run) snap.epub_ready = true;
        if (pl.report?.structure_proxy_score != null) {
          snap.structure_proxy_score = pl.report.structure_proxy_score;
        }
        snap.degraded_raster_pages = getDegradedRasterPages(snap, pl.report);
        snap.intentional_raster_pages = getIntentionalRasterPages(snap, pl.report);
        snap.blank_skipped_pages = getBlankSkippedPages(snap, pl.report);
        snap.text_layer_fallback_pages = getTextLayerFallbackPages(snap, pl.report);
      }
      state.latestReport = pl.report || null;
      if (snap?.epub_ready) {
        // Clear any transient backoff/info banners when finished cleanly
        if (!$("dryRunCheckbox").checked) $("statusBanner").hidden = true;
        showCompletionSeal(pl.report);
      }
      updateDownloadButton();
      updateJobControls();
      updateTelemetry();
      renderQueue();
      refreshChapters();
      if (state.activeJobId) {
        const jid = state.activeJobId;
        apiFetch(`/api/jobs/${encodeURIComponent(jid)}`)
          .then((fresh) => {
            if (fresh && state.activeJobId === jid) {
              state.jobs.set(jid, fresh);
              updateJobControls();
              if (fresh.epub_ready) showCompletionSeal(state.latestReport);
            }
          })
          .catch(() => {});
      }
      break;

    case "job_failed":
      if (snap) {
        snap.status = "failed";
        snap.error = pl.message;
      }
      showBanner(
        state.lang === "ko" ? `변환 실패: ${pl.message}` : `Conversion failed: ${pl.message}`,
        "is-error",
      );
      updateJobControls();
      renderQueue();
      break;
  }
}

function severityRank(s) {
  return s === "critical" ? 3 : s === "warn" ? 2 : 1;
}

// --- Ordered Playback Sequencer ---
function enqueueSpotlight(pageNum) {
  if (!state.sequencerQueue.includes(pageNum)) {
    state.sequencerQueue.push(pageNum);
    state.sequencerQueue.sort((a, b) => a - b);
  }
  pumpSequencer();
}

function pumpSequencer() {
  if (state.sequencerTimer || !state.followLive) return;
  if (state.sequencerQueue.length === 0) return;

  const backlog = state.sequencerQueue.length;
  let delay = 360;
  if (backlog >= 6) delay = 80;
  else if (backlog >= 3) delay = 180;

  state.sequencerTimer = setTimeout(() => {
    state.sequencerTimer = null;
    const next = state.sequencerQueue.shift();
    if (next != null) spotlightPage(next, true);
    pumpSequencer();
  }, isReducedMotion() ? 50 : delay);
}

function spotlightPage(pageNum, animateTurn) {
  const prev = state.spotlightPage;
  state.spotlightPage = pageNum;
  const p = getOrCreatePage(pageNum);

  if (animateTurn && prev > 0 && prev !== pageNum && !isReducedMotion()) {
    const card = $("pageCard");
    card.classList.add("is-turning-out");
    setTimeout(() => {
      card.classList.remove("is-turning-out");
      card.classList.add("is-turning-in");
      renderLeftPage(p);
      requestAnimationFrame(() => {
        requestAnimationFrame(() => card.classList.remove("is-turning-in"));
      });
    }, 150);
  } else {
    renderLeftPage(p);
  }

  if (state.selectedChapter === "__live__" && p.htmlFragment) {
    appendLiveFragment(p, true);
  }
  updateTelemetry();
  renderFilmstrip();
}

// --- Left Pane Optical Scanner ---
function renderLeftPage(p) {
  const snap = state.jobs.get(state.activeJobId);
  $("leftPageBadge").textContent = `${p.pageNum} / ${snap?.total_pages || "—"}`;
  const mobNum = $("mobilePageNum");
  if (mobNum) mobNum.textContent = `${p.pageNum}/${snap?.total_pages || "—"}`;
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
  const routesMap = t("routes") || {};
  if (p.route) {
    routeEl.textContent = routesMap[p.route] || p.route;
    routeEl.hidden = false;
  } else {
    routeEl.hidden = true;
  }

  const stageEl = $("scanStageLabel");
  const stagesMap = t("stages") || {};
  const label = p.repairLabel || (p.stage && p.stage !== "queued" ? (stagesMap[p.stage] || p.stage) : "");
  stageEl.textContent = label;
  stageEl.className = `scan-stage-label ${p.repairLabel ? "is-repair" : p.stage === "done" ? "is-done" : ""}`;
}

function renderRegionOverlays(p) {
  const layer = $("regionLayer");
  layer.innerHTML = "";
  const hasBoxes = p.bboxPrecision !== "unavailable" && p.regions.length > 0;
  $("legendPill").hidden = !hasBoxes;
  if (!hasBoxes) return;

  const regLabels = t("regions") || {};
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

    const tag = document.createElement("span");
    tag.className = "region-tag";
    const baseName = regLabels[reg.kind] || reg.kind.replaceAll("_", " ");
    tag.textContent = hasRev ? `${baseName} !` : baseName;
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
  const sx = left.left + left.width * 0.52;
  const sy = left.top + left.height * Math.max(0.2, state.beamY);
  const ex = right.left + right.width * 0.45;
  const ey = right.top + right.height * 0.42;
  ghost.style.left = `${sx}px`;
  ghost.style.top = `${sy}px`;
  $("fxLayer").appendChild(ghost);
  requestAnimationFrame(() => {
    ghost.style.transform = `translate(${ex - sx}px, ${ey - sy}px) scale(0.72)`;
    ghost.style.opacity = "0";
  });
  setTimeout(() => ghost.remove(), 440);
}

// --- Right Pane Sandboxed EPUB Reader ---
function ensureLiveIframe() {
  const iframe = $("readerIframe");
  if (state.iframeDocReady && !iframe.hidden) return;
  $("readerEmptyState").hidden = true;
  iframe.hidden = false;
  const theme = READER_THEMES[state.readerTheme] || READER_THEMES.light;
  const isCompact = window.innerWidth <= 640;
  const pad = isCompact ? "18px 18px 44px" : "28px 32px 56px";
  const baseCss = `
    <meta charset="UTF-8">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:;">
    <base href="${escapeHtml(window.location.origin)}/">
    <style id="unspine-host-style">
      html, body {
        margin: 0;
        padding: ${pad};
        background: ${theme.bg};
        color: ${theme.fg};
        font-size: ${state.readerFontPx}px;
        transition: background 180ms, color 180ms;
      }
      body {
        max-width: 64ch;
        margin: 0 auto;
        line-height: 1.78;
        word-break: keep-all;
        overflow-wrap: break-word;
        font-family: "Noto Serif KR", "AppleMyungjo", "Iowan Old Style", Georgia, serif;
      }
      h1, h2, h3 {
        font-family: "Pretendard Variable", "Pretendard", "Inter", -apple-system, sans-serif;
        letter-spacing: -0.02em;
        line-height: 1.35;
      }
      img { max-width: 100%; height: auto; border-radius: 6px; display: block; margin: 1em auto; }
      table { width: 100%; border-collapse: collapse; margin: 1.2em 0; font-size: 0.9em; }
      th, td { border: 1px solid rgba(128, 128, 128, 0.25); padding: 6px 10px; text-align: left; }
      th { background: rgba(128, 128, 128, 0.08); font-weight: 600; }
      .page-chunk { margin-bottom: 1.8em; animation: matIn 260ms cubic-bezier(0.22,1,0.36,1) both; }
      .page-divider {
        display: inline-block;
        font: 600 10px ui-monospace, monospace;
        letter-spacing: 0.05em;
        opacity: 0.42;
        border: 1px solid currentColor;
        border-radius: 999px;
        padding: 1px 8px;
        margin-bottom: 10px;
      }
      .is-hl { outline: 2px solid #3B5BDB; outline-offset: 4px; border-radius: 4px; }
      @keyframes matIn { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: translateY(0); } }
      @media (prefers-reduced-motion: reduce) { .page-chunk { animation: none; } }
    </style>
    <style id="unspine-epub-css">${state.epubCss.replaceAll("</style", "<\\/style")}</style>
  `;
  iframe.srcdoc = `<!DOCTYPE html><html><head>${baseCss}</head><body id="liveRoot"></body></html>`;
  state.iframeDocReady = true;
}

function appendLiveFragment(p, shouldScroll = false) {
  if (!p.htmlFragment) return;
  ensureLiveIframe();
  const iframe = $("readerIframe");
  const apply = () => {
    const doc = iframe.contentDocument;
    if (!doc || !doc.body) return;
    let sec = doc.querySelector(`section.page-chunk[data-chunk-page="${p.pageNum}"]`);
    if (!sec) {
      sec = doc.createElement("section");
      sec.className = "page-chunk";
      sec.dataset.chunkPage = String(p.pageNum);
      // Insert in ascending page order even when backend completes out-of-order!
      const nextEl = Array.from(doc.body.querySelectorAll("section.page-chunk[data-chunk-page]")).find(
        (el) => Number(el.dataset.chunkPage) > p.pageNum,
      );
      if (nextEl) doc.body.insertBefore(sec, nextEl);
      else doc.body.appendChild(sec);
    }
    sec.innerHTML = `<div class="page-divider">${escapeHtml(t("pageDivider")(p.pageNum))}</div>${p.htmlFragment}`;
    if (shouldScroll) {
      sec.scrollIntoView({ behavior: isReducedMotion() ? "auto" : "smooth", block: "nearest" });
    }
    const mobDot = $("mobileEpubReadyDot");
    if (mobDot) mobDot.hidden = false;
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
  sel.innerHTML = `<option value="__live__">${escapeHtml(t("liveStream"))}</option>`;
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
    if (sorted.length === 0) {
      $("readerEmptyState").hidden = false;
      $("readerIframe").hidden = true;
      return;
    }
    ensureLiveIframe();
    const iframe = $("readerIframe");
    const renderAll = () => {
      for (const p of sorted) appendLiveFragment(p, false);
    };
    if (iframe.contentDocument?.readyState === "complete" && iframe.contentDocument?.getElementById("liveRoot")) {
      renderAll();
    } else {
      iframe.addEventListener("load", renderAll, { once: true });
    }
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

function normalizePageNums(list) {
  if (!Array.isArray(list)) return [];
  const out = new Set();
  for (const n of list) {
    const v = Number(n);
    if (Number.isFinite(v) && v > 0) out.add(v);
  }
  return Array.from(out).sort((a, b) => a - b);
}

function getDegradedRasterPages(snap, report) {
  // Prefer canonical logical page lists from finalized report/snapshot so 2-up spread
  // physical SSE page keys are never mixed with remapped logical page numbers.
  if (Array.isArray(report?.degraded_raster_pages)) {
    return normalizePageNums(report.degraded_raster_pages);
  }
  if (
    Array.isArray(snap?.degraded_raster_pages) &&
    (snap.status === "completed" || snap.degraded_raster_pages.length > 0)
  ) {
    return normalizePageNums(snap.degraded_raster_pages);
  }
  if (report) {
    const pages = [];
    if (Array.isArray(report.pages)) {
      for (const p of report.pages) {
        if (p?.state === "fallback_raster" && p.page_num != null) pages.push(Number(p.page_num));
      }
    }
    if (Array.isArray(report.degraded_pages)) {
      for (const d of report.degraded_pages) {
        if (
          d?.page_num != null &&
          (d.reason === "raster_fallback" || String(d.detail || "").includes("FixedLayoutRaster"))
        ) {
          pages.push(Number(d.page_num));
        }
      }
    }
    return normalizePageNums(pages);
  }
  // While streaming before finalization, count ONLY explicit fallback_raster pages —
  // never intentional fixed_layout_raster cover/artwork pages.
  const livePages = [];
  for (const [pageNum, p] of state.pages.entries()) {
    if (p?.verifyState === "fallback_raster") {
      livePages.push(Number(pageNum));
    }
  }
  return normalizePageNums(livePages);
}

function getIntentionalRasterPages(snap, report) {
  if (Array.isArray(report?.intentional_raster_pages)) {
    return normalizePageNums(report.intentional_raster_pages);
  }
  if (Array.isArray(snap?.intentional_raster_pages)) {
    return normalizePageNums(snap.intentional_raster_pages);
  }
  return [];
}

function getBlankSkippedPages(snap, report) {
  if (Array.isArray(report?.blank_skipped_pages)) {
    return normalizePageNums(report.blank_skipped_pages);
  }
  if (Array.isArray(snap?.blank_skipped_pages)) {
    return normalizePageNums(snap.blank_skipped_pages);
  }
  return [];
}

function getTextLayerFallbackPages(snap, report) {
  if (Array.isArray(report?.text_layer_fallback_pages)) {
    return normalizePageNums(report.text_layer_fallback_pages);
  }
  if (Array.isArray(snap?.text_layer_fallback_pages)) {
    return normalizePageNums(snap.text_layer_fallback_pages);
  }
  if (Array.isArray(report?.degraded_pages)) {
    const pages = [];
    for (const d of report.degraded_pages) {
      if (
        d?.page_num != null &&
        String(d.detail || "").includes("NativeFastPath") &&
        ["budget_cap_fallback", "provider_unavailable", "vlm_length_exhausted"].includes(d.reason)
      ) {
        pages.push(Number(d.page_num));
      }
    }
    return normalizePageNums(pages);
  }
  return [];
}

// --- Topbar Job Controls, Filmstrip & Telemetry ---
function updateJobControls() {
  if (state.activeView !== "studio") return;
  const snap = state.jobs.get(state.activeJobId);
  const ctrlGroup = $("jobControlGroup");
  const topReviewPill = $("topReviewPillBtn");
  const verifiedPill = $("verifiedPillBtn");
  const progressTrack = $("topProgressTrack");
  const progressBar = $("topProgressBar");
  const pauseBtn = $("jobPauseBtn");

  if (pauseBtn) pauseBtn.hidden = isPublicMode();

  if (!snap) {
    ctrlGroup.hidden = true;
    topReviewPill.hidden = true;
    verifiedPill.hidden = true;
    verifiedPill.classList.remove("is-warning");
    $("verifiedPillText").textContent = t("verifiedBadge");
    progressTrack.hidden = true;
    return;
  }

  const pendingRev = Math.max(state.reviews.length, snap.pending_reviews || 0);
  const isWaitingReview = snap.status === "waiting_review" || (pendingRev > 0 && snap.completed_pages >= snap.total_pages && snap.total_pages > 0 && snap.status !== "completed");
  const isWorking = !isWaitingReview && (snap.status === "running" || snap.status === "queued" || snap.status === "paused");
  const isCompleted = snap.status === "completed" && snap.epub_ready;
  const hasOptionalReviewLater = isCompleted && pendingRev > 0;
  const rasterPages = getDegradedRasterPages(snap, state.latestReport);
  const textFallbackPages = getTextLayerFallbackPages(snap, state.latestReport);

  ctrlGroup.hidden = !isWorking;
  topReviewPill.hidden = !((isWaitingReview || hasOptionalReviewLater) && pendingRev > 0);
  verifiedPill.hidden = !isCompleted;

  if (isCompleted && (rasterPages.length > 0 || textFallbackPages.length > 0)) {
    verifiedPill.classList.add("is-warning");
    if (rasterPages.length > 0 && textFallbackPages.length > 0) {
      $("verifiedPillText").textContent = t("mixedFallbackNotice")(rasterPages.length, textFallbackPages.length);
    } else if (rasterPages.length > 0) {
      $("verifiedPillText").textContent = t("rasterFallbackNotice")(rasterPages.length);
    } else {
      $("verifiedPillText").textContent = t("textLayerFallbackNotice")(textFallbackPages.length);
    }
  } else {
    verifiedPill.classList.remove("is-warning");
    $("verifiedPillText").textContent = t("verifiedBadge");
  }

  if (isWorking) {
    const isPaused = snap.status === "paused";
    $("liveStatusPill").classList.toggle("is-paused", isPaused);
    $("liveStatusText").textContent = isPaused
      ? t("pausedStatus")
      : t("analyzingPages")(snap.completed_pages || 0, snap.total_pages || 0);
    $("jobPauseLabel").textContent = isPaused ? t("resumeJob") : t("pauseJob");
  }

  if (hasOptionalReviewLater) {
    $("topReviewPillText").textContent = t("reviewLaterPill")(pendingRev);
  } else if (isWaitingReview && pendingRev > 0) {
    $("topReviewPillText").textContent = t("reviewWaitingPill")(pendingRev);
  }

  const pct = snap.total_pages > 0
    ? Math.min(100, Math.round(((snap.completed_pages || 0) / snap.total_pages) * 100))
    : (isWorking ? 8 : 0);
  progressTrack.hidden = !isWorking && !isCompleted;
  progressBar.style.width = `${isCompleted ? 100 : Math.max(6, pct)}%`;
  progressBar.classList.toggle("is-done", isCompleted);
}

function renderFilmstrip() {
  const strip = $("filmstrip");
  const snap = state.jobs.get(state.activeJobId);
  const total = Math.max(snap?.total_pages || 0, state.pages.size);
  const compact = total > 45;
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
    btn.title = `${i} / ${total}`;
    btn.textContent = compact ? "" : String(i);
    btn.addEventListener("click", () => {
      state.followLive = false;
      $("followLiveCheckbox").checked = false;
      spotlightPage(i, false);
    });
    strip.appendChild(btn);
  }
  $("prevPageBtn").disabled = state.spotlightPage <= 1;
  $("nextPageBtn").disabled = total === 0 || state.spotlightPage >= total;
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
  const status = page?.charCheckStatus;
  if (status && /review|mismatch/i.test(status)) {
    checkBadge.textContent = state.lang === "ko" ? "문자 확인 필요" : "Check text";
    checkBadge.className = "badge badge-warn";
    checkBadge.hidden = false;
  } else {
    checkBadge.hidden = true;
  }

  $("pageProgressVal").textContent = `${snap?.completed_pages || 0}/${snap?.total_pages || 0}`;
  const cost = Number(snap?.cost_usd || 0);
  $("costVal").textContent = cost === 0 ? (state.lang === "ko" ? "$0 무료" : "$0 Free") : `$${cost.toFixed(4)}`;
}

function updateDownloadButton() {
  const snap = state.jobs.get(state.activeJobId);
  const ready = !!snap?.epub_ready;
  $("downloadEpubBtn").disabled = !ready;
  renderQueue();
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
  b.innerHTML = `<span>${escapeHtml(msg)}</span><button class="btn btn-ghost btn-xs" type="button" aria-label="Dismiss">✕</button>`;
  b.querySelector("button").addEventListener("click", () => { b.hidden = true; });
  b.hidden = false;
}

function showCompletionSeal(report) {
  const seal = $("completionSeal");
  const snap = state.jobs.get(state.activeJobId);
  const rasterPages = getDegradedRasterPages(snap, report);
  const textFallbackPages = getTextLayerFallbackPages(snap, report);
  const blankPages = getBlankSkippedPages(snap, report);
  const intentionalRasterPages = getIntentionalRasterPages(snap, report);
  const parts = [];
  if (rasterPages.length > 0 && textFallbackPages.length > 0) {
    seal.classList.add("is-warning");
    $("sealTitle").textContent = t("mixedFallbackNotice")(rasterPages.length, textFallbackPages.length);
    parts.push(`img p.${rasterPages.join(", ")}`, `txt p.${textFallbackPages.join(", ")}`);
  } else if (rasterPages.length > 0) {
    seal.classList.add("is-warning");
    $("sealTitle").textContent = t("rasterFallbackNotice")(rasterPages.length);
    parts.push(`p.${rasterPages.join(", ")}`);
  } else if (textFallbackPages.length > 0) {
    seal.classList.add("is-warning");
    $("sealTitle").textContent = t("textLayerFallbackNotice")(textFallbackPages.length);
    parts.push(`p.${textFallbackPages.join(", ")}`);
  } else {
    seal.classList.remove("is-warning");
    $("sealTitle").textContent = t("bookReady");
  }
  const infoBadge = $("sealInfoBadge");
  if (infoBadge) {
    if (blankPages.length > 0) {
      infoBadge.textContent = t("blankSkippedNote")(blankPages.length);
      infoBadge.title = `p.${blankPages.join(", ")}`;
      infoBadge.hidden = false;
    } else {
      infoBadge.hidden = true;
    }
  }
  if (intentionalRasterPages.length > 0) {
    parts.push(t("intentionalRasterNote")(intentionalRasterPages.length));
  }
  if (report?.structure_proxy_score != null) {
    parts.push(`${t("qualityLabel")} ${formatProxyScore(report.structure_proxy_score)}`);
  }
  if (report?.pages_total) {
    parts.push(state.lang === "ko" ? `${report.pages_total}쪽` : `${report.pages_total} pp`);
  }
  const cost = report?.cost_by_tier_usd?.total_usd;
  if (cost != null) {
    parts.push(cost === 0 ? (state.lang === "ko" ? "$0 무료" : "$0") : `$${cost.toFixed(4)}`);
  }
  $("sealMeta").textContent = parts.join(" · ");
  seal.hidden = false;
}

// --- HITL Review Modal ---
function openReviewModal(index = 0) {
  if (state.reviews.length === 0) return;
  const toastRoot = $("toastRoot");
  if (toastRoot) toastRoot.innerHTML = "";
  state.reviewIndex = Math.max(0, Math.min(state.reviews.length - 1, index));
  state.modalEditMode = null;
  renderReviewModal();
  $("reviewBackdrop").hidden = false;
}

function closeReviewModal() {
  state.modalEditMode = null;
  $("reviewBackdrop").hidden = true;
}

function currentReview() {
  return state.reviews[state.reviewIndex] || null;
}

function buildReviewGuide(rev) {
  const ko = state.lang === "ko";
  const isCrop = rev.kind === "figure_crop" || rev.kind === "table_crop" || !!rev.bbox;
  const chips = [];

  // Parse missing/extra tokens from technical tier0 reason_short into friendly chips!
  const missingMatch = String(rev.reason_short || "").match(/missing=\[([^\]]+)\]/);
  if (missingMatch) {
    const toks = missingMatch[1]
      .split(",")
      .map((s) => s.trim().replace(/^"|"$/g, ""))
      .filter(Boolean)
      .slice(0, 6);
    if (toks.length) {
      chips.push({
        cls: "badge-warn",
        text: ko ? `빠졌을 수 있는 항목: ${toks.join(", ")}` : `Possibly missing: ${toks.join(", ")}`,
      });
    }
  }
  const extraMatch = String(rev.reason_short || "").match(/extra=\[([^\]]+)\]/);
  if (extraMatch) {
    const toks = extraMatch[1]
      .split(",")
      .map((s) => s.trim().replace(/^"|"$/g, ""))
      .filter(Boolean)
      .slice(0, 4);
    if (toks.length) {
      chips.push({
        cls: "badge-neutral",
        text: ko ? `추가된 항목: ${toks.join(", ")}` : `Added: ${toks.join(", ")}`,
      });
    }
  }

  switch (rev.kind) {
    case "reading_order":
      return {
        isCrop: false,
        question: ko
          ? "원본 PDF와 변환된 글의 읽는 순서가 자연스러운가요?"
          : "Does the converted text follow the natural reading order of the page?",
        hint: ko
          ? "문단이나 단(컬럼) 순서가 자연스럽게 읽히면 그대로 승인하세요. 순서가 섞였다면 직접 고치거나 이미지 그대로 넣을 수 있어요."
          : "Compare original and converted text. If the flow reads naturally, approve it — otherwise edit the text or keep the original page as an image.",
        approveLabel: ko ? "순서 괜찮아요 (승인)" : "Order looks good",
        chips,
      };
    case "figure_crop":
    case "table_crop":
      return {
        isCrop: true,
        question: ko
          ? "빨간 선 안쪽의 그림·표가 잘리지 않고 깔끔하게 잡혔나요?"
          : "Is the figure or table inside the red border cleanly framed?",
        hint: ko
          ? "빨간 선 안쪽 영역이 EPUB에 이미지로 들어갑니다. 테두리가 잘렸다면 '자르는 범위 조정'을 눌러 위·아래·좌·우를 조절하세요."
          : "Everything inside the red frame is inserted into the EPUB. Click 'Adjust crop' if any edge is clipped.",
        approveLabel: ko ? "잘 잘렸어요 (승인)" : "Crop looks good",
        chips,
      };
    case "tier0_mismatch":
      return {
        isCrop: false,
        question: ko
          ? "원본의 숫자나 글자가 빠지지 않고 잘 변환되었나요?"
          : "Are all numbers and text from the original page preserved?",
        hint: ko
          ? "원본 PDF와 변환된 EPUB 결과를 훑어보고, 이상이 없으면 승인하세요. (차트·이미지 안의 숫자는 그림으로 보존되므로 문제없습니다.)"
          : "Glance at the original vs converted text. Numbers inside charts/images are preserved as figures — approve if nothing is missing.",
        approveLabel: ko ? "문제없어요 (승인)" : "Looks accurate",
        chips,
      };
    case "length_exhausted":
      return {
        isCrop: false,
        question: ko
          ? "이 페이지 내용이 끝까지 빠짐없이 변환되었나요?"
          : "Did this dense page finish converting without getting cut off?",
        hint: ko
          ? "내용이 매우 많은 페이지입니다. 뒷부분이 잘렸다면 '원본 이미지로 넣기'를 선택하면 원본 그대로 깔끔하게 보존됩니다."
          : "This page is very dense. If the ending is missing, choose 'Keep as image' to preserve the exact page.",
        approveLabel: ko ? "다 들어있어요 (승인)" : "Complete, approve",
        chips,
      };
    default:
      return {
        isCrop,
        question: ko
          ? "원본 PDF와 변환된 EPUB 결과가 자연스럽게 맞는지 확인해 주세요."
          : "Please check that the converted output matches the original page.",
        hint: ko
          ? "이상이 없으면 바로 승인하시면 EPUB에 반영됩니다."
          : "Approve if it looks good, or choose an edit option below.",
        approveLabel: ko ? "괜찮아요 (승인)" : "Looks good",
        chips,
      };
  }
}

function sanitizePreviewFragment(html) {
  // Safe static HTML preview for our own rendered EPUB fragment (strips any script/event handlers defensively).
  const tpl = document.createElement("template");
  tpl.innerHTML = html || "";
  tpl.content.querySelectorAll("script, iframe, object, embed, link, style").forEach((el) => el.remove());
  tpl.content.querySelectorAll("*").forEach((el) => {
    for (const attr of Array.from(el.attributes)) {
      if (attr.name.toLowerCase().startsWith("on") || attr.name === "srcdoc") {
        el.removeAttribute(attr.name);
      }
    }
  });
  return tpl.innerHTML;
}

function renderReviewModal() {
  const rev = currentReview();
  if (!rev) {
    closeReviewModal();
    return;
  }

  const ko = state.lang === "ko";
  const kindMap = t("reviewKinds") || {};
  const sevMap = t("sevLabels") || {};
  const guide = buildReviewGuide(rev);
  const kindLabel = kindMap[rev.kind] || rev.kind.replaceAll("_", " ");

  $("reviewTitle").textContent = ko
    ? `${rev.page_num}쪽 · ${kindLabel}`
    : `Page ${rev.page_num} · ${kindLabel}`;
  $("reviewCounter").textContent = `${state.reviewIndex + 1} / ${state.reviews.length}`;

  const sev = $("reviewSeverityBadge");
  sev.textContent = sevMap[rev.severity] || rev.severity.toUpperCase();
  sev.className = `badge ${rev.severity === "critical" ? "badge-danger" : rev.severity === "warn" ? "badge-warn" : "badge-accent"}`;

  // Plain-language question & hint
  $("reviewQuestion").textContent = guide.question;
  $("reviewHint").textContent = guide.hint;
  const chipsRoot = $("reviewDetailChips");
  chipsRoot.innerHTML = "";
  for (const ch of guide.chips) {
    const sp = document.createElement("span");
    sp.className = `badge ${ch.cls}`;
    sp.textContent = ch.text;
    chipsRoot.appendChild(sp);
  }
  chipsRoot.hidden = guide.chips.length === 0;

  // Left side: full page for page-level reviews, zoomed halo crop ONLY when bbox exists!
  const hasRealCrop = guide.isCrop && !!rev.bbox;
  $("reviewModal").classList.toggle("is-crop-review", hasRealCrop);
  $("reviewLeftLabel").textContent = hasRealCrop
    ? (ko ? "원본 PDF (빨간 선 안쪽이 잘림)" : "Original PDF (red border = crop)")
    : (ko ? `원본 PDF (${rev.page_num}쪽 전체)` : `Original PDF (Full page ${rev.page_num})`);
  $("haloToggleLabel").hidden = !hasRealCrop;

  const b = rev.bbox || { top: 0.05, bottom: 0.95, left: 0.05, right: 0.95 };
  $("cropTop").value = b.top;
  $("cropBottom").value = b.bottom;
  $("cropLeft").value = b.left;
  $("cropRight").value = b.right;
  updateCropSliderLabels();
  refreshReviewCropImage(rev, hasRealCrop);

  // Right side: rich rendered EPUB page preview (for page reviews) OR clear crop preview note
  const inCrop = state.modalEditMode === "crop";
  const inEdit = state.modalEditMode === "edit";
  const inChapter = state.modalEditMode === "chapter";
  const inSubMode = inCrop || inEdit || inChapter;

  $("cropSliders").hidden = !inCrop;
  const pageData = state.pages.get(rev.page_num);
  const plainText = rev.proposed_text || rev.diff_after || "";
  const proposedEl = $("reviewProposedView");

  if (hasRealCrop) {
    $("reviewRightLabel").textContent = ko ? "EPUB 반영 안내" : "How it appears in EPUB";
    proposedEl.innerHTML = `
      <div class="proposed-view-note">
        <strong>${ko ? "그림·표 이미지로 삽입됩니다" : "Inserted as an image"}</strong>
        <span>${ko
          ? "승인하면 왼쪽 빨간 선 안쪽 영역이 고해상도 이미지로 EPUB에 깔끔하게 들어갑니다. 테두리가 잘렸다면 아래 '자르는 범위 조정'을 눌러 주세요."
          : "Approving inserts the area inside the red border as a crisp image. Use 'Adjust crop' if any edge looks clipped."
        }</span>
      </div>
    `;
  } else {
    $("reviewRightLabel").textContent = ko ? "변환된 EPUB 내용" : "Converted EPUB Content";
    if (pageData?.htmlFragment) {
      proposedEl.innerHTML = sanitizePreviewFragment(pageData.htmlFragment);
    } else if (plainText) {
      proposedEl.textContent = plainText;
    } else {
      proposedEl.innerHTML = `<div class="proposed-view-note"><span>${escapeHtml(ko ? "변환된 텍스트가 없습니다. '원본 이미지로 넣기'를 선택할 수 있습니다." : "No extracted text on this page. You can keep it as an image.")}</span></div>`;
    }
  }

  // Extract clean plain text for the inline textarea editor
  const editSeed = plainText || (proposedEl.innerText || "").trim();
  $("reviewEditArea").value = editSeed;
  proposedEl.hidden = inEdit;
  $("reviewEditArea").hidden = !inEdit;
  $("chapterStartFields").hidden = !inChapter;
  $("chapterTitleInput").value = editSeed.split("\n")[0].slice(0, 60);

  // Context-aware simple action buttons (max 3 main buttons!)
  $("actApproveLabel").textContent = guide.approveLabel;
  $("actEditLabel").textContent = ko ? "텍스트 직접 고치기" : "Edit text";
  $("actCropLabel").textContent = ko ? "자르는 범위 조정" : "Adjust crop";
  $("actKeepImageLabel").textContent = ko ? "원본 이미지로 넣기" : "Keep as image";
  $("actSkipLabel").textContent = ko ? "이 그림 빼기" : "Remove figure";

  $("actEditBtn").hidden = hasRealCrop;
  $("actKeepImageBtn").hidden = hasRealCrop;
  $("actCropBtn").hidden = !hasRealCrop;
  $("actSkipBtn").hidden = !hasRealCrop;
  $("actSkipMoreBtn").hidden = hasRealCrop;

  $("reviewDefaultActions").hidden = inSubMode;
  $("reviewConfirmActions").hidden = !inSubMode;
  $("reviewMoreMenu").open = false;

  // Put technical evidence quietly inside "More ▾" so normal users aren't confused
  const techParts = [];
  if (rev.confidence != null) techParts.push(`${t("confLabel")(Math.round(rev.confidence * 100))}`);
  for (const ck of rev.tier_evidence || []) {
    techParts.push(`T${ck.tier} ${ck.name}${ck.score != null ? ` ${ck.score.toFixed(2)}` : ""}`);
  }
  $("reviewTechMeta").textContent = techParts.join(" · ");

  const isCritical = rev.severity === "critical";
  $("actAutoRestBtn").disabled = isCritical;
  $("actAutoRestBtn").hidden = isCritical;
  $("criticalWarnText").hidden = !isCritical;
  $("reviewPrevBtn").disabled = state.reviewIndex <= 0;
  $("reviewNextBtn").disabled = state.reviewIndex >= state.reviews.length - 1;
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

function refreshReviewCropImage(rev, useCrop = true) {
  if (!rev) return;
  if (!useCrop && state.modalEditMode !== "crop") {
    const pageData = state.pages.get(rev.page_num);
    $("reviewCropImg").src =
      pageData?.previewUrl ||
      `/api/jobs/${encodeURIComponent(rev.job_id)}/pages/${rev.page_num}/image?variant=preview`;
    return;
  }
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
    try {
      const [freshReviews, freshJob] = await Promise.all([
        apiFetch(`/api/jobs/${encodeURIComponent(rev.job_id)}/reviews?status=pending`),
        apiFetch(`/api/jobs/${encodeURIComponent(rev.job_id)}`),
      ]);
      if (Array.isArray(freshReviews)) state.reviews = freshReviews;
      if (freshJob?.job_id) {
        state.jobs.set(freshJob.job_id, freshJob);
        renderQueue();
        updateJobControls();
        updateDownloadButton();
      }
    } catch { /* keep optimistic state */ }
    updateReviewTrayBadge();
    renderFilmstrip();
    toast(
      out.auto_resolved_ids?.length
        ? (state.lang === "ko" ? `검수 완료 (+${out.auto_resolved_ids.length}건 자동 승인)` : `Resolved (+${out.auto_resolved_ids.length} auto-approved)`)
        : (state.lang === "ko" ? "검수가 반영되었습니다" : "Review resolved"),
      "ok",
    );
    if (state.reviews.length === 0) closeReviewModal();
    else openReviewModal(Math.min(state.reviewIndex, state.reviews.length - 1));
  } catch (err) {
    toast(err.message, "error");
    if (err.status === 409) {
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
  $("reportBody").textContent = state.lang === "ko" ? "리포트를 불러오는 중…" : "Loading report…";
  try {
    const r = await loadReport(state.activeJobId);
    const snap = state.jobs.get(state.activeJobId);
    const ko = state.lang === "ko";
    const epubStatus = r.epubcheck_status?.status || "unknown";
    const degradedRaster = getDegradedRasterPages(snap, r);
    const textFallback = getTextLayerFallbackPages(snap, r);
    const intentionalRaster = getIntentionalRasterPages(snap, r);
    const blankSkipped = getBlankSkippedPages(snap, r);
    const disclosureRows = [];
    if (degradedRaster.length > 0) {
      disclosureRows.push(`<div class="report-kv"><span>${ko ? "원본 이미지 폴백 (텍스트 추출 불가)" : "Degraded raster fallback"}</span><span class="badge badge-warn mono">p.${escapeHtml(degradedRaster.join(", "))}</span></div>`);
    }
    if (textFallback.length > 0) {
      disclosureRows.push(`<div class="report-kv"><span>${ko ? "PDF 원문 텍스트 레이어 대체" : "PDF text-layer fallback"}</span><span class="badge badge-warn mono">p.${escapeHtml(textFallback.join(", "))}</span></div>`);
    }
    if (intentionalRaster.length > 0) {
      disclosureRows.push(`<div class="report-kv"><span>${ko ? "표지·그림 원판 유지" : "Intentional image pages"}</span><span class="badge badge-neutral mono">p.${escapeHtml(intentionalRaster.join(", "))}</span></div>`);
    }
    if (blankSkipped.length > 0) {
      disclosureRows.push(`<div class="report-kv"><span>${ko ? "빈 쪽 건너뜀" : "Blank pages skipped"}</span><span class="badge badge-neutral mono">p.${escapeHtml(blankSkipped.join(", "))}</span></div>`);
    }
    const degraded = (r.degraded_pages || [])
      .map((d) => `<div class="report-kv"><span>${ko ? `${d.page_num}쪽` : `p.${d.page_num}`} (${escapeHtml(d.reason)})</span><span>${escapeHtml(d.detail)}</span></div>`)
      .join("");
    const caveats = (r.caveats || []).map((c) => `<li>${escapeHtml(c)}</li>`).join("");

    $("reportBody").innerHTML = `
      <div class="report-card">
        <h3>${ko ? "구조 품질 점수" : "Structure Quality Score"}</h3>
        <strong style="font-size:30px;letter-spacing:-0.03em" class="mono">${formatProxyScore(r.structure_proxy_score)}</strong>
        <div class="muted-text">${ko ? "검증 기준" : "Basis"}: ${escapeHtml(r.ground_truth_basis || "—")}</div>
      </div>
      <div class="report-card">
        <h3>${ko ? "EPUB 3.3 구조 검증" : "EPUB 3.3 Structural Checks"}</h3>
        <div class="report-kv"><span>${ko ? "슬롯 정합성" : "Slot ledger"}</span><strong class="${r.slot_ledger_ok ? "badge badge-emerald" : "badge badge-warn"}">${r.slot_ledger_ok ? (ko ? "정상" : "OK") : (ko ? "확인 필요" : "Check")}</strong></div>
        <div class="report-kv"><span>${ko ? "누락 자리표시자" : "Orphan placeholders"}</span><span class="mono">${r.orphan_placeholders}</span></div>
        <div class="report-kv"><span>${ko ? "미사용 에셋" : "Orphan assets"}</span><span class="mono">${r.orphan_assets}</span></div>
        <div class="report-kv"><span>${ko ? "내장 Tier-A 검증" : "Tier-A validator"}</span><strong>${r.epub_tier_a_passed ? (ko ? "통과" : "Passed") : (ko ? "실패" : "Failed")}</strong></div>
        <div class="report-kv"><span>W3C EPUBCheck</span><span class="mono">${escapeHtml(epubStatus)}</span></div>
      </div>
      ${disclosureRows.length ? `<div class="report-card"><h3>${ko ? "페이지 처리 내역" : "Page Handling Summary"}</h3>${disclosureRows.join("")}</div>` : ""}
      <div class="report-card">
        <h3>${ko ? "비용 내역 (USD)" : "Cost Breakdown (USD)"}</h3>
        <div class="report-kv"><span>${ko ? "레이아웃 분석" : "Planning"}</span><span class="mono">$${(r.cost_by_tier_usd?.planning_usd || 0).toFixed(4)}</span></div>
        <div class="report-kv"><span>${ko ? "본문·표 추출" : "Transcription"}</span><span class="mono">$${(r.cost_by_tier_usd?.transcription_usd || 0).toFixed(4)}</span></div>
        <div class="report-kv"><span>${ko ? "품질 검증" : "Verification"}</span><span class="mono">$${(r.cost_by_tier_usd?.verification_usd || 0).toFixed(4)}</span></div>
        <div class="report-kv"><span>${ko ? "추가 보정" : "Escalation"}</span><span class="mono">$${(r.cost_by_tier_usd?.escalation_usd || 0).toFixed(4)}</span></div>
        <div class="report-kv"><strong>${ko ? "합계" : "Total"}</strong><strong class="mono">$${(r.cost_by_tier_usd?.total_usd || 0).toFixed(4)}</strong></div>
      </div>
      ${degraded ? `<div class="report-card"><h3>${ko ? "열화·폴백 페이지" : "Degraded Pages"}</h3>${degraded}</div>` : ""}
      ${caveats ? `<div class="report-card"><h3>${ko ? "참고 사항" : "Notes"}</h3><ul style="margin:0;padding-left:18px;font-size:12px;line-height:1.6">${caveats}</ul></div>` : ""}
    `;
  } catch (err) {
    $("reportBody").textContent = state.lang === "ko"
      ? `리포트를 아직 사용할 수 없습니다: ${err.message}`
      : `Report unavailable: ${err.message}`;
  }
}

// --- Draggable Split Gutter ---
function wireSplitGutter() {
  const gutter = $("splitGutter");
  const stage = $("splitStage");
  if (!gutter || !stage) return;

  let dragging = false;
  const onMove = (e) => {
    if (!dragging) return;
    const rect = stage.getBoundingClientRect();
    const pct = Math.max(32, Math.min(68, ((e.clientX - rect.left) / rect.width) * 100));
    stage.style.setProperty("--split-left", `${pct.toFixed(1)}%`);
  };
  const onUp = () => {
    if (!dragging) return;
    dragging = false;
    gutter.classList.remove("is-dragging");
    document.body.style.cursor = "";
    $("readerIframe").style.pointerEvents = "";
  };

  gutter.addEventListener("pointerdown", (e) => {
    dragging = true;
    gutter.classList.add("is-dragging");
    document.body.style.cursor = "col-resize";
    $("readerIframe").style.pointerEvents = "none";
    e.preventDefault();
  });
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
  gutter.addEventListener("dblclick", () => {
    stage.style.setProperty("--split-left", "50%");
  });
}

// --- Event Wiring ---
function wireEvents() {
  $("brandBtn").addEventListener("click", () => switchView("hero"));
  $("openStudioBtn").addEventListener("click", () => switchView("studio"));
  $("addMoreBtn").addEventListener("click", () => $("fileInput").click());
  $("dropzone").addEventListener("click", () => $("fileInput").click());
  $("dropzone").addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      $("fileInput").click();
    }
  });
  $("fileInput").addEventListener("change", (e) => uploadFiles(e.target.files));

  // Mode segmented toggle (Convert vs Estimate only)
  document.querySelectorAll("[data-run-mode]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const preflight = btn.dataset.runMode === "preflight";
      $("dryRunCheckbox").checked = preflight;
      document.querySelectorAll("[data-run-mode]").forEach((b) => {
        const active = b === btn;
        b.classList.toggle("is-active", active);
        b.setAttribute("aria-pressed", String(active));
      });
    });
  });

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

  // Job Pause / Resume & Cancel
  $("jobPauseBtn").addEventListener("click", async () => {
    if (!state.activeJobId || isPublicMode()) return;
    const snap = state.jobs.get(state.activeJobId);
    const act = snap?.status === "paused" ? "resume" : "pause";
    try {
      const updated = await apiFetch(`/api/jobs/${encodeURIComponent(state.activeJobId)}/${act}`, { method: "POST" });
      state.jobs.set(updated.job_id, updated);
      updateJobControls();
      renderQueue();
      toast(
        updated.status === "paused"
          ? (state.lang === "ko" ? "변환을 일시정지했습니다" : "Conversion paused")
          : (state.lang === "ko" ? "변환을 재개했습니다" : "Conversion resumed"),
      );
    } catch (err) {
      toast(err.message, "error");
    }
  });

  $("jobCancelBtn").addEventListener("click", async () => {
    if (!state.activeJobId) return;
    try {
      const updated = await apiFetch(`/api/jobs/${encodeURIComponent(state.activeJobId)}/cancel`, { method: "POST" });
      state.jobs.set(updated.job_id, updated);
      updateJobControls();
      renderQueue();
      showBanner(t("cancelledStatus"), "is-warn");
      toast(t("cancelledStatus"));
    } catch (err) {
      toast(err.message, "error");
    }
  });

  // Bottom Page Nav & Follow
  $("prevPageBtn").addEventListener("click", () => {
    if (state.spotlightPage > 1) {
      state.followLive = false;
      $("followLiveCheckbox").checked = false;
      spotlightPage(state.spotlightPage - 1, false);
    }
  });
  $("nextPageBtn").addEventListener("click", () => {
    const snap = state.jobs.get(state.activeJobId);
    const total = Math.max(snap?.total_pages || 0, state.pages.size);
    if (state.spotlightPage < total) {
      state.followLive = false;
      $("followLiveCheckbox").checked = false;
      spotlightPage(state.spotlightPage + 1, false);
    }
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
      document.querySelectorAll(".mobile-tab").forEach((tEl) => tEl.classList.toggle("is-active", tEl === tab));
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
  $("verifiedPillBtn").addEventListener("click", openReportDrawer);
  $("reportCloseBtn").addEventListener("click", () => { $("reportBackdrop").hidden = true; });
  $("reportBackdrop").addEventListener("click", (e) => {
    if (e.target === $("reportBackdrop")) $("reportBackdrop").hidden = true;
  });

  // Review Tray & Modal
  $("reviewTrayBtn").addEventListener("click", () => openReviewModal(0));
  $("topReviewPillBtn").addEventListener("click", () => openReviewModal(0));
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
      state.cropTimer = setTimeout(() => refreshReviewCropImage(currentReview(), true), 120);
    });
  }
  $("haloToggle").addEventListener("change", () => refreshReviewCropImage(currentReview(), true));

  $("actApproveBtn").addEventListener("click", () => submitReviewAction({ action: "approve" }));
  $("actKeepImageBtn").addEventListener("click", () => {
    const rev = currentReview();
    const bbox = rev?.bbox ? readCropSliders() : null;
    submitReviewAction({ action: "keep_as_image", bbox, caption_text: null, alt_text: null });
  });
  $("actCropBtn").addEventListener("click", () => {
    state.modalEditMode = "crop";
    renderReviewModal();
  });
  $("actEditBtn").addEventListener("click", () => {
    state.modalEditMode = "edit";
    renderReviewModal();
    $("reviewEditArea").focus();
  });
  $("actChapterBtn").addEventListener("click", () => {
    state.modalEditMode = "chapter";
    renderReviewModal();
    $("chapterTitleInput").focus();
  });
  $("actConfirmSubBtn").addEventListener("click", () => {
    if (state.modalEditMode === "crop") {
      submitReviewAction({ action: "crop_override", bbox: readCropSliders(), pad_px: 0 });
    } else if (state.modalEditMode === "edit") {
      submitReviewAction({ action: "edit_text", content: $("reviewEditArea").value, re_verify_tier0: true });
    } else if (state.modalEditMode === "chapter") {
      submitReviewAction({
        action: "mark_chapter_start",
        title: $("chapterTitleInput").value.trim() || "New Chapter",
        level: Number($("chapterLevelSelect").value) || 1,
      });
    }
  });
  $("actCancelSubBtn").addEventListener("click", () => {
    state.modalEditMode = null;
    renderReviewModal();
  });
  $("actSkipBtn").addEventListener("click", () =>
    submitReviewAction({ action: "skip_region", reason: "user_skipped" }),
  );
  $("actSkipMoreBtn").addEventListener("click", () =>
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

  // Keyboard shortcuts (Modal + Studio Page Nav + Escape drawers)
  window.addEventListener("keydown", (e) => {
    const tag = document.activeElement?.tagName;
    if (e.key === "Escape") {
      if (!$("reviewBackdrop").hidden) {
        if (state.modalEditMode) { state.modalEditMode = null; renderReviewModal(); }
        else closeReviewModal();
        return;
      }
      if (!$("settingsBackdrop").hidden) { $("settingsBackdrop").hidden = true; return; }
      if (!$("reportBackdrop").hidden) { $("reportBackdrop").hidden = true; return; }
      return;
    }

    if (!$("reviewBackdrop").hidden) {
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (state.modalEditMode) return;
      const k = e.key.toLowerCase();
      if (k === "a") $("actApproveBtn").click();
      else if (k === "i") $("actKeepImageBtn").click();
      else if (k === "c") $("actCropBtn").click();
      else if (k === "e") $("actEditBtn").click();
      else if (k === "m") $("actChapterBtn").click();
      else if (k === "s") $("actSkipBtn").click();
      else if (e.key === "ArrowLeft") openReviewModal(state.reviewIndex - 1);
      else if (e.key === "ArrowRight") openReviewModal(state.reviewIndex + 1);
      return;
    }

    if (state.activeView === "studio" && tag !== "INPUT" && tag !== "TEXTAREA" && tag !== "SELECT") {
      if (e.key === "ArrowLeft") $("prevPageBtn").click();
      else if (e.key === "ArrowRight") $("nextPageBtn").click();
    }
  });

  wireSplitGutter();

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
