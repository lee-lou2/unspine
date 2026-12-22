// unspine — Zero-build ES Module Optical Studio
// Cleanly aligned with Axum 0.8 REST/SSE routes & unspine-core JSON contracts.

const I18N = {
  en: {
    addPdf: "Add File",
    downloadAll: "All (.zip)",
    settings: "Settings",
    rulesNav: "Rules",
    rulesDrawerTitle: "Global Rules",
    rulesActiveHeading: "Saved Rules",
    rulesAddNew: "+ New Rule",
    ruleFieldTitle: "Title",
    ruleFieldCategory: "Category",
    ruleFieldInstruction: "Instruction",
    ruleAddSubmit: "Add rule",
    ruleEditBtn: "Edit",
    ruleDeleteBtn: "Delete",
    ruleSaveBtn: "Save",
    rulesPresetsHeading: "Starter presets",
    rulesPresetAdded: "Added",
    rulesEmpty: "No global rules yet. Add one below or pick a starter preset.",
    rulesStorageSession: "Saved to this browser session only (public demo)",
    rulesStorageServer: "Saved persistently on server",
    rulesAddedToast: "Added to global rules",
    rulesUpdatedToast: "Rule updated",
    rulesDeletedToast: "Rule deleted",
    rulesMaxReached: (n) => `Maximum of ${n} rules reached.`,
    settingsRulesLink: "Manage global conversion rules →",
    heroRulesPlaceholder: "Any rules for this document? e.g. keep tables as images, move footnotes to chapter end",
    heroRulesNone: "No global rules active",
    heroRulesActiveSummary: (n, first, more) =>
      more > 0 ? `${n} global rule(s) active · ${first} +${more}` : `${n} global rule(s) active · ${first}`,
    heroRulesViewAll: "View all",
    heroRulesBypass: "Skip once",
    chatToggle: "AI Edit",
    chatTitle: "AI Edit",
    chatPickLabel: "Pick",
    chatCopyBtn: "Copy",
    chatCopied: "Copied",
    chatUndoBtn: "Undo",
    chatRevertedBadge: "Reverted",
    chatDocLabel: "Entire document",
    chatCurPageLabel: "Current page",
    chatPageLabel: (p) => `Page ${p}`,
    chatScopeBlock: "Selection",
    chatMentionGroups: {
      scope: "Scope",
      pages: "Pages",
      blocks: (p) => (p > 0 ? `Elements on p.${p}` : "Current page elements"),
    },
    chatMentionEmpty: "No matching items",
    chatPickHint: "Click any element in the EPUB preview to add it as a tag.",
    chatPickMobileToast: "Tap an element in the EPUB preview to tag it",
    chatEmptyTitle: "Refine this document in plain language",
    chatEmptySub: "Type @ to mention a page or click an element in the preview",
    chatPlaceholder: "Type @ to mention a page, click an element, or describe an edit…",
    chatApplying: "Applying edit…",
    chatRevertedToast: "Reverted last edit.",
    chatEditModes: {
      showcase_ir: "Instant sample edit",
      ir: "Live EPUB edit",
      showcase_unsupported: "Read-only sample",
      pending: "Preparing editor",
    },
    chatUpdatedToast: "EPUB preview updated",
    chatNotEditable: "This document does not currently support AI chat edits.",
    chatPreparing: "AI Edit will be available once conversion finishes.",
    chatEditDoneBg: (name) => `Edit finished for ${name}`,
    chatEditErrBg: (name, msg) => `${name}: ${msg}`,
    chatUndoDoneBg: (name) => `Reverted last edit for ${name}`,
    chatUndoErrBg: (name, msg) => `${name}: ${msg}`,
    chatErrBusy: "Another edit is already in progress. Please wait a moment.",
    chatErrRate: "Too many requests. Please wait a moment and try again.",
    chatErrBudget: "Budget cap reached for chat edits.",
    errProviderUnavailable: "No AI API key is configured for free-form edits. Try a preset edit (e.g. tables as images, line height) or set a key in Settings.",
    errIpConcurrency: "Another conversion is already running from your connection. Please wait for it to finish.",
    errRateLimited: "Too many requests right now. Please wait a moment and try again.",
    errRateLimitedRetry: (sec) => `Too many requests right now. Please retry in ${sec}s.`,
    errBudgetCap: "Budget cap reached. Built-in showcases remain free to use.",
    errInvalidFile: "This file is not supported or could not be validated. Upload a valid PDF or image.",
    errStorageFull: "Server storage is temporarily full. Please try again shortly.",
    errMsgTooLong: "Messages are limited to 2,000 characters.",
    errRuleTooLong: "Rule title and instruction must be 300 characters or fewer.",
    errGeneric: "Something went wrong. Please try again.",
    promoteTitle: "Apply this rule to all future documents?",
    promoteDefaultRationale: "Saving this as a global rule applies it automatically to your future conversions.",
    promoteOnce: "This document only",
    promoteSave: "Add to global rules",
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
    preflightDoneSummary: (p, nf, vlm, cost) =>
      `Estimate complete · ${p} pp (${nf} fast text · ${vlm} AI vision) · Est. $${cost}`,
    preflightDoneFallback: "Estimate complete · No EPUB generated in estimate-only mode.",
    preflightStartConvert: "Start conversion",
    preflightNewUpload: "Convert a file",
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
      equation: "Math",
      list: "List",
      code: "Code",
      code_block: "Code",
      blockquote: "Quote",
      callout: "Callout",
      footnote_def: "Footnote",
      header: "Header",
      footer: "Footer",
      watermark: "Watermark",
      footnote: "Footnote",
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
    rulesNav: "규칙 설정",
    rulesDrawerTitle: "전역 규칙 설정",
    rulesActiveHeading: "저장된 규칙",
    rulesAddNew: "+ 새 규칙 추가",
    ruleFieldTitle: "규칙 이름",
    ruleFieldCategory: "분류",
    ruleFieldInstruction: "적용 지시사항",
    ruleAddSubmit: "추가",
    ruleEditBtn: "수정",
    ruleDeleteBtn: "삭제",
    ruleSaveBtn: "저장",
    rulesPresetsHeading: "기본 프리셋에서 빠르게 추가",
    rulesPresetAdded: "추가됨",
    rulesEmpty: "아직 저장된 전역 규칙이 없습니다. 아래에서 추가하거나 기본 프리셋을 선택하세요.",
    rulesStorageSession: "이 브라우저 세션에만 저장 (공개 데모)",
    rulesStorageServer: "서버에 영구 저장됨",
    rulesAddedToast: "전역 규칙에 추가되었습니다",
    rulesUpdatedToast: "규칙이 수정되었습니다",
    rulesDeletedToast: "규칙이 삭제되었습니다",
    rulesMaxReached: (n) => `최대 ${n}개까지 저장할 수 있습니다.`,
    settingsRulesLink: "전역 변환 규칙 관리 →",
    heroRulesPlaceholder: "이번 문서에 적용할 규칙이 있나요? 예: 표는 사진으로, 각주는 장 끝으로",
    heroRulesNone: "적용 중인 전역 규칙 없음",
    heroRulesActiveSummary: (n, first, more) =>
      more > 0 ? `전역 규칙 ${n}개 적용 중 · ${first} 외 ${more}건` : `전역 규칙 ${n}개 적용 중 · ${first}`,
    heroRulesViewAll: "전체 보기",
    heroRulesBypass: "이번만 끄기",
    chatToggle: "AI 편집",
    chatTitle: "AI 편집",
    chatPickLabel: "요소 선택",
    chatCopyBtn: "복사",
    chatCopied: "복사됨",
    chatUndoBtn: "되돌리기",
    chatRevertedBadge: "되돌림됨",
    chatDocLabel: "전체 문서",
    chatCurPageLabel: "현재 페이지",
    chatPageLabel: (p) => `페이지 ${p}`,
    chatScopeBlock: "선택 영역",
    chatMentionGroups: {
      scope: "문서 범위",
      pages: "페이지",
      blocks: (p) => (p > 0 ? `현재 페이지 요소 (p.${p})` : "현재 페이지 요소"),
    },
    chatMentionEmpty: "일치하는 항목이 없습니다",
    chatPickHint: "EPUB 미리보기에서 요소를 클릭하면 태그로 추가됩니다.",
    chatPickMobileToast: "미리보기에서 요소를 탭하면 태그로 추가됩니다",
    chatEmptyTitle: "문서를 자연어로 다듬어 보세요",
    chatEmptySub: "@로 페이지를 지정하거나 미리보기 요소를 클릭하세요",
    chatPlaceholder: "@로 페이지 지정, 요소 클릭 또는 수정 내용 입력…",
    chatApplying: "수정 적용 중…",
    chatRevertedToast: "마지막 수정을 되돌렸습니다.",
    chatEditModes: {
      showcase_ir: "샘플 즉시 편집",
      ir: "실시간 EPUB 편집",
      showcase_unsupported: "읽기 전용 샘플",
      pending: "편집 준비 중",
    },
    chatUpdatedToast: "EPUB 미리보기가 갱신되었습니다",
    chatNotEditable: "이 문서는 현재 채팅 수정을 지원하지 않습니다.",
    chatPreparing: "변환이 끝나면 AI 편집을 사용할 수 있습니다.",
    chatEditDoneBg: (name) => `${name} 수정이 완료되었습니다`,
    chatEditErrBg: (name, msg) => `${name}: ${msg}`,
    chatUndoDoneBg: (name) => `${name}의 마지막 수정을 되돌렸습니다`,
    chatUndoErrBg: (name, msg) => `${name}: ${msg}`,
    chatErrBusy: "이전 수정을 적용하는 중입니다. 잠시 후 다시 시도하세요.",
    chatErrRate: "요청이 너무 빠릅니다. 잠시 후 다시 시도해 주세요.",
    chatErrBudget: "채팅 수정 예산 한도에 도달했습니다.",
    errProviderUnavailable: "자유 형식 AI 편집을 위한 API 키가 설정되어 있지 않습니다. 표 이미지 변환·줄간격 조정 같은 즉시 편집을 쓰거나 설정에서 키를 등록해 주세요.",
    errIpConcurrency: "현재 진행 중인 변환 작업이 있습니다. 끝난 뒤 다시 시도해 주세요.",
    errRateLimited: "요청이 많습니다. 잠시 후 다시 시도해 주세요.",
    errRateLimitedRetry: (sec) => `요청이 많습니다. ${sec}초 후 다시 시도해 주세요.`,
    errBudgetCap: "예산 한도에 도달했습니다. 내장 샘플은 계속 무료로 체험할 수 있습니다.",
    errInvalidFile: "지원하지 않거나 손상된 파일입니다. 정상적인 PDF 또는 이미지를 올려 주세요.",
    errStorageFull: "서버 저장 공간이 부족합니다. 잠시 후 다시 시도해 주세요.",
    errMsgTooLong: "메시지는 최대 2,000자까지 입력할 수 있습니다.",
    errRuleTooLong: "규칙 제목과 지시문은 300자 이하로 입력해 주세요.",
    errGeneric: "요청을 처리하지 못했습니다. 잠시 후 다시 시도해 주세요.",
    promoteTitle: "이 규칙을 앞으로 모든 문서 분석에 적용할까요?",
    promoteDefaultRationale: "방금 요청하신 수정 기준을 전역 규칙으로 저장하면 다음 변환부터 자동 적용됩니다.",
    promoteOnce: "이번 문서만",
    promoteSave: "전역 규칙에 추가",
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
    preflightDoneSummary: (p, nf, vlm, cost) =>
      `사전 견적 완료 · ${p}쪽 (고속 텍스트 ${nf}쪽 · AI 비전 ${vlm}쪽) · 예상 비용 $${cost}`,
    preflightDoneFallback: "사전 견적이 완료되었습니다. 견적 모드에서는 EPUB 파일을 생성하지 않습니다.",
    preflightStartConvert: "바로 변환 시작",
    preflightNewUpload: "변환할 파일 선택",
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
      equation: "수식",
      list: "목록",
      code: "코드",
      code_block: "코드",
      blockquote: "인용",
      callout: "콜아웃",
      footnote_def: "각주",
      header: "머리말",
      footer: "꼬리말",
      watermark: "워터마크",
      footnote: "각주",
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
  light: { bg: "#FFFFFF", fg: "#09090B" },
  sepia: { bg: "#F5EFE1", fg: "#372D21" },
  dark: { bg: "#141416", fg: "#FAFAFA" },
};

const DEFAULT_SAMPLES = [
  { id: "ko-annual-report", title: "2026 지속가능경영 연차보고서", language: "ko", description: "KPI cards, bar chart figure extraction, and rowspan/colspan ESG table", pages: 2 },
  { id: "en-math-code", title: "Lecture 7: Variational Inference & Sparse Attention", language: "en", description: "Equations, dark code block, and spanned benchmark table", pages: 2 },
  { id: "ja-tategaki-ruby", title: "夕暮れの古書店で", language: "ja", description: "Japanese vertical-rl novel with furigana ruby annotations", pages: 2 },
  { id: "ko-aged-scan", title: "도서관과 기억의 기록", language: "ko", description: "Yellowed, skewed archival scan restored into 3 chapters, blockquote, and footnotes", pages: 3 },
  { id: "img-ko-novel-phone", title: "바닷마을의 편지 (사진 4장)", language: "ko", description: "4 smartphone photos with EXIF rotation restored into clean reflowable prose", pages: 4 },
  { id: "img-ko-blog-shots", title: "엔지니어링 노트 (스크린샷 2장)", language: "ko", description: "Light mobile article and dark desktop Rust code with callouts and nested TOC", pages: 2 },
];

const GLOBAL_RULES_STORAGE_KEY = "unspine.globalRules.v1";
const SAMPLE_JOBS_STORAGE_KEY = "unspine.sampleJobs.v1";

const RULE_CATEGORY_LABELS = {
  tables: { en: "Tables", ko: "표/그림" },
  math: { en: "Math", ko: "수식" },
  layout: { en: "Layout", ko: "레이아웃" },
  terms: { en: "Terms", ko: "문체/용어" },
  footnotes: { en: "Footnotes", ko: "각주" },
  style: { en: "Style", ko: "스타일" },
  custom: { en: "Custom", ko: "기타" },
};

const QUICK_RULE_CHIPS = [
  {
    id: "tables_as_images",
    actionType: "tables_as_images",
    category: "tables",
    en: { label: "Tables as images", title: "Keep tables as images", instruction: "Preserve tables as crisp cropped images instead of HTML tables." },
    ko: { label: "표는 이미지로", title: "표는 이미지로", instruction: "표는 HTML 표 대신 원본 이미지로 깔끔하게 유지하세요." },
  },
  {
    id: "math_as_images",
    actionType: "math_as_images",
    category: "math",
    en: { label: "Math as images", title: "Keep math as images", instruction: "Preserve equations and formulas as crisp images." },
    ko: { label: "수식은 이미지로", title: "수식은 이미지로", instruction: "수식과 공식은 깨지지 않도록 원본 이미지로 유지하세요." },
  },
  {
    id: "strip_headers_footers",
    actionType: "strip_headers_footers",
    category: "layout",
    en: { label: "Strip headers/footers", title: "Strip headers & footers", instruction: "Remove running headers, footers, and page numbers from reflowed text." },
    ko: { label: "머리글·바닥글 제거", title: "머리글·바닥글 제거", instruction: "반복되는 머리글, 바닥글, 쪽번호를 본문에서 제거하세요." },
  },
  {
    id: "preserve_original_terms",
    actionType: "preserve_original_terms",
    category: "terms",
    en: { label: "Preserve original terms", title: "Preserve original terms", instruction: "Keep English technical terms and proper nouns in their original form." },
    ko: { label: "영문 원어 유지", title: "영문 원어 유지", instruction: "전문 용어와 고유명사의 영문 원어를 원문 그대로 유지하세요." },
  },
];

const DEFAULT_RULE_PRESETS = [
  {
    id: "preset_tables_as_images",
    title: "표는 이미지로 유지",
    title_en: "Tables as images",
    instruction: "모든 표(table)의 원본 레이아웃을 보존하기 위해 표를 고해상도 이미지로 변환하고 접근성 대체 텍스트를 유지하세요.",
    instruction_en: "Keep every table rendered as a lossless high-res image while preserving accessible fallback text.",
    category: "tables",
    action: { type: "tables_as_images" },
    source: "preset",
  },
  {
    id: "preset_math_as_images",
    title: "수식은 이미지로 유지",
    title_en: "Math as images",
    instruction: "복잡한 디스플레이 수식(equation)은 렌더링 깨짐 방지를 위해 원본 이미지로 삽입하고 LaTeX 대체 텍스트를 보존하세요.",
    instruction_en: "Keep complex display equations rendered as lossless source images with LaTeX fallback text.",
    category: "math",
    action: { type: "math_as_images" },
    source: "preset",
  },
  {
    id: "preset_strip_hf",
    title: "머리말·꼬리말 제거",
    title_en: "Strip headers & footers",
    instruction: "페이지마다 반복되는 머리말, 꼬리말, 러닝 타이틀을 본문에서 더 적극적으로 제거하세요.",
    instruction_en: "Aggressively remove repeating running headers, footers, and margin titles across pages.",
    category: "layout",
    action: { type: "strip_headers_footers" },
    source: "preset",
  },
  {
    id: "preset_keep_terms",
    title: "원어·전문용어 보존",
    title_en: "Preserve original terms",
    instruction: "고유명사, 브랜드명, 기술 용어는 임의로 번역하거나 표기를 바꾸지 말고 원문 표기 그대로 유지하세요.",
    instruction_en: "Keep proper nouns, brand names, and technical terms verbatim without translating or altering them.",
    category: "terms",
    action: { type: "preserve_original_terms", terms: [] },
    source: "preset",
  },
  {
    id: "preset_footnotes_end",
    title: "각주 위치 일관화",
    title_en: "Footnotes at chapter end",
    instruction: "본문 흐름을 해치지 않도록 각주는 문단 끝에 번호 참조로 남기고 정의는 장 하단 각주 구역으로 깔끔하게 모으세요.",
    instruction_en: "Keep numbered inline footnote references and group footnote definitions cleanly at chapter end.",
    category: "layout",
    action: { type: "custom_prompt", prompt: "Keep numbered inline footnote references and group footnote definitions cleanly at chapter end." },
    source: "preset",
  },
  {
    id: "preset_relaxed_leading",
    title: "여유로운 줄간격",
    title_en: "Relaxed line spacing",
    instruction: "장시간 독서가 편하도록 줄간격과 문단 아래 간격을 넉넉하게 조정하세요.",
    instruction_en: "Use relaxed line height and comfortable paragraph spacing for long-form reading.",
    category: "style",
    action: { type: "style_override", overrides: { line_height: 1.8, paragraph_spacing_em: 1.0 } },
    source: "preset",
  },
];

const CHAT_QUICK_SUGGESTIONS = {
  ko: [
    "모든 표를 사진으로 바꿔줘",
    "오타·띄어쓰기 다듬기",
    "소제목 구조 정리",
    "본문 줄간격 1.9로 넉넉하게",
  ],
  en: [
    "Convert all tables to images",
    "Fix typos and spacing",
    "Organize subheading structure",
    "Set body line height to 1.9",
  ],
};

const state = {
  lang: (navigator.language || "en").toLowerCase().startsWith("ko") ? "ko" : "en",
  studioTheme: "light",
  readerTheme: "light",
  readerFontPx: 16,
  followLive: true,
  activeView: "hero",
  activeBatchId: null,
  activeJobId: null,
  selectJobGen: 0,
  jobs: new Map(), // jobId -> JobSnapshot
  dryRunJobs: new Set(),
  preflightByJob: new Map(), // jobId -> PreflightReady payload
  dryRunSourceFiles: new Map(), // jobId -> { files: File[], capturedRules: { docRules, bypassGlobalRules, globalRules } }
  sampleJobById: new Map(), // sampleId -> jobId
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
  globalRules: [],
  rulePresets: DEFAULT_RULE_PRESETS,
  rulesStorageMode: "server",
  maxRules: 50,
  editingRuleId: null,
  docRuleText: "",
  docQuickChips: new Set(),
  bypassGlobalRules: false,
  chatOpen: false,
  chatPickActive: false,
  mentionOpen: false,
  mentionItems: [],
  mentionIndex: 0,
  mentionRange: null, // { start, end, query }
  mentionBtnInsert: null, // { start, end, text }
  chatByJob: new Map(), // jobId -> session state
  pendingSuggestedRule: null,
  pendingSuggestedRuleJobId: null,
  pickModeOnMobile: false,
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
  renderRulesUi();
  refreshContextTagLabels();
  refreshLivePageDividers();
  renderChatPanel();
  if (state.activeJobId && isDryRunFinalized(state.activeJobId)) {
    renderDryRunBanner(state.activeJobId);
  }
  if (!$("promoteBackdrop").hidden && state.pendingSuggestedRule) {
    renderPromoteCategoryBadge(state.pendingSuggestedRule.category);
  }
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

function parseRetryAfterSecs(raw) {
  const s = String(raw || "");
  const m = s.match(/retry_after\s*=\s*(?:Some\()?(\d+)\)?s?/i);
  if (m) return Number(m[1]);
  return null;
}

function formatApiError(err) {
  const code = String(err?.code || "").toLowerCase();
  const raw = String(err?.rawMessage || err?.message || "");
  const lower = raw.toLowerCase();
  const status = Number(err?.status || 0);

  if (code === "chat_provider_unavailable" || lower.includes("chat_provider_unavailable")) {
    return t("errProviderUnavailable");
  }
  if (code === "ip_concurrency_limit" || lower.includes("ip_concurrency_limit")) {
    return t("errIpConcurrency");
  }
  if (code === "chat_busy" || lower.includes("chat_busy") || status === 409) {
    if (code === "chat_busy" || lower.includes("chat_busy")) return t("chatErrBusy");
  }
  if (
    code === "budget_cap_hit" ||
    lower.includes("budget_cap_hit") ||
    lower.includes("daily_budget_exceeded") ||
    status === 402
  ) {
    return t("errBudgetCap");
  }
  if (
    code === "rate_limited" ||
    code === "chat_rate_limited" ||
    lower.includes("rate_limited") ||
    lower.includes("rate limited") ||
    lower.includes("ip_free_daily_limit") ||
    lower.includes("ip_daily_limit") ||
    status === 429
  ) {
    const secs = parseRetryAfterSecs(raw);
    return secs && Number.isFinite(secs) && secs > 0
      ? t("errRateLimitedRetry")(secs)
      : t("errRateLimited");
  }
  if (code === "invalid_file" || code === "invalid_pdf" || lower.includes("invalid_file")) {
    return t("errInvalidFile");
  }
  if (code === "storage_full" || lower.includes("storage_full")) {
    return t("errStorageFull");
  }
  if (lower.includes("2000") && lower.includes("character")) {
    return t("errMsgTooLong");
  }
  if (
    (code === "invalid_rules" || lower.includes("invalid_rules")) &&
    (lower.includes("300") ||
      (lower.includes("character") && (lower.includes("<=") || lower.includes("exceeds"))))
  ) {
    return t("errRuleTooLong");
  }
  if (!raw) return t("errGeneric");
  // Strip raw Rust Debug wrappers or snake_case slug prefixes
  const cleaned = raw
    .replace(/,\s*retry_after\s*=\s*(?:Some\([^)]*\)|None)s?/gi, "")
    .replace(/^[a-z][a-z0-9_]{2,}:\s*/, "")
    .trim();
  return cleaned || t("errGeneric");
}

async function apiFetch(path, opts = {}) {
  const res = await fetch(path, opts);
  if (!res.ok) {
    let msg = `HTTP ${res.status}`;
    let code = "";
    try {
      const data = await res.json();
      if (data?.error?.code) code = String(data.error.code);
      if (data?.error?.message) msg = String(data.error.message);
    } catch {
      /* ignore non-json error */
    }
    const err = new Error(msg);
    err.status = res.status;
    err.code = code;
    err.rawMessage = msg;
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
    document.body.classList.remove("chat-pick-mode", "has-chat-fab", "has-chat-open");
    $("chatFab").hidden = true;
    syncIframePickState();
  } else {
    updateJobControls();
    updateChatTriggers();
    document.body.classList.toggle("chat-pick-mode", state.chatOpen || state.chatPickActive || state.pickModeOnMobile);
    syncIframePickState();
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
    updateChatTriggers();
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
    updateChatTriggers();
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
function resetHeroDocRules() {
  state.bypassGlobalRules = false;
  state.docRuleText = "";
  state.docQuickChips.clear();
  const docInput = $("docRuleInput");
  if (docInput) docInput.value = "";
  const bypassChk = $("bypassGlobalRulesChk");
  if (bypassChk) bypassChk.checked = false;
  renderHeroRulesBar();
}

function setRunMode(preflight) {
  const chk = $("dryRunCheckbox");
  if (chk) chk.checked = !!preflight;
  document.querySelectorAll("[data-run-mode]").forEach((b) => {
    const active = (b.dataset.runMode === "preflight") === !!preflight;
    b.classList.toggle("is-active", active);
    b.setAttribute("aria-pressed", String(active));
  });
}

function readSampleJobMap() {
  try {
    const raw = window.sessionStorage.getItem(SAMPLE_JOBS_STORAGE_KEY);
    if (!raw) return;
    const obj = JSON.parse(raw);
    if (obj && typeof obj === "object") {
      for (const [k, v] of Object.entries(obj)) {
        if (k && typeof v === "string") state.sampleJobById.set(k, v);
      }
    }
  } catch { /* ignore */ }
}

function persistSampleJobMap() {
  try {
    const obj = {};
    for (const [k, v] of state.sampleJobById.entries()) obj[k] = v;
    window.sessionStorage.setItem(SAMPLE_JOBS_STORAGE_KEY, JSON.stringify(obj));
  } catch { /* ignore */ }
}

async function uploadFiles(fileList, opts = {}) {
  const picked = Array.from(fileList || []).filter((f) => f && f.size > 0);
  if (picked.length === 0) return;

  const isDryRun = opts.forceConvert ? false : $("dryRunCheckbox").checked;
  const isImgFile = (f) =>
    (f.type && f.type.startsWith("image/")) ||
    /\.(png|jpe?g|webp|gif|bmp|tiff?)$/i.test(f.name || "");
  const imgCount = picked.filter(isImgFile).length;
  const pdfCount = picked.length - imgCount;

  const form = new FormData();
  for (const f of picked) form.append("files[]", f, f.name);
  const params = new URLSearchParams();
  if (isDryRun) params.set("dry_run", "true");
  if (state.localJobOpts) {
    if (state.localJobOpts.preset) params.set("preset", state.localJobOpts.preset);
    if (state.localJobOpts.hitl_mode) params.set("hitl_mode", state.localJobOpts.hitl_mode);
    if (state.localJobOpts.reader_profile) params.set("reader_profile", state.localJobOpts.reader_profile);
    if (state.localJobOpts.horizontalize_vertical !== undefined) {
      params.set("horizontalize_vertical", String(!!state.localJobOpts.horizontalize_vertical));
    }
  }
  const qs = params.toString();

  // Attach per-document rules, bypass flag, and public-mode enabled global rules
  // (reusing captured rules when converting directly from a dry-run estimate).
  let docRules;
  let bypassGlobalRules;
  let globalRulesToSend;
  if (opts.capturedRules) {
    docRules = Array.isArray(opts.capturedRules.docRules) ? opts.capturedRules.docRules : [];
    bypassGlobalRules = !!opts.capturedRules.bypassGlobalRules;
    globalRulesToSend = Array.isArray(opts.capturedRules.globalRules)
      ? opts.capturedRules.globalRules
      : [];
  } else {
    docRules = [];
    for (const chip of QUICK_RULE_CHIPS) {
      if (state.docQuickChips.has(chip.id)) {
        const loc = chip[state.lang] || chip.en;
        docRules.push({
          title: loc.title,
          instruction: loc.instruction,
          category: chip.category,
          action: { type: chip.actionType },
        });
      }
    }
    const freeRuleText = String(state.docRuleText || "").trim();
    if (freeRuleText) {
      docRules.push({
        title: freeRuleText.slice(0, 48),
        instruction: freeRuleText,
        category: "custom",
        action: { type: "custom_prompt", prompt: freeRuleText },
      });
    }
    bypassGlobalRules = !!state.bypassGlobalRules;
    globalRulesToSend =
      isPublicMode() && !bypassGlobalRules
        ? state.globalRules.filter((r) => r && r.enabled !== false)
        : [];
  }
  const capturedRules = {
    docRules: docRules.map((r) => ({ ...r })),
    bypassGlobalRules,
    globalRules: globalRulesToSend.map((r) => ({ ...r })),
  };
  if (docRules.length > 0) {
    form.append("doc_rules", JSON.stringify(docRules));
  }
  if (bypassGlobalRules) {
    form.append("bypass_global_rules", "true");
  }
  if (isPublicMode() && !bypassGlobalRules && globalRulesToSend.length > 0) {
    form.append("global_rules", JSON.stringify(globalRulesToSend));
  }

  try {
    const batch = await apiFetch(`/api/jobs${qs ? `?${qs}` : ""}`, {
      method: "POST",
      body: form,
    });
    // Reset per-document rules & bypass flag right after successful fresh upload POST (P1-8)
    if (!opts.capturedRules) {
      resetHeroDocRules();
    }
    state.activeBatchId = batch.batch_id;
    for (const j of batch.jobs || []) {
      state.jobs.set(j.job_id, j);
      if (isDryRun) {
        state.dryRunJobs.add(j.job_id);
        state.dryRunSourceFiles.set(j.job_id, {
          files: picked,
          capturedRules,
        });
      }
    }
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
    toast(formatApiError(err), "error");
    if (err.status === 429 || err.status === 402) loadConfig();
  } finally {
    $("fileInput").value = "";
  }
}

async function launchSample(sampleId) {
  const existingId = state.sampleJobById.get(sampleId);
  if (existingId) {
    const existing = state.jobs.get(existingId);
    if (
      existing &&
      (existing.status === "completed" ||
        existing.status === "waiting_review" ||
        existing.status === "running" ||
        existing.status === "queued")
    ) {
      selectJob(existingId);
      switchView("studio");
      return;
    }
    state.sampleJobById.delete(sampleId);
    persistSampleJobMap();
  }
  try {
    const snap = await apiFetch("/api/jobs/sample", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ sample_id: sampleId, mode: "replay" }),
    });
    state.jobs.set(snap.job_id, snap);
    state.sampleJobById.set(sampleId, snap.job_id);
    persistSampleJobMap();
    renderQueue();
    if (isPublicMode()) connectGlobalSse();
    selectJob(snap.job_id);
    switchView("studio");
  } catch (err) {
    toast(formatApiError(err), "error");
  }
}

async function loadInitialJobs() {
  try {
    const jobs = await apiFetch("/api/jobs");
    if (Array.isArray(jobs)) {
      for (const j of jobs) state.jobs.set(j.job_id, j);
      for (const [sId, jId] of Array.from(state.sampleJobById.entries())) {
        if (!state.jobs.has(jId)) state.sampleJobById.delete(sId);
      }
      persistSampleJobMap();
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
          const isDry = !!parsed.payload?.dry_run || state.dryRunJobs.has(parsed.job_id);
          if (isDry) {
            state.dryRunJobs.add(parsed.job_id);
            snap.epub_ready = false;
          } else {
            snap.epub_ready = true;
          }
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

function isDryRunFinalized(jobId) {
  const snap = state.jobs.get(jobId);
  if (!snap) return false;
  return snap.status === "completed" && !snap.epub_ready && !snap.error;
}

function renderDryRunBanner(jobId) {
  const pl = state.preflightByJob.get(jobId);
  const srcEntry = state.dryRunSourceFiles.get(jobId);
  const srcFiles = Array.isArray(srcEntry) ? srcEntry : srcEntry?.files;
  const capturedRules = Array.isArray(srcEntry) ? null : srcEntry?.capturedRules || null;
  const msg = pl
    ? t("preflightDoneSummary")(
        pl.total_pages,
        pl.estimated_native_pages,
        pl.estimated_vlm_pages,
        Number(pl.estimated_cost_usd || 0).toFixed(4),
      )
    : t("preflightDoneFallback");
  showBanner(msg, "is-info", {
    label: srcFiles?.length ? t("preflightStartConvert") : t("preflightNewUpload"),
    onClick: () => {
      setRunMode(false);
      if (srcFiles?.length) {
        state.dryRunSourceFiles.delete(jobId);
        uploadFiles(srcFiles, { forceConvert: true, capturedRules });
      } else {
        switchView("hero");
        $("fileInput").click();
      }
    },
  });
}

function finalizeDryRunJob(jobId, pl = null) {
  if (pl) state.preflightByJob.set(jobId, pl);
  state.dryRunJobs.add(jobId);
  const snap = state.jobs.get(jobId);
  if (snap) {
    snap.status = "completed";
    snap.epub_ready = false;
    if (pl?.total_pages) snap.total_pages = pl.total_pages;
  }
  renderQueue();
  if (jobId !== state.activeJobId) return;
  updateDownloadButton();
  updateJobControls();
  updateTelemetry();
  renderFilmstrip();
  renderDryRunBanner(jobId);
}

async function selectJob(jobId) {
  if (state.activeJobId === jobId && state.jobSse) return;
  // Save outgoing job's draft text before switching
  if (state.activeJobId && state.activeJobId !== jobId) {
    saveActiveChatDraft();
  }
  if (state.jobSse) {
    state.jobSse.close();
    state.jobSse = null;
  }
  if (state.sequencerTimer) {
    clearTimeout(state.sequencerTimer);
    state.sequencerTimer = null;
  }
  if (!$("promoteBackdrop").hidden && state.pendingSuggestedRuleJobId && state.pendingSuggestedRuleJobId !== jobId) {
    closePromoteModal();
  }

  const gen = ++state.selectJobGen;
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
  state.chatPickActive = false;
  state.pickModeOnMobile = false;
  closeMentionMenu();
  state.followLive = true;
  $("followLiveCheckbox").checked = true;

  // Restore target job's saved composer draft immediately
  const nextCs = getChatState(jobId);
  const chatInput = $("chatInput");
  if (chatInput) {
    chatInput.value = nextCs.draftText || "";
    autoResizeChatInput();
    updateChatCharCount();
  }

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
  updateChatTriggers();
  renderChatPanel();
  renderQueue();

  let freshSnap = snap || null;
  try {
    const [fresh, css, chapters, reviews] = await Promise.all([
      apiFetch(`/api/jobs/${encodeURIComponent(jobId)}`),
      apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/epub/css`).catch(() => ""),
      apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/chapters`).catch(() => []),
      apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/reviews?status=pending`).catch(() => []),
    ]);
    if (gen !== state.selectJobGen || state.activeJobId !== jobId) return;

    freshSnap = fresh;
    state.jobs.set(jobId, fresh);
    state.epubCss = css || "";
    state.chapters = Array.isArray(chapters) ? chapters : [];
    state.reviews = Array.isArray(reviews) ? reviews : [];

    // P1-3: Default completed/waiting_review jobs with epub_ready to first server-rendered chapter
    // so reload / switch-back shows post-edit content rather than stale __live__ SSE fragments.
    const preferChapterView =
      !!fresh.epub_ready &&
      (fresh.status === "completed" || fresh.status === "waiting_review") &&
      state.chapters.length > 0;
    if (preferChapterView) {
      state.selectedChapter = state.chapters[0].id;
    }

    renderChapterSelect();
    updateTelemetry();
    updateReviewTrayBadge();
    renderFilmstrip();
    updateDownloadButton();
    updateJobControls();
    updateChatTriggers();
    loadChatSession(jobId, { force: !!nextCs.needsPreviewRefresh });
    nextCs.needsPreviewRefresh = false;

    if (preferChapterView) {
      loadSelectedChapter(jobId);
    }

    if (fresh.status === "completed" && !fresh.epub_ready) {
      finalizeDryRunJob(jobId, state.preflightByJob.get(jobId) || null);
    } else if (fresh.status === "completed") {
      loadReport(jobId).then((r) => {
        if (gen !== state.selectJobGen || state.activeJobId !== jobId) return;
        if (fresh.epub_ready) showCompletionSeal(r);
        updateJobControls();
        updateChatTriggers();
      }).catch(() => {});
    }
  } catch (err) {
    if (gen !== state.selectJobGen || state.activeJobId !== jobId) return;
    toast(formatApiError(err), "error");
  }

  if (gen !== state.selectJobGen || state.activeJobId !== jobId) return;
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
      state.preflightByJob.set(ev.job_id, pl);
      if (pl.dry_run || state.dryRunJobs.has(ev.job_id) || isDryRunFinalized(ev.job_id)) {
        finalizeDryRunJob(ev.job_id, pl);
      } else if (snap && (snap.status === "running" || snap.status === "queued")) {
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

    case "job_completed": {
      const isDry = !!pl.dry_run || state.dryRunJobs.has(ev.job_id);
      if (isDry) {
        finalizeDryRunJob(ev.job_id, state.preflightByJob.get(ev.job_id) || null);
        break;
      }
      if (snap) {
        snap.status = "completed";
        if (pl.report?.pages_total) snap.completed_pages = pl.report.pages_total;
        snap.epub_ready = true;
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
        // Clear any transient backoff/preflight banners when finished cleanly
        $("statusBanner").hidden = true;
        showCompletionSeal(pl.report);
        if (state.activeJobId) loadChatSession(state.activeJobId, { force: true });
      }
      updateDownloadButton();
      updateJobControls();
      updateChatTriggers();
      updateTelemetry();
      renderQueue();
      refreshChapters(ev.job_id);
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
    }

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
  if (state.mentionOpen) {
    ensurePageBlocksLoaded(state.activeJobId, pageNum).then(() => {
      if (state.mentionOpen) renderMentionMenu();
    });
  }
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
      .is-hl { outline: 2px solid var(--unspine-accent, #18181B); outline-offset: 4px; border-radius: 4px; }
      @keyframes matIn { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: translateY(0); } }
      @media (prefers-reduced-motion: reduce) { .page-chunk { animation: none; } }
    </style>
    <style id="unspine-epub-css">${state.epubCss.replaceAll("</style", "<\\/style")}</style>
  `;
  iframe.srcdoc = `<!DOCTYPE html><html><head>${baseCss}</head><body id="liveRoot"></body></html>`;
  state.iframeDocReady = true;
  iframe.addEventListener("load", () => injectChatPickHooks(iframe), { once: true });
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
    const isDarkReader = state.readerTheme === "dark";
    doc.documentElement.style.background = theme.bg;
    doc.documentElement.style.color = theme.fg;
    doc.documentElement.style.setProperty("--unspine-accent", isDarkReader ? "#FAFAFA" : "#18181B");
    doc.documentElement.style.setProperty("--unspine-accent-soft", isDarkReader ? "rgba(250, 250, 250, 0.09)" : "rgba(24, 24, 27, 0.06)");
    doc.documentElement.style.setProperty("--unspine-accent-ring", isDarkReader ? "rgba(250, 250, 250, 0.45)" : "rgba(24, 24, 27, 0.42)");
    doc.body.style.background = theme.bg;
    doc.body.style.color = theme.fg;
    doc.body.style.fontSize = `${state.readerFontPx}px`;
  }
}

function injectEpubCssIntoIframe(iframe, cssText) {
  const doc = iframe?.contentDocument;
  if (!doc?.head) return;
  let styleEl = doc.getElementById("unspine-epub-css");
  if (!styleEl) {
    styleEl = doc.createElement("style");
    styleEl.id = "unspine-epub-css";
    doc.head.appendChild(styleEl);
  } else if (doc.head.lastElementChild !== styleEl) {
    // Keep epub CSS after chapter/host styles so style overrides always apply immediately.
    const pickStyle = doc.getElementById("unspine-chat-pick-style");
    if (pickStyle) doc.head.insertBefore(styleEl, pickStyle);
    else doc.head.appendChild(styleEl);
  }
  styleEl.textContent = String(cssText || "").replaceAll("</style", "<\\/style");
}

async function refreshEpubCss(jobId) {
  if (!jobId) return;
  try {
    const css = await apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/epub/css?t=${Date.now()}`);
    if (jobId !== state.activeJobId) return;
    state.epubCss = css || "";
    injectEpubCssIntoIframe($("readerIframe"), state.epubCss);
  } catch { /* ignore */ }
}

function syncRootAttributes(doc, parsedDoc) {
  if (!doc || !parsedDoc) return;
  for (const attr of ["dir", "lang", "class"]) {
    const val = parsedDoc.documentElement?.getAttribute(attr);
    if (val != null) doc.documentElement.setAttribute(attr, val);
    else doc.documentElement.removeAttribute(attr);
  }
  const bodyDir = parsedDoc.body?.getAttribute("dir");
  if (bodyDir != null) doc.body.setAttribute("dir", bodyDir);
  else doc.body.removeAttribute("dir");
  const keepPick = doc.body.classList.contains("unspine-pick-active");
  const incomingBodyClass = parsedDoc.body?.getAttribute("class") || "";
  doc.body.className = incomingBodyClass;
  if (keepPick) doc.body.classList.add("unspine-pick-active");
}

function refreshLivePageDividers() {
  const doc = $("readerIframe")?.contentDocument;
  if (!doc) return;
  doc.querySelectorAll("section.page-chunk[data-chunk-page]").forEach((sec) => {
    const pNum = Number(sec.dataset.chunkPage);
    const div = sec.querySelector(".page-divider");
    if (div && pNum > 0) div.textContent = t("pageDivider")(pNum);
  });
}

async function refreshChapters(targetJobId = null) {
  const jobId = targetJobId || state.activeJobId;
  if (!jobId) return;
  try {
    const list = await apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/chapters`);
    if (jobId !== state.activeJobId) return;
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

async function loadSelectedChapter(targetJobId = null) {
  const jobId = targetJobId || state.activeJobId;
  if (!jobId) return;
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
      if (jobId !== state.activeJobId) return;
      for (const p of sorted) appendLiveFragment(p, false);
      applyReaderTheme();
      refreshEpubCss(jobId);
    };
    if (iframe.contentDocument?.readyState === "complete" && iframe.contentDocument?.getElementById("liveRoot")) {
      renderAll();
    } else {
      iframe.addEventListener("load", renderAll, { once: true });
    }
    return;
  }
  const chId = state.selectedChapter;
  try {
    const html = await apiFetch(
      `/api/jobs/${encodeURIComponent(jobId)}/chapters/${encodeURIComponent(chId)}/html`,
    );
    if (jobId !== state.activeJobId || chId !== state.selectedChapter) return;
    $("readerEmptyState").hidden = true;
    const iframe = $("readerIframe");
    iframe.hidden = false;
    state.iframeDocReady = false;
    iframe.srcdoc = html;
    iframe.addEventListener("load", () => {
      if (jobId !== state.activeJobId) return;
      applyReaderTheme();
      injectChatPickHooks(iframe);
      syncIframeChatHighlight();
      refreshEpubCss(jobId);
    }, { once: true });
  } catch (err) {
    if (jobId !== state.activeJobId) return;
    toast(formatApiError(err), "error");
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
  updateChatTriggers();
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
  updateChatTriggers();
  renderQueue();
}

function updateReviewTrayBadge() {
  const n = state.reviews.length;
  const btn = $("reviewTrayBtn");
  btn.hidden = n === 0;
  $("reviewTrayLabel").textContent = t("needsReview")(n);
}

function showBanner(msg, cls = "", action = null) {
  const b = $("statusBanner");
  b.className = `status-banner ${cls}`;
  b.innerHTML = "";
  const main = document.createElement("div");
  main.className = "status-banner-main";
  const textSpan = document.createElement("span");
  textSpan.textContent = msg;
  main.appendChild(textSpan);
  const acts = document.createElement("div");
  acts.className = "status-banner-actions";
  if (action?.label && typeof action.onClick === "function") {
    const actBtn = document.createElement("button");
    actBtn.type = "button";
    actBtn.className = "btn btn-primary btn-xs";
    actBtn.textContent = action.label;
    actBtn.addEventListener("click", action.onClick);
    acts.appendChild(actBtn);
  }
  const dismiss = document.createElement("button");
  dismiss.type = "button";
  dismiss.className = "btn btn-ghost btn-xs";
  dismiss.setAttribute("aria-label", "Dismiss");
  dismiss.textContent = "✕";
  dismiss.addEventListener("click", () => { b.hidden = true; });
  acts.appendChild(dismiss);
  b.append(main, acts);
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
  updateChatTriggers();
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
  updateChatTriggers();
}

function closeReviewModal() {
  state.modalEditMode = null;
  $("reviewBackdrop").hidden = true;
  updateChatTriggers();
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
  updateChatTriggers();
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

// =========================================================
// GLOBAL RULES, PRE-ANALYSIS BAR & RULE PROMOTION
// =========================================================
function normalizeRuleCategory(cat) {
  const raw = String(cat || "custom").toLowerCase().trim();
  if (["table", "tables", "figure", "figures", "image", "images", "tables_as_images"].includes(raw)) return "tables";
  if (["math", "formula", "formulas", "equation", "equations", "math_as_images"].includes(raw)) return "math";
  if (["layout", "header", "headers", "footer", "footers", "column", "columns", "strip_headers_footers"].includes(raw)) return "layout";
  if (["term", "terms", "terminology", "language", "english", "preserve_original_terms"].includes(raw)) return "terms";
  if (["footnote", "footnotes", "note", "notes", "citation"].includes(raw)) return "footnotes";
  if (["style", "typography", "tone", "formatting", "callout", "style_override"].includes(raw)) return "style";
  return "custom";
}

function getRuleCategoryLabel(cat) {
  const key = normalizeRuleCategory(cat);
  const entry = RULE_CATEGORY_LABELS[key] || RULE_CATEGORY_LABELS.custom;
  return entry[state.lang] || entry.en;
}

function populateRuleCategorySelect(selectEl, selected = "custom") {
  if (!selectEl) return;
  const norm = normalizeRuleCategory(selected);
  selectEl.innerHTML = "";
  for (const [key, labels] of Object.entries(RULE_CATEGORY_LABELS)) {
    const opt = document.createElement("option");
    opt.value = key;
    opt.textContent = labels[state.lang] || labels.en;
    selectEl.appendChild(opt);
  }
  selectEl.value = RULE_CATEGORY_LABELS[norm] ? norm : "custom";
}

function readLocalGlobalRules() {
  try {
    const raw = window.localStorage.getItem(GLOBAL_RULES_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function writeLocalGlobalRules(rules) {
  try {
    window.localStorage.setItem(GLOBAL_RULES_STORAGE_KEY, JSON.stringify(Array.isArray(rules) ? rules : []));
  } catch {
    /* ignore quota/privacy errors */
  }
}

function isSessionRulesMode() {
  return state.rulesStorageMode === "session" || isPublicMode();
}

const SINGLETON_RULE_ACTIONS = new Set([
  "tables_as_images",
  "math_as_images",
  "strip_headers_footers",
]);

function normalizeRuleInstruction(text) {
  return String(text || "").trim().replace(/\s+/g, " ").toLowerCase();
}

function isPresetAlreadyAdded(preset, existingRules) {
  const presetId = String(preset?.id || "").trim();
  const presetInstrs = new Set(
    [preset?.instruction, preset?.instruction_en]
      .map(normalizeRuleInstruction)
      .filter(Boolean),
  );
  const presetActionType = preset?.action?.type || "";
  const isSingleton = SINGLETON_RULE_ACTIONS.has(presetActionType);

  return existingRules.some((r) => {
    if (!r) return false;
    if (presetId && r.id === presetId) return true;
    if (isSingleton && r.action?.type === presetActionType) return true;
    const ri = normalizeRuleInstruction(r.instruction);
    if (ri && presetInstrs.has(ri)) return true;
    return false;
  });
}

function ruleIdentityKey(rule) {
  const title = String(rule?.title || "").trim().toLowerCase();
  const instruction = String(rule?.instruction || "").trim().toLowerCase();
  return `${title}\u0000${instruction}`;
}

function isRulePresentInList(rule, list) {
  if (!rule || !Array.isArray(list)) return false;
  const rid = String(rule.id || "").trim();
  const rkey = ruleIdentityKey(rule);
  return list.some((item) => {
    if (!item) return false;
    if (rid && String(item.id || "").trim() === rid) return true;
    return ruleIdentityKey(item) === rkey;
  });
}

function mergeRulesDedup(primaryRules, fallbackRules) {
  const merged = [];
  const seenIds = new Set();
  const seenKeys = new Set();
  const addRule = (r) => {
    if (!r || typeof r !== "object") return;
    const rid = String(r.id || "").trim();
    const rkey = ruleIdentityKey(r);
    if ((rid && seenIds.has(rid)) || seenKeys.has(rkey)) return;
    if (rid) seenIds.add(rid);
    seenKeys.add(rkey);
    merged.push(r);
  };
  for (const r of Array.isArray(primaryRules) ? primaryRules : []) addRule(r);
  for (const r of Array.isArray(fallbackRules) ? fallbackRules : []) addRule(r);
  return merged;
}

async function loadGlobalRules() {
  try {
    const res = await apiFetch("/api/rules");
    state.rulesStorageMode = res?.storage_mode || (isPublicMode() ? "session" : "server");
    state.maxRules = Number(res?.max_rules) || 50;
    const serverPresets = Array.isArray(res?.presets) && res.presets.length > 0 ? res.presets : null;
    state.rulePresets = serverPresets || DEFAULT_RULE_PRESETS;

    let serverRules = Array.isArray(res?.rules) ? res.rules : [];

    // Public/session mode reload fallback: sync any cached localStorage rules missing from
    // the server (even when serverRules is non-empty after a partial sync or later write).
    let syncFailed = false;
    if (isSessionRulesMode()) {
      const cached = readLocalGlobalRules();
      const missing = cached.filter((r) => r && !isRulePresentInList(r, serverRules));
      if (missing.length > 0) {
        const synced = [];
        for (const r of missing) {
          if (serverRules.length >= state.maxRules) break;
          try {
            const created = await apiFetch("/api/rules", {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify({
                title: r.title,
                instruction: r.instruction,
                category: r.category || "custom",
                action: r.action || { type: "custom_prompt", prompt: r.instruction },
                enabled: r.enabled !== false,
                source: r.source || "user",
              }),
            });
            if (Array.isArray(created?.rules)) {
              serverRules = created.rules;
            } else if (created?.rule) {
              synced.push(created.rule);
              serverRules = mergeRulesDedup(serverRules, [created.rule]);
            }
          } catch (err) {
            syncFailed = true;
            toast(formatApiError(err), "error");
            break;
          }
        }
        if (serverRules.length === 0 && synced.length > 0) serverRules = synced;
      }
      const remainingMissing = cached.filter((r) => r && !isRulePresentInList(r, serverRules));
      if (syncFailed || remainingMissing.length > 0) {
        // Never drop unsynced cached rules; merge serverRules + remaining unsynced into both state & cache.
        const merged = mergeRulesDedup(serverRules, remainingMissing);
        state.globalRules = merged;
        writeLocalGlobalRules(merged);
        renderRulesUi();
        return;
      }
    }

    state.globalRules = serverRules;
    if (isSessionRulesMode()) writeLocalGlobalRules(state.globalRules);
  } catch {
    // Graceful fallback if endpoint is briefly unreachable
    if (state.globalRules.length === 0) {
      state.globalRules = readLocalGlobalRules();
    }
    if (!state.rulePresets.length) state.rulePresets = DEFAULT_RULE_PRESETS;
  }
  renderRulesUi();
}

async function createGlobalRule(payload) {
  const body = {
    title: String(payload.title || "").trim(),
    instruction: String(payload.instruction || "").trim(),
    category: payload.category || "custom",
    action: payload.action || { type: "custom_prompt", prompt: String(payload.instruction || "").trim() },
    enabled: payload.enabled !== undefined ? !!payload.enabled : true,
    source: payload.source || "user",
  };
  if (!body.title || !body.instruction) return null;

  if (state.globalRules.length >= state.maxRules) {
    toast(t("rulesMaxReached")(state.maxRules), "error");
    return null;
  }

  try {
    const res = await apiFetch("/api/rules", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
    });
    let nextRules = Array.isArray(res?.rules)
      ? res.rules
      : (res?.rule ? [...state.globalRules, res.rule] : state.globalRules);
    if (isSessionRulesMode()) {
      // Preserve any still-unsynced cached rules so a write after a failed sync never wipes them.
      const cached = readLocalGlobalRules();
      nextRules = mergeRulesDedup(nextRules, cached);
      writeLocalGlobalRules(nextRules);
    }
    state.globalRules = nextRules;
    renderRulesUi();
    return res?.rule || true;
  } catch (err) {
    toast(formatApiError(err), "error");
    return null;
  }
}

async function updateGlobalRule(id, patch) {
  const targetRule = state.globalRules.find((r) => r && r.id === id);
  try {
    const res = await apiFetch(`/api/rules/${encodeURIComponent(id)}`, {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch),
    });
    let nextRules = Array.isArray(res?.rules)
      ? res.rules
      : (res?.rule ? state.globalRules.map((r) => (r.id === id ? res.rule : r)) : state.globalRules);
    if (isSessionRulesMode()) {
      const targetKey = targetRule ? ruleIdentityKey(targetRule) : null;
      const remainingCached = readLocalGlobalRules().filter(
        (r) => r && r.id !== id && (!targetKey || ruleIdentityKey(r) !== targetKey),
      );
      nextRules = mergeRulesDedup(nextRules, remainingCached);
      writeLocalGlobalRules(nextRules);
    }
    state.globalRules = nextRules;
    renderRulesUi();
    return res?.rule || true;
  } catch (err) {
    toast(formatApiError(err), "error");
    return null;
  }
}

async function deleteGlobalRule(id) {
  const targetRule = state.globalRules.find((r) => r && r.id === id);
  try {
    const res = await apiFetch(`/api/rules/${encodeURIComponent(id)}`, {
      method: "DELETE",
    });
    let nextRules = Array.isArray(res?.rules)
      ? res.rules
      : state.globalRules.filter((r) => r.id !== id);
    if (isSessionRulesMode()) {
      // Explicitly remove the deleted rule from localStorage immediately so it is never resurrected,
      // while preserving any unrelated still-unsynced cached rules.
      const targetKey = targetRule ? ruleIdentityKey(targetRule) : null;
      const remainingCached = readLocalGlobalRules().filter(
        (r) => r && r.id !== id && (!targetKey || ruleIdentityKey(r) !== targetKey),
      );
      nextRules = mergeRulesDedup(nextRules, remainingCached);
      writeLocalGlobalRules(nextRules);
    }
    state.globalRules = nextRules;
    if (state.editingRuleId === id) state.editingRuleId = null;
    renderRulesUi();
    toast(t("rulesDeletedToast"));
    return true;
  } catch (err) {
    // In public/session mode, an unsynced local-only cached rule does not yet exist on the server
    // (DELETE returns 404). Remove it cleanly from local state and localStorage anyway.
    if (isSessionRulesMode() && (err?.status === 404 || /rule not found/i.test(String(err?.message || "")))) {
      const targetKey = targetRule ? ruleIdentityKey(targetRule) : null;
      const nextRules = state.globalRules.filter(
        (r) => r && r.id !== id && (!targetKey || ruleIdentityKey(r) !== targetKey),
      );
      const remainingCached = readLocalGlobalRules().filter(
        (r) => r && r.id !== id && (!targetKey || ruleIdentityKey(r) !== targetKey),
      );
      writeLocalGlobalRules(remainingCached);
      state.globalRules = nextRules;
      if (state.editingRuleId === id) state.editingRuleId = null;
      renderRulesUi();
      toast(t("rulesDeletedToast"));
      return true;
    }
    toast(formatApiError(err), "error");
    return false;
  }
}

function renderRulesUi() {
  renderHeroRulesBar();
  renderRulesBadgeAndHeader();
  renderRulesList();
  renderRulePresets();
  populateRuleCategorySelect($("ruleNewCategory"), $("ruleNewCategory")?.value || "custom");
}

function renderRulesBadgeAndHeader() {
  const enabledCount = state.globalRules.filter((r) => r && r.enabled !== false).length;
  const badge = $("rulesCountBadge");
  if (badge) {
    badge.textContent = String(enabledCount);
    badge.hidden = enabledCount === 0;
  }
  const notice = $("rulesStorageNotice");
  const dot = $("rulesStorageDot");
  const txt = $("rulesStorageText");
  if (notice && dot && txt) {
    const session = isSessionRulesMode();
    notice.className = `rules-storage-notice ${session ? "is-session" : "is-server"}`;
    dot.className = `status-dot ${session ? "dot-warn" : "dot-ok"}`;
    txt.textContent = session ? t("rulesStorageSession") : t("rulesStorageServer");
  }
  const capEl = $("rulesCapacityText");
  if (capEl) capEl.textContent = `${state.globalRules.length} / ${state.maxRules}`;
  const addBtn = $("ruleAddToggleBtn");
  if (addBtn) addBtn.disabled = state.globalRules.length >= state.maxRules;
}

function renderHeroRulesBar() {
  const input = $("docRuleInput");
  if (input) input.placeholder = t("heroRulesPlaceholder");

  const chipRow = $("heroRuleChipRow");
  if (chipRow) {
    chipRow.innerHTML = "";
    for (const chip of QUICK_RULE_CHIPS) {
      const btn = document.createElement("button");
      btn.type = "button";
      const active = state.docQuickChips.has(chip.id);
      btn.className = `rule-chip ${active ? "is-active" : ""}`;
      btn.setAttribute("aria-pressed", String(active));
      const loc = chip[state.lang] || chip.en;
      btn.textContent = loc.label;
      btn.addEventListener("click", () => {
        if (state.docQuickChips.has(chip.id)) state.docQuickChips.delete(chip.id);
        else state.docQuickChips.add(chip.id);
        renderHeroRulesBar();
      });
      chipRow.appendChild(btn);
    }
  }

  const enabled = state.globalRules.filter((r) => r && r.enabled !== false);
  const summaryEl = $("heroRulesSummary");
  const dotEl = $("heroRulesDot");
  const wrapEl = summaryEl?.parentElement;
  if (summaryEl && dotEl && wrapEl) {
    wrapEl.classList.toggle("is-bypassed", state.bypassGlobalRules && enabled.length > 0);
    if (enabled.length === 0) {
      summaryEl.textContent = t("heroRulesNone");
      dotEl.className = "status-dot dot-muted";
    } else {
      summaryEl.textContent = t("heroRulesActiveSummary")(
        enabled.length,
        enabled[0].title || enabled[0].instruction || "Rule",
        Math.max(0, enabled.length - 1),
      );
      dotEl.className = `status-dot ${state.bypassGlobalRules ? "dot-muted" : "dot-ok"}`;
    }
  }
}

function renderRulesList() {
  const root = $("rulesList");
  if (!root) return;
  root.innerHTML = "";

  if (state.globalRules.length === 0) {
    const empty = document.createElement("div");
    empty.className = "rules-empty";
    empty.textContent = t("rulesEmpty");
    root.appendChild(empty);
    return;
  }

  for (const rule of state.globalRules) {
    const item = document.createElement("div");
    item.className = `rule-item ${rule.enabled === false ? "is-disabled" : ""}`;

    if (state.editingRuleId === rule.id) {
      const form = document.createElement("form");
      form.className = "rule-editor-form";
      form.style.border = "0";
      form.style.padding = "0";
      form.style.background = "transparent";
      form.innerHTML = `
        <label class="field">
          <span>${escapeHtml(t("ruleFieldTitle"))}</span>
          <input class="input" name="title" type="text" required maxlength="300" value="${escapeHtml(rule.title)}" />
        </label>
        <label class="field">
          <span>${escapeHtml(t("ruleFieldCategory"))}</span>
          <select class="input" name="category"></select>
        </label>
        <label class="field">
          <span>${escapeHtml(t("ruleFieldInstruction"))}</span>
          <textarea class="input rule-textarea" name="instruction" rows="3" required maxlength="300">${escapeHtml(rule.instruction)}</textarea>
        </label>
        <div class="rule-editor-actions">
          <button type="button" class="btn btn-ghost btn-xs" data-act="cancel">${escapeHtml(t("cancelChange"))}</button>
          <button type="submit" class="btn btn-primary btn-xs">${escapeHtml(t("ruleSaveBtn"))}</button>
        </div>
      `;
      populateRuleCategorySelect(form.querySelector('select[name="category"]'), rule.category);
      form.querySelector('[data-act="cancel"]').addEventListener("click", () => {
        state.editingRuleId = null;
        renderRulesList();
      });
      form.addEventListener("submit", async (e) => {
        e.preventDefault();
        const fd = new FormData(form);
        const title = String(fd.get("title") || "").trim();
        const instruction = String(fd.get("instruction") || "").trim();
        const category = String(fd.get("category") || "custom");
        if (!title || !instruction) return;
        const ok = await updateGlobalRule(rule.id, {
          title,
          instruction,
          category,
          action: rule.action?.type === "custom_prompt"
            ? { type: "custom_prompt", prompt: instruction }
            : rule.action,
        });
        if (ok) {
          state.editingRuleId = null;
          renderRulesList();
          toast(t("rulesUpdatedToast"), "ok");
        }
      });
      item.appendChild(form);
      root.appendChild(item);
      continue;
    }

    const head = document.createElement("div");
    head.className = "rule-item-head";
    head.innerHTML = `
      <div class="rule-item-title-wrap">
        <span class="badge badge-neutral">${escapeHtml(getRuleCategoryLabel(rule.category))}</span>
        <span class="rule-item-title" title="${escapeHtml(rule.title)}">${escapeHtml(rule.title)}</span>
      </div>
      <label class="rule-switch" title="${escapeHtml(rule.title)}">
        <input type="checkbox" ${rule.enabled !== false ? "checked" : ""} aria-label="${escapeHtml(rule.title)}" />
        <span class="rule-switch-track"></span>
      </label>
    `;
    head.querySelector("input").addEventListener("change", (e) => {
      updateGlobalRule(rule.id, { enabled: e.target.checked });
    });

    const desc = document.createElement("p");
    desc.className = "rule-item-instruction";
    desc.textContent = rule.instruction || "";

    const actions = document.createElement("div");
    actions.className = "rule-item-actions";
    const src = rule.source === "chat_promoted"
      ? `<span class="muted-text" style="font-size:10.5px">AI</span>`
      : `<span></span>`;
    actions.innerHTML = `
      ${src}
      <div class="rule-item-btns">
        <button type="button" class="btn btn-ghost btn-xs" data-act="edit">${escapeHtml(t("ruleEditBtn"))}</button>
        <button type="button" class="btn btn-ghost btn-xs btn-danger-ghost" data-act="del">${escapeHtml(t("ruleDeleteBtn"))}</button>
      </div>
    `;
    actions.querySelector('[data-act="edit"]').addEventListener("click", () => {
      state.editingRuleId = rule.id;
      renderRulesList();
    });
    actions.querySelector('[data-act="del"]').addEventListener("click", () => {
      deleteGlobalRule(rule.id);
    });

    item.append(head, desc, actions);
    root.appendChild(item);
  }
}

function renderRulePresets() {
  const grid = $("rulePresetsGrid");
  if (!grid) return;
  grid.innerHTML = "";

  const list = state.rulePresets?.length ? state.rulePresets : DEFAULT_RULE_PRESETS;
  for (const preset of list) {
    const title = (state.lang === "en" && preset.title_en) ? preset.title_en : (preset.title || "");
    const instruction = (state.lang === "en" && preset.instruction_en) ? preset.instruction_en : (preset.instruction || "");
    const added = isPresetAlreadyAdded(preset, state.globalRules);

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "preset-rule-chip";
    btn.disabled = added || state.globalRules.length >= state.maxRules;
    btn.textContent = added ? `${title} · ${t("rulesPresetAdded")}` : `+ ${title}`;
    btn.title = instruction;
    btn.addEventListener("click", async () => {
      const ok = await createGlobalRule({
        title,
        instruction,
        category: preset.category || "custom",
        action: preset.action || { type: "custom_prompt", prompt: instruction },
        enabled: true,
        source: "preset",
      });
      if (ok) toast(t("rulesAddedToast"), "ok");
    });
    grid.appendChild(btn);
  }
}

function openRulesDrawer() {
  renderRulesUi();
  loadGlobalRules();
  $("rulesBackdrop").hidden = false;
  updateChatTriggers();
}

function closeRulesDrawer() {
  state.editingRuleId = null;
  $("ruleAddForm").hidden = true;
  $("rulesBackdrop").hidden = true;
}

function openPromoteModal(suggestedRule, jobId = null) {
  if (!suggestedRule) return;
  closeMentionMenu();
  state.pendingSuggestedRule = suggestedRule;
  state.pendingSuggestedRuleJobId = jobId || state.activeJobId;
  renderPromoteCategoryBadge(suggestedRule.category);
  $("promoteRationale").textContent =
    suggestedRule.rationale || suggestedRule.reason || t("promoteDefaultRationale");
  $("promoteTitleInput").value = suggestedRule.title || "";
  $("promoteInstructionInput").value = suggestedRule.instruction || "";
  $("promoteBackdrop").hidden = false;
  updateChatTriggers();
  // P2-3: Move focus into the modal immediately so typing/Enter never goes to #chatInput behind it
  setTimeout(() => {
    if (!$("promoteBackdrop").hidden) {
      $("promoteTitleInput")?.focus();
    }
  }, 0);
}

function renderPromoteCategoryBadge(cat) {
  const badge = $("promoteCategoryBadge");
  if (badge) badge.textContent = getRuleCategoryLabel(cat || "custom");
}

function closePromoteModal() {
  state.pendingSuggestedRule = null;
  state.pendingSuggestedRuleJobId = null;
  $("promoteBackdrop").hidden = true;
}

async function confirmPromoteRule() {
  const pending = state.pendingSuggestedRule;
  if (!pending) return;
  const title = $("promoteTitleInput").value.trim();
  const instruction = $("promoteInstructionInput").value.trim();
  if (!title || !instruction) return;
  const btn = $("promoteSaveBtn");
  btn.disabled = true;
  try {
    const ok = await createGlobalRule({
      title,
      instruction,
      category: pending.category || "custom",
      action: pending.action || { type: "custom_prompt", prompt: instruction },
      enabled: true,
      source: "chat_promoted",
    });
    if (ok) {
      closePromoteModal();
      toast(t("rulesAddedToast"), "ok");
    }
  } finally {
    btn.disabled = false;
  }
}

// =========================================================
// POST-ANALYSIS AI CHAT PANEL (UNIFIED @-MENTION COMPOSER)
// =========================================================
function getChatState(jobId) {
  if (!jobId) {
    return {
      messages: [],
      undoDepth: 0,
      canUndo: false,
      editable: false,
      editMode: "",
      pages: [],
      activeJobRules: [],
      totalCostUsd: 0,
      loading: false,
      sending: false,
      errorText: "",
      loaded: false,
      needsPreviewRefresh: false,
      draftText: "",
      contextTags: [],
      blocksCache: new Map(),
      revertedMsgIds: new Set(),
    };
  }
  let cs = state.chatByJob.get(jobId);
  if (!cs) {
    cs = {
      messages: [],
      undoDepth: 0,
      canUndo: false,
      editable: true,
      editMode: "",
      pages: [],
      activeJobRules: [],
      totalCostUsd: 0,
      loading: false,
      sending: false,
      errorText: "",
      loaded: false,
      needsPreviewRefresh: false,
      draftText: "",
      contextTags: [],
      blocksCache: new Map(),
      revertedMsgIds: new Set(),
    };
    state.chatByJob.set(jobId, cs);
  }
  return cs;
}

function getActiveChatTags() {
  return getChatState(state.activeJobId).contextTags;
}

function saveActiveChatDraft() {
  if (!state.activeJobId) return;
  const input = $("chatInput");
  if (input) getChatState(state.activeJobId).draftText = input.value;
}

function formatTagLabel(tag) {
  if (!tag) return "";
  if (tag.kind === "document") return t("chatDocLabel");
  if (tag.kind === "page" && tag.pageNum) return t("chatPageLabel")(tag.pageNum);
  if (tag.kind === "block") {
    const regLabels = t("regions") || {};
    const kind = String(tag.blockKind || "").toLowerCase();
    const kindLabel = kind ? (regLabels[kind] || kind) : t("chatScopeBlock");
    const pagePrefix = tag.pageNum ? `p.${tag.pageNum} ` : "";
    if (tag.selectedText) {
      const snippet = tag.selectedText.slice(0, 18);
      const ellipsis = tag.selectedText.length > 18 ? "…" : "";
      return tag.blockId
        ? `${pagePrefix}${kindLabel} "${snippet}${ellipsis}"`
        : `${pagePrefix}"${snippet}${ellipsis}"`;
    }
    if (tag.ordinal) {
      return `${pagePrefix}${kindLabel} #${tag.ordinal}`;
    }
    return `${pagePrefix}${kindLabel}`;
  }
  return tag.label || "";
}

function refreshContextTagLabels() {
  for (const cs of state.chatByJob.values()) {
    if (!Array.isArray(cs.contextTags)) continue;
    for (const tag of cs.contextTags) {
      tag.label = formatTagLabel(tag);
    }
  }
  renderChatContextTags();
}

function getChatMsgKey(msg, idx) {
  return msg?.id ? String(msg.id) : `idx:${idx}`;
}

function isMobileChatLayout() {
  return window.innerWidth <= 900;
}

function updateChatTriggers() {
  const snap = state.jobs.get(state.activeJobId);
  const ready = state.activeView === "studio" && !!snap?.epub_ready;
  const toggleBtn = $("chatToggleBtn");
  const fab = $("chatFab");
  if (toggleBtn) {
    toggleBtn.hidden = !ready;
    toggleBtn.classList.toggle("is-active", ready && state.chatOpen);
    toggleBtn.setAttribute("aria-expanded", String(ready && state.chatOpen));
  }
  const anyOverlayOpen =
    !$("reviewBackdrop").hidden ||
    !$("settingsBackdrop").hidden ||
    !$("reportBackdrop").hidden ||
    !$("rulesBackdrop").hidden ||
    !$("promoteBackdrop").hidden;
  const showFab = ready && !state.chatOpen && !anyOverlayOpen;
  if (fab) fab.hidden = !showFab;
  document.body.classList.toggle("has-chat-fab", showFab);
}

function setChatOpen(open) {
  const snap = state.jobs.get(state.activeJobId);
  if (open && !snap?.epub_ready) return;
  state.chatOpen = !!open;
  if (open) {
    state.pickModeOnMobile = false;
  } else {
    state.chatPickActive = false;
    closeMentionMenu();
  }

  const panel = $("chatPanel");
  const backdrop = $("chatBackdrop");
  panel.hidden = !state.chatOpen;
  backdrop.hidden = !(state.chatOpen && isMobileChatLayout());
  document.body.classList.toggle(
    "chat-pick-mode",
    state.chatOpen || state.chatPickActive || state.pickModeOnMobile,
  );
  document.body.classList.toggle(
    "has-chat-open",
    state.chatOpen && !isMobileChatLayout(),
  );

  updateChatTriggers();
  updateChatPickButton();
  syncIframePickState();
  syncIframeChatHighlight();
  if (state.chatOpen) {
    renderChatPanel();
    if (state.activeJobId && !getChatState(state.activeJobId).loaded) {
      loadChatSession(state.activeJobId);
    }
    if (!isMobileChatLayout()) {
      setTimeout(() => $("chatInput")?.focus(), 40);
    }
  }
  const realign = () => {
    if (state.spotlightPage > 0) {
      const p = state.pages.get(state.spotlightPage);
      if (p) updateScanBeam(p.progressPct, p.stage, !!p.repairLabel);
    }
  };
  setTimeout(realign, 230);
}

async function loadChatSession(jobId, opts = {}) {
  if (!jobId) return;
  const cs = getChatState(jobId);
  if (cs.loading && !opts.force) return;
  cs.loading = true;
  try {
    const res = await apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/chat`);
    const sess = res?.session || {};
    if (!(cs.revertedMsgIds instanceof Set)) cs.revertedMsgIds = new Set();
    const serverMsgs = Array.isArray(sess.messages) ? sess.messages : [];
    const pendingOptimistic = cs.sending
      ? cs.messages.filter((m) => m && m._optimistic === true)
      : [];
    // Preserve any client-side reverted flag if server hasn't persisted it yet,
    // while trusting server-persisted `msg.reverted === true`.
    const nextMsgs = serverMsgs.map((m, idx) => {
      const mKey = getChatMsgKey(m, idx);
      if (m?.reverted === true) cs.revertedMsgIds.add(mKey);
      return cs.revertedMsgIds.has(mKey) ? { ...m, reverted: true } : m;
    });
    for (const pending of pendingOptimistic) {
      const pendingText = String(pending.content ?? pending.text ?? "");
      const alreadyOnServer = serverMsgs.some(
        (m, i) =>
          i >= Math.max(0, serverMsgs.length - 2) &&
          m?.role === "user" &&
          String(m.content ?? m.text ?? "") === pendingText,
      );
      if (!alreadyOnServer) nextMsgs.push(pending);
    }
    cs.messages = nextMsgs;
    cs.undoDepth = Number(sess.undo_depth ?? res?.undo_depth ?? 0);
    cs.canUndo = Boolean(res?.can_undo ?? cs.undoDepth > 0);
    cs.editable = res?.editable !== false;
    cs.editMode = res?.edit_mode || "";
    cs.pages = Array.isArray(res?.pages) ? res.pages : [];
    cs.activeJobRules = Array.isArray(sess.active_job_rules) ? sess.active_job_rules : [];
    cs.totalCostUsd = Number(sess.total_cost_usd ?? 0);
    cs.loaded = true;
    cs.errorText = "";
  } catch (err) {
    cs.loaded = true;
    if (err.status === 404 || err.status === 400) {
      cs.editable = false;
    }
  } finally {
    cs.loading = false;
    if (jobId === state.activeJobId) renderChatPanel();
  }
}

async function ensurePageBlocksLoaded(jobId, pageNum) {
  if (!jobId || !pageNum) return [];
  const cs = getChatState(jobId);
  if (cs.blocksCache.has(pageNum)) {
    return cs.blocksCache.get(pageNum);
  }
  try {
    const res = await apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/pages/${pageNum}/blocks`);
    const blocks = Array.isArray(res?.blocks) ? res.blocks : [];
    cs.blocksCache.set(pageNum, blocks);
    return blocks;
  } catch {
    return [];
  }
}

function updateChatPickButton() {
  const btn = $("chatPickToggleBtn");
  if (!btn) return;
  const active = state.chatPickActive || state.pickModeOnMobile;
  btn.classList.toggle("is-active", active);
  btn.setAttribute("aria-pressed", String(active));
}

function renderChatContextTags() {
  const wrap = $("chatContextTags");
  if (!wrap) return;
  const tags = getActiveChatTags();
  wrap.hidden = tags.length === 0;
  wrap.innerHTML = "";
  for (const tag of tags) {
    const labelText = formatTagLabel(tag);
    tag.label = labelText;
    const pill = document.createElement("span");
    pill.className = "chat-ctx-tag";
    pill.title = tag.selectedText ? `${labelText} · "${tag.selectedText}"` : labelText;

    const labelSpan = document.createElement("span");
    labelSpan.className = "chat-ctx-tag-label";
    const atSpan = document.createElement("span");
    atSpan.className = "chat-ctx-tag-at";
    atSpan.textContent = "@";
    labelSpan.append(atSpan, document.createTextNode(labelText));

    const rm = document.createElement("button");
    rm.type = "button";
    rm.className = "chat-ctx-tag-remove";
    rm.setAttribute("aria-label", `Remove ${labelText}`);
    rm.textContent = "×";
    rm.addEventListener("click", () => removeChatContextTag(tag.key));

    pill.append(labelSpan, rm);
    wrap.appendChild(pill);
  }
}

function addChatContextTag(tag, { toggleIfExists = false } = {}) {
  if (!tag || !tag.key || !state.activeJobId) return;
  const cs = getChatState(state.activeJobId);
  tag.label = formatTagLabel(tag);
  const existingIdx = cs.contextTags.findIndex((tItem) => tItem.key === tag.key);
  if (existingIdx >= 0) {
    if (toggleIfExists) {
      cs.contextTags.splice(existingIdx, 1);
    } else {
      cs.contextTags[existingIdx] = { ...cs.contextTags[existingIdx], ...tag };
    }
  } else if (tag.kind === "document") {
    cs.contextTags = [tag];
  } else {
    // Allow combining multiple page and/or block tags together (only drop "document").
    cs.contextTags = cs.contextTags.filter((tItem) => tItem.kind !== "document");
    cs.contextTags.push(tag);
  }
  renderChatContextTags();
  syncIframeChatHighlight();
}

function removeChatContextTag(key) {
  if (!state.activeJobId) return;
  const cs = getChatState(state.activeJobId);
  cs.contextTags = cs.contextTags.filter((tItem) => tItem.key !== key);
  renderChatContextTags();
  syncIframeChatHighlight();
}

function popLastChatContextTag() {
  if (!state.activeJobId) return;
  const cs = getChatState(state.activeJobId);
  if (cs.contextTags.length === 0) return;
  cs.contextTags.pop();
  renderChatContextTags();
  syncIframeChatHighlight();
}

function toggleChatPickMode() {
  if (!state.activeJobId) return;
  if (isMobileChatLayout()) {
    state.pickModeOnMobile = true;
    state.chatOpen = false;
    closeMentionMenu();
    $("chatPanel").hidden = true;
    $("chatBackdrop").hidden = true;
    document.body.classList.add("chat-pick-mode");
    syncIframePickState();
    updateChatPickButton();
    updateChatTriggers();
    state.mobilePane = "epub";
    document.querySelectorAll(".mobile-tab").forEach((tEl) =>
      tEl.classList.toggle("is-active", tEl.dataset.pane === "epub"),
    );
    $("splitStage").classList.remove("show-original");
    $("splitStage").classList.add("show-epub");
    toast(t("chatPickMobileToast"));
    return;
  }
  state.chatPickActive = !state.chatPickActive;
  document.body.classList.toggle("chat-pick-mode", state.chatOpen || state.chatPickActive || state.pickModeOnMobile);
  updateChatPickButton();
  syncIframePickState();
  if (state.chatPickActive) {
    toast(t("chatPickHint"));
  }
}

// --- @ Mention Popover ---
function getActiveMentionPageNum() {
  const cs = getChatState(state.activeJobId);
  if (state.spotlightPage > 0) return state.spotlightPage;
  if (cs.pages.length > 0 && cs.pages[0]?.page_num) return Number(cs.pages[0].page_num);
  return 1;
}

function formatMentionPageMeta(pg) {
  if (!pg) return "";
  const parts = [];
  if (state.lang === "ko") {
    if (pg.table_count > 0) parts.push(`표 ${pg.table_count}`);
    if (pg.figure_count > 0) parts.push(`그림 ${pg.figure_count}`);
    if (pg.block_count > 0) parts.push(`블록 ${pg.block_count}`);
  } else {
    if (pg.table_count > 0) parts.push(`${pg.table_count} tbl`);
    if (pg.figure_count > 0) parts.push(`${pg.figure_count} fig`);
    if (pg.block_count > 0) parts.push(`${pg.block_count} blk`);
  }
  return parts.join(" · ");
}

function buildMentionItems(queryRaw) {
  const cs = getChatState(state.activeJobId);
  const snap = state.jobs.get(state.activeJobId);
  const groups = t("chatMentionGroups") || {};
  const regLabels = t("regions") || {};
  const activePage = getActiveMentionPageNum();
  const totalPages = Math.max(
    Number(snap?.total_pages || 0),
    cs.pages.length,
    state.pages.size,
  );
  const q = String(queryRaw || "").trim().toLowerCase();
  const pageNumQueryMatch = q.match(/^(?:p\.?\s*)?(\d+)$/i);
  const queriedPageNum = pageNumQueryMatch ? Number(pageNumQueryMatch[1]) : null;
  const isBareNumberQuery = /^\d+$/.test(q);

  const matches = (item, skipMeta = false) => {
    if (!q) return true;
    const hay = `${item.tag.label} ${skipMeta ? "" : (item.meta || "")} ${item.sub || ""} ${item.searchExtra || ""}`.toLowerCase();
    return hay.includes(q);
  };

  const scopeOut = [];
  const pageOut = [];
  const blockOut = [];

  // 1. Scope (do not match "@전체 문서" via its "2쪽 전체" meta when query is a bare page number)
  const docItem = {
    group: groups.scope || "Scope",
    tag: { kind: "document", key: "doc", label: t("chatDocLabel") },
    meta: totalPages > 0 ? (state.lang === "ko" ? `${totalPages}쪽 전체` : `${totalPages} pp`) : "",
    searchExtra: "document all entire 전체 문서",
  };
  if (matches(docItem, isBareNumberQuery)) scopeOut.push(docItem);

  if (activePage > 0) {
    const curPageItem = {
      group: groups.scope || "Scope",
      tag: { kind: "page", key: `page:${activePage}`, pageNum: activePage, label: t("chatPageLabel")(activePage) },
      displayLabel: t("chatCurPageLabel"),
      meta: `p.${activePage}`,
      searchExtra: `current page 현재 페이지 ${activePage} p.${activePage}`,
    };
    if (matches(curPageItem)) scopeOut.push(curPageItem);
  }

  // 2. Pages
  const pageSummaries = new Map();
  for (const pg of cs.pages || []) {
    if (pg?.page_num > 0) pageSummaries.set(Number(pg.page_num), pg);
  }
  const pageNums = new Set(pageSummaries.keys());
  if (pageNums.size === 0 && totalPages > 0) {
    for (let i = 1; i <= totalPages; i++) pageNums.add(i);
  } else if (pageNums.size === 0) {
    for (const n of state.pages.keys()) pageNums.add(Number(n));
  }
  const sortedPageNums = Array.from(pageNums).sort((a, b) => a - b);
  for (const num of sortedPageNums) {
    const pg = pageSummaries.get(num);
    const it = {
      group: groups.pages || "Pages",
      tag: { kind: "page", key: `page:${num}`, pageNum: num, label: t("chatPageLabel")(num) },
      meta: formatMentionPageMeta(pg),
      searchExtra: `page 페이지 p.${num} ${num}`,
    };
    if (matches(it)) pageOut.push(it);
  }

  // 3. Current page elements (blocks)
  const blocks = cs.blocksCache.get(activePage) || [];
  const kindCounts = new Map();
  const blockGroupLabel = typeof groups.blocks === "function" ? groups.blocks(activePage) : (groups.blocks || "Elements");
  for (const blk of blocks) {
    const kind = String(blk.kind || "paragraph").toLowerCase();
    const ordinal = (kindCounts.get(kind) || 0) + 1;
    kindCounts.set(kind, ordinal);
    const kindLabel = regLabels[kind] || kind;
    const tagLabel = `p.${activePage} ${kindLabel} #${ordinal}`;
    const preview = String(blk.text_preview || "").trim().slice(0, 40);
    const it = {
      group: blockGroupLabel,
      tag: {
        kind: "block",
        key: `block:${blk.id}`,
        pageNum: activePage,
        blockId: blk.id,
        blockKind: kind,
        ordinal,
        label: tagLabel,
      },
      sub: preview,
      meta: blk.render_mode === "image" ? (state.lang === "ko" ? "이미지" : "img") : "",
      searchExtra: `${kind} ${kindLabel} ${preview} ${blk.id}`,
    };
    if (matches(it)) blockOut.push(it);
  }

  // P2-2: Rank exact page-number matches ahead of scope ("@2" -> "@페이지 2", not "@전체 문서")
  if (queriedPageNum != null) {
    pageOut.sort((a, b) => {
      const ae = a.tag.pageNum === queriedPageNum ? 0 : 1;
      const be = b.tag.pageNum === queriedPageNum ? 0 : 1;
      return ae - be || a.tag.pageNum - b.tag.pageNum;
    });
    return [...pageOut, ...scopeOut, ...blockOut];
  }
  return [...scopeOut, ...pageOut, ...blockOut];
}

function renderMentionMenu() {
  const menu = $("chatMentionMenu");
  const triggerBtn = $("chatMentionBtn");
  if (!menu) return;
  if (!state.mentionOpen) {
    menu.hidden = true;
    menu.innerHTML = "";
    if (triggerBtn) triggerBtn.setAttribute("aria-expanded", "false");
    return;
  }

  const query = state.mentionRange?.query ?? "";
  const items = buildMentionItems(query);
  state.mentionItems = items;
  if (state.mentionIndex >= items.length) state.mentionIndex = Math.max(0, items.length - 1);

  menu.innerHTML = "";
  if (items.length === 0) {
    const empty = document.createElement("div");
    empty.className = "chat-mention-empty";
    empty.textContent = t("chatMentionEmpty");
    menu.appendChild(empty);
  } else {
    let lastGroup = null;
    items.forEach((it, idx) => {
      if (it.group !== lastGroup) {
        lastGroup = it.group;
        const gLabel = document.createElement("div");
        gLabel.className = "chat-mention-group-label";
        gLabel.textContent = it.group;
        menu.appendChild(gLabel);
      }
      const btn = document.createElement("button");
      btn.type = "button";
      btn.role = "option";
      const isActive = idx === state.mentionIndex;
      btn.className = `chat-mention-item ${isActive ? "is-active" : ""}`;
      btn.setAttribute("aria-selected", String(isActive));
      btn.dataset.mentionIdx = String(idx);

      const main = document.createElement("span");
      main.className = "chat-mention-item-main";
      const lbl = document.createElement("span");
      lbl.className = "chat-mention-item-label";
      lbl.textContent = `@${it.displayLabel || it.tag.label}`;
      main.appendChild(lbl);
      if (it.sub) {
        const sub = document.createElement("span");
        sub.className = "chat-mention-item-sub";
        sub.textContent = it.sub;
        main.appendChild(sub);
      }
      btn.appendChild(main);

      if (it.meta) {
        const meta = document.createElement("span");
        meta.className = "chat-mention-item-meta mono";
        meta.textContent = it.meta;
        btn.appendChild(meta);
      }

      btn.addEventListener("mousedown", (e) => {
        // Keep textarea focus so selection doesn't blur before inserting
        e.preventDefault();
      });
      btn.addEventListener("click", () => selectMentionItem(idx));
      menu.appendChild(btn);
    });
  }

  menu.hidden = false;
  if (triggerBtn) triggerBtn.setAttribute("aria-expanded", "true");
  const activeEl = menu.querySelector(".chat-mention-item.is-active");
  if (activeEl) activeEl.scrollIntoView({ block: "nearest" });
}

function openMentionMenu(range) {
  state.mentionOpen = true;
  state.mentionRange = range;
  state.mentionIndex = 0;
  renderMentionMenu();
  const pageNum = getActiveMentionPageNum();
  if (state.activeJobId && pageNum > 0) {
    ensurePageBlocksLoaded(state.activeJobId, pageNum).then((blocks) => {
      if (state.mentionOpen && blocks.length > 0) renderMentionMenu();
    });
  }
}

function closeMentionMenu() {
  state.mentionOpen = false;
  state.mentionItems = [];
  state.mentionIndex = 0;
  state.mentionRange = null;
  state.mentionBtnInsert = null;
  const menu = $("chatMentionMenu");
  const triggerBtn = $("chatMentionBtn");
  if (menu) {
    menu.hidden = true;
    menu.innerHTML = "";
  }
  if (triggerBtn) triggerBtn.setAttribute("aria-expanded", "false");
}

function detectMentionTrigger() {
  const input = $("chatInput");
  if (!input || input.disabled) {
    if (state.mentionOpen) closeMentionMenu();
    return;
  }
  const caret = input.selectionStart ?? input.value.length;
  const before = input.value.slice(0, caret);
  const match = before.match(/(^|\s)@([^\s@]*)$/);
  if (!match) {
    if (state.mentionOpen) closeMentionMenu();
    return;
  }
  const start = match.index + match[1].length;
  const query = match[2];
  const prevQuery = state.mentionRange?.query;
  const wasOpen = state.mentionOpen;
  state.mentionRange = { start, end: caret, query };
  if (!wasOpen) {
    openMentionMenu(state.mentionRange);
  } else {
    if (prevQuery !== query) state.mentionIndex = 0;
    renderMentionMenu();
  }
}

function selectMentionItem(idx) {
  const item = state.mentionItems[idx];
  const input = $("chatInput");
  if (!item || !input) return;

  const range = state.mentionRange;
  if (range) {
    const before = input.value.slice(0, range.start);
    const rawAfter = input.value.slice(range.end);
    const after = (before === "" || /\s$/.test(before)) ? rawAfter.replace(/^\s+/, "") : rawAfter;
    input.value = `${before}${after}`;
    const pos = before.length;
    input.setSelectionRange(pos, pos);
  }

  addChatContextTag(item.tag);
  closeMentionMenu();
  saveActiveChatDraft();
  autoResizeChatInput();
  updateChatSendEnabled();
  updateChatCharCount();
  input.focus();
}

function moveMentionIndex(delta) {
  const len = state.mentionItems.length;
  if (len === 0) return;
  state.mentionIndex = (state.mentionIndex + delta + len) % len;
  renderMentionMenu();
}

function triggerMentionFromButton() {
  const input = $("chatInput");
  if (!input || input.disabled) return;
  if (state.mentionOpen) {
    const ins = state.mentionBtnInsert;
    closeMentionMenu();
    // P2-15: Strip the auto-inserted lone "@" when toggling #chatMentionBtn closed
    if (
      ins &&
      input.value.slice(ins.start, ins.end) === ins.text &&
      (!state.mentionRange || !state.mentionRange.query) &&
      (ins.end === input.value.length || /\s/.test(input.value[ins.end]))
    ) {
      input.value = `${input.value.slice(0, ins.start)}${input.value.slice(ins.end)}`;
      input.setSelectionRange(ins.start, ins.start);
      saveActiveChatDraft();
      autoResizeChatInput();
      updateChatSendEnabled();
      updateChatCharCount();
    }
    input.focus();
    return;
  }
  const start = input.selectionStart ?? input.value.length;
  const end = input.selectionEnd ?? start;
  const before = input.value.slice(0, start);
  const after = input.value.slice(end);
  const needsSpace = before.length > 0 && !/\s$/.test(before);
  const insert = needsSpace ? " @" : "@";
  input.value = `${before}${insert}${after}`;
  const caret = before.length + insert.length;
  input.focus();
  input.setSelectionRange(caret, caret);
  saveActiveChatDraft();
  autoResizeChatInput();
  updateChatSendEnabled();
  updateChatCharCount();
  detectMentionTrigger();
  state.mentionBtnInsert = { start, end: caret, text: insert };
}

function parsePageFromBlockId(blockId) {
  const m = String(blockId || "").match(/^p0*(\d+)_/i);
  if (m) return Number(m[1]);
  return null;
}

function synthesizeTagsFromMessage(msg) {
  if (Array.isArray(msg?.tags) && msg.tags.length > 0) {
    return msg.tags.map((tItem) => formatTagLabel(tItem) || tItem.label).filter(Boolean);
  }
  const sc = msg?.scope;
  if (!sc || sc.mode === "document") return [];
  if (sc.mode === "page" && sc.page_number) {
    return [t("chatPageLabel")(sc.page_number)];
  }
  if (sc.mode === "block") {
    const out = [];
    if (Array.isArray(sc.block_ids) && sc.block_ids.length > 0) {
      // P1-1(b) / P1-4: Parse actual page number from each block_id instead of using scope.page_number for all
      const countsByPage = new Map();
      for (const bid of sc.block_ids) {
        const pNum = parsePageFromBlockId(bid) || sc.page_number || 0;
        countsByPage.set(pNum, (countsByPage.get(pNum) || 0) + 1);
      }
      const sortedPages = Array.from(countsByPage.keys()).sort((a, b) => a - b);
      for (const pNum of sortedPages) {
        const cnt = countsByPage.get(pNum);
        if (pNum > 0) {
          out.push(cnt > 1 ? `p.${pNum} · ${cnt}` : `p.${pNum} · ${t("chatScopeBlock")}`);
        } else {
          out.push(cnt > 1 ? `${t("chatScopeBlock")} · ${cnt}` : t("chatScopeBlock"));
        }
      }
    } else if (sc.selected_text) {
      const snip = sc.selected_text.slice(0, 18);
      out.push(sc.page_number ? `p.${sc.page_number} "${snip}"` : `"${snip}"`);
    }
    return out;
  }
  return [];
}

async function copyTextToClipboard(text) {
  const val = String(text ?? "");
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(val);
      return true;
    } catch { /* fallback below */ }
  }
  try {
    const ta = document.createElement("textarea");
    ta.value = val;
    ta.setAttribute("readonly", "");
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    ta.remove();
    return ok;
  } catch {
    return false;
  }
}

function renderChatPanel() {
  const snap = state.jobs.get(state.activeJobId);
  const cs = getChatState(state.activeJobId);

  const hint = $("chatJobHint");
  if (hint) hint.textContent = snap?.filename || "";

  renderChatContextTags();
  updateChatPickButton();

  const stream = $("chatMessages");
  if (stream) {
    stream.innerHTML = "";
    const visibleMessages = cs.messages.filter((m) => m && m.role !== "system");
    if (visibleMessages.length === 0 && !cs.sending) {
      const empty = document.createElement("div");
      empty.className = "chat-empty";
      empty.innerHTML = `
        <p class="chat-empty-title">${escapeHtml(t("chatEmptyTitle"))}</p>
        <p class="chat-empty-sub">${escapeHtml(t("chatEmptySub"))}</p>
      `;
      const chips = document.createElement("div");
      chips.className = "chat-suggest-chips";
      const suggestions = CHAT_QUICK_SUGGESTIONS[state.lang] || CHAT_QUICK_SUGGESTIONS.en;
      for (const sText of suggestions) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "chat-suggest-chip";
        btn.textContent = sText;
        btn.disabled = !cs.editable;
        btn.addEventListener("click", () => {
          $("chatInput").value = sText;
          autoResizeChatInput();
          updateChatSendEnabled();
          sendChatMessage();
        });
        chips.appendChild(btn);
      }
      empty.appendChild(chips);
      stream.appendChild(empty);
    } else {
      const revertedSet = cs.revertedMsgIds instanceof Set ? cs.revertedMsgIds : new Set();

      // Determine the latest non-reverted undoable assistant turn (respecting server-persisted msg.reverted)
      let latestUndoableIdx = -1;
      if (cs.canUndo && cs.undoDepth > 0) {
        for (let i = cs.messages.length - 1; i >= 0; i--) {
          const m = cs.messages[i];
          if (!m || m.role !== "assistant") continue;
          const mKey = getChatMsgKey(m, i);
          if (m.reverted === true || revertedSet.has(mKey)) continue;
          const hasChanges = Array.isArray(m.changes) && m.changes.length > 0;
          if (m.undo_seq != null || hasChanges) {
            latestUndoableIdx = i;
            break;
          }
        }
        if (latestUndoableIdx === -1) {
          for (let i = cs.messages.length - 1; i >= 0; i--) {
            const m = cs.messages[i];
            if (!m || m.role !== "assistant") continue;
            if (m.reverted === true || revertedSet.has(getChatMsgKey(m, i))) continue;
            latestUndoableIdx = i;
            break;
          }
        }
      }

      cs.messages.forEach((msg, idx) => {
        if (!msg || msg.role === "system") return;
        const role = msg.role === "user" ? "user" : "assistant";
        const msgKey = getChatMsgKey(msg, idx);
        const textContent = msg.content || msg.text || "";
        const wrap = document.createElement("div");
        wrap.className = `chat-msg is-${role}`;

        if (role === "user") {
          const bubble = document.createElement("div");
          bubble.className = "chat-bubble-user";
          const tagLabels = synthesizeTagsFromMessage(msg);
          if (tagLabels.length > 0) {
            const tagsRow = document.createElement("div");
            tagsRow.className = "chat-msg-tags";
            for (const tLbl of tagLabels) {
              const pill = document.createElement("span");
              pill.className = "chat-msg-tag";
              pill.textContent = `@${tLbl}`;
              tagsRow.appendChild(pill);
            }
            bubble.appendChild(tagsRow);
          }
          const txtNode = document.createElement("span");
          txtNode.textContent = textContent;
          bubble.appendChild(txtNode);
          wrap.appendChild(bubble);
        } else {
          const prose = document.createElement("div");
          prose.className = "chat-prose";
          prose.textContent = textContent;
          wrap.appendChild(prose);

          const changes = Array.isArray(msg.changes)
            ? msg.changes
            : Array.isArray(msg.applied_changes)
              ? msg.applied_changes
              : [];
          if (changes.length > 0) {
            const pills = document.createElement("div");
            pills.className = "chat-change-pills";
            for (const ch of changes) {
              const p = document.createElement("span");
              p.className = "chat-change-pill";
              p.textContent = formatAppliedChangePill(ch);
              pills.appendChild(p);
            }
            wrap.appendChild(pills);
          }

          // Footer Action Bar directly under every assistant message
          const acts = document.createElement("div");
          acts.className = "chat-msg-actions";

          const copyBtn = document.createElement("button");
          copyBtn.type = "button";
          copyBtn.className = "chat-action-btn";
          copyBtn.setAttribute("aria-label", t("chatCopyBtn"));
          copyBtn.innerHTML = `<svg viewBox="0 0 16 16" width="12.5" height="12.5" fill="none" aria-hidden="true"><rect x="5.2" y="5.2" width="7.6" height="8.2" rx="1.6" stroke="currentColor" stroke-width="1.35"/><path d="M10.8 5.2V4a1.6 1.6 0 0 0-1.6-1.6H4.8A1.6 1.6 0 0 0 3.2 4v6.2a1.6 1.6 0 0 0 1.6 1.6h.4" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/></svg><span>${escapeHtml(t("chatCopyBtn"))}</span>`;
          copyBtn.addEventListener("click", async () => {
            const ok = await copyTextToClipboard(textContent);
            if (!ok) return;
            const span = copyBtn.querySelector("span");
            if (span) span.textContent = t("chatCopied");
            setTimeout(() => {
              if (copyBtn.isConnected && span) span.textContent = t("chatCopyBtn");
            }, 1500);
          });
          acts.appendChild(copyBtn);

          const isReverted = msg.reverted === true || revertedSet.has(msgKey);
          if (isReverted) {
            const revLabel = document.createElement("span");
            revLabel.className = "chat-reverted-label";
            revLabel.textContent = `↩ ${t("chatRevertedBadge")}`;
            acts.appendChild(revLabel);
          } else if (idx === latestUndoableIdx && cs.canUndo && cs.undoDepth > 0) {
            const undoBtn = document.createElement("button");
            undoBtn.type = "button";
            undoBtn.className = "chat-action-btn";
            undoBtn.disabled = cs.sending;
            undoBtn.textContent = `↩ ${t("chatUndoBtn")}`;
            undoBtn.addEventListener("click", () => undoChatTurn(msgKey));
            acts.appendChild(undoBtn);
          }

          const msgCost = Number(msg.cost_usd || 0);
          if (msgCost > 0) {
            const costEl = document.createElement("span");
            costEl.className = "chat-msg-cost mono";
            costEl.textContent = `$${msgCost.toFixed(4)}`;
            acts.appendChild(costEl);
          }

          wrap.appendChild(acts);
        }

        stream.appendChild(wrap);
      });
    }

    if (cs.sending) {
      const typing = document.createElement("div");
      typing.className = "chat-typing";
      typing.innerHTML = `<span class="chat-dots" aria-hidden="true"><i></i><i></i><i></i></span><span>${escapeHtml(t("chatApplying"))}</span>`;
      stream.appendChild(typing);
    }

    stream.scrollTop = stream.scrollHeight;
  }

  const banner = $("chatComposerBanner");
  if (banner) {
    const isJobPreparing =
      snap?.status === "queued" ||
      snap?.status === "running" ||
      snap?.status === "paused" ||
      cs.editMode === "pending";
    if (!cs.editable) {
      banner.hidden = false;
      banner.className = "chat-composer-banner";
      banner.textContent = isJobPreparing ? t("chatPreparing") : t("chatNotEditable");
    } else if (cs.errorText) {
      banner.hidden = false;
      banner.className = "chat-composer-banner is-error";
      banner.textContent = cs.errorText;
    } else {
      banner.hidden = true;
      banner.textContent = "";
    }
  }

  const input = $("chatInput");
  if (input) {
    input.placeholder = t("chatPlaceholder");
    input.disabled = !cs.editable || cs.sending;
  }

  const mentionBtn = $("chatMentionBtn");
  if (mentionBtn) mentionBtn.disabled = !cs.editable || cs.sending;
  const pickBtn = $("chatPickToggleBtn");
  if (pickBtn) pickBtn.disabled = !cs.editable || cs.sending;

  const statusMeta = $("chatStatusMeta");
  if (statusMeta) {
    statusMeta.textContent = formatEditModeLabel(cs.editMode);
  }

  updateChatCharCount();
  updateChatSendEnabled();
}

function formatEditModeLabel(mode) {
  const key = String(mode || "").trim();
  if (!key) return "";
  const map = t("chatEditModes") || {};
  return map[key] || "";
}

function formatAppliedChangePill(ch) {
  if (typeof ch === "string") return ch;
  if (ch?.summary) return ch.summary;
  if (ch?.description) return ch.description;
  if (ch?.kind && ch?.count != null) return `${ch.kind} ×${ch.count}`;
  if (ch?.kind) return String(ch.kind);
  return state.lang === "ko" ? "EPUB 갱신됨" : "EPUB updated";
}

function updateChatSendEnabled() {
  const input = $("chatInput");
  const btn = $("chatSendBtn");
  const cs = getChatState(state.activeJobId);
  if (!input || !btn) return;
  btn.disabled = !cs.editable || cs.sending || !input.value.trim();
}

function autoResizeChatInput() {
  const el = $("chatInput");
  if (!el) return;
  el.style.height = "auto";
  el.style.height = `${Math.min(160, Math.max(44, el.scrollHeight))}px`;
}

function updateChatCharCount() {
  const input = $("chatInput");
  const counter = $("chatCharCount");
  if (!input || !counter) return;
  const len = input.value.length;
  if (len > 1800) {
    counter.hidden = false;
    counter.textContent = `${len}/2000`;
    counter.classList.toggle("is-limit", len >= 2000);
  } else {
    counter.hidden = true;
  }
}

function formatChatError(err) {
  return formatApiError(err);
}

async function resolveScopeAndPromptFromTags(jobId, tags, rawMessage) {
  const blockTags = tags.filter((tItem) => tItem.kind === "block");
  const pageTags = tags.filter((tItem) => tItem.kind === "page" && tItem.pageNum > 0);
  const uniquePageNums = Array.from(new Set(pageTags.map((tItem) => Number(tItem.pageNum)))).sort((a, b) => a - b);

  // Case 1: Mixed block + page tags, OR multiple page tags
  if ((blockTags.length > 0 && uniquePageNums.length > 0) || uniquePageNums.length > 1) {
    const blockIdSet = new Set(blockTags.map((tItem) => tItem.blockId).filter(Boolean));
    const missingPages = [];
    for (const pNum of uniquePageNums) {
      const blocks = await ensurePageBlocksLoaded(jobId, pNum);
      if (Array.isArray(blocks) && blocks.length > 0) {
        for (const blk of blocks) {
          if (blk?.id) blockIdSet.add(blk.id);
        }
      } else {
        missingPages.push(pNum);
      }
    }

    if (missingPages.length === 0 && blockIdSet.size > 0) {
      const blockIds = Array.from(blockIdSet);
      const distinctPages = new Set();
      for (const bid of blockIds) {
        const parsed = parsePageFromBlockId(bid);
        if (parsed) distinctPages.add(parsed);
      }
      for (const tItem of blockTags) {
        if (tItem.pageNum) distinctPages.add(Number(tItem.pageNum));
      }
      const scope = { mode: "block", block_ids: blockIds };
      if (distinctPages.size === 1) scope.page_number = Array.from(distinctPages)[0];
      const selText = blockTags.find((tItem) => tItem.selectedText)?.selectedText;
      if (selText) scope.selected_text = selText;
      return { scope, messageToSend: rawMessage };
    }

    // Fallback when page blocks are unavailable: send document scope with explicit page context prefix
    const allPages = new Set(uniquePageNums);
    for (const tItem of blockTags) {
      if (tItem.pageNum) allPages.add(Number(tItem.pageNum));
    }
    const pageList = Array.from(allPages).sort((a, b) => a - b).join(", ");
    const prefix = pageList ? `[p.${pageList}] ` : "";
    return { scope: { mode: "document" }, messageToSend: `${prefix}${rawMessage}` };
  }

  // Case 2: Block tag(s) only (keep ALL block_ids; omit page_number if spanning multiple pages)
  if (blockTags.length > 0) {
    const blockIds = Array.from(new Set(blockTags.map((tItem) => tItem.blockId).filter(Boolean)));
    const scope = { mode: "block", block_ids: blockIds };
    const distinctPages = new Set();
    for (const tItem of blockTags) {
      const pNum = tItem.pageNum || parsePageFromBlockId(tItem.blockId);
      if (pNum) distinctPages.add(Number(pNum));
    }
    if (distinctPages.size === 1) {
      scope.page_number = Array.from(distinctPages)[0];
    } else if (distinctPages.size === 0 && state.spotlightPage > 0) {
      scope.page_number = state.spotlightPage;
    }
    const selText = blockTags.find((tItem) => tItem.selectedText)?.selectedText;
    if (selText) scope.selected_text = selText;
    return { scope, messageToSend: rawMessage };
  }

  // Case 3: Single page tag
  if (uniquePageNums.length === 1) {
    return { scope: { mode: "page", page_number: uniquePageNums[0] }, messageToSend: rawMessage };
  }

  return { scope: { mode: "document" }, messageToSend: rawMessage };
}

async function sendChatMessage() {
  // P2-3: Never send edits behind an open rule promotion modal
  if (!$("promoteBackdrop").hidden) return;
  const jobId = state.activeJobId;
  if (!jobId) return;
  const input = $("chatInput");
  const message = input.value.trim();
  if (!message) return;
  if (message.length > 2000) {
    toast(t("errMsgTooLong"), "error");
    return;
  }

  const cs = getChatState(jobId);
  if (!cs.editable || cs.sending) return;

  closeMentionMenu();
  const usedTags = cs.contextTags.map((tItem) => ({ ...tItem }));
  const savedInput = input.value;
  const jobName = state.jobs.get(jobId)?.filename || jobId;

  input.value = "";
  cs.draftText = "";
  cs.contextTags = [];
  syncIframeChatHighlight();
  autoResizeChatInput();
  updateChatCharCount();
  cs.errorText = "";
  cs.sending = true;
  const optimisticUser = {
    role: "user",
    content: message,
    scope: { mode: "document" },
    tags: usedTags,
    _optimistic: true,
  };
  cs.messages.push(optimisticUser);
  renderChatPanel();

  try {
    const { scope, messageToSend } = await resolveScopeAndPromptFromTags(jobId, usedTags, message);
    optimisticUser.scope = scope;

    const res = await apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/chat`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        message: messageToSend,
        scope,
        active_global_rules: state.globalRules.filter((r) => r && r.enabled !== false),
      }),
    });

    const assistantMsg = res?.assistant_message
      ? {
          ...res.assistant_message,
          changes: Array.isArray(res.changes) ? res.changes : res.assistant_message.changes || [],
        }
      : {
          role: "assistant",
          content: t("chatUpdatedToast"),
          changes: Array.isArray(res?.changes) ? res.changes : [],
          cost_usd: Number(res?.cost_usd || 0),
        };
    optimisticUser._optimistic = false;
    // P2-1: Dedupe assistant reply when switching A -> B -> A while POST response is in transit
    // and loadChatSession already fetched the persisted assistant message from the server.
    const existingIdx = (() => {
      if (assistantMsg.id) {
        const byId = cs.messages.findIndex(
          (m) => m && m.id && String(m.id) === String(assistantMsg.id),
        );
        if (byId >= 0) return byId;
      }
      if (assistantMsg.turn_id) {
        const byTurn = cs.messages.findIndex(
          (m) =>
            m &&
            m.role === "assistant" &&
            m.turn_id &&
            String(m.turn_id) === String(assistantMsg.turn_id),
        );
        if (byTurn >= 0) return byTurn;
      }
      const last = cs.messages[cs.messages.length - 1];
      if (
        last &&
        last.role === "assistant" &&
        String(last.content ?? last.text ?? "") ===
          String(assistantMsg.content ?? assistantMsg.text ?? "") &&
        (last.undo_seq ?? null) === (assistantMsg.undo_seq ?? null)
      ) {
        return cs.messages.length - 1;
      }
      return -1;
    })();
    if (existingIdx >= 0) {
      cs.messages[existingIdx] = { ...cs.messages[existingIdx], ...assistantMsg };
    } else {
      cs.messages.push(assistantMsg);
    }
    cs.undoDepth = Number(res?.undo_depth ?? cs.undoDepth + 1);
    cs.canUndo = Boolean(res?.can_undo ?? cs.undoDepth > 0);
    if (res?.total_cost_usd != null) cs.totalCostUsd = Number(res.total_cost_usd);
    cs.blocksCache.clear();

    if (state.activeJobId === jobId) {
      if (res?.preview) {
        await refreshEpubPreviewAfterEdit(jobId, res.preview, res.changes);
      }
      if (state.activeJobId === jobId) {
        toast(t("chatUpdatedToast"), "ok");
        if (res?.suggested_rule) {
          openPromoteModal(res.suggested_rule, jobId);
        }
      } else {
        cs.needsPreviewRefresh = true;
        toast(t("chatEditDoneBg")(jobName), "ok");
      }
    } else {
      // P1-2: Finished in background while user switched documents — never clobber active doc!
      cs.needsPreviewRefresh = true;
      toast(t("chatEditDoneBg")(jobName), "ok");
    }
  } catch (err) {
    // Roll back optimistic user bubble and restore typed text + tags into the ORIGINAL job's state.
    const idx = cs.messages.lastIndexOf(optimisticUser);
    if (idx >= 0) cs.messages.splice(idx, 1);
    const msg = formatChatError(err);
    cs.errorText = msg;
    if (!cs.draftText) cs.draftText = savedInput;
    if (cs.contextTags.length === 0) cs.contextTags = usedTags;
    if (state.activeJobId === jobId) {
      input.value = cs.draftText;
      syncIframeChatHighlight();
      autoResizeChatInput();
      updateChatCharCount();
      toast(msg, "error");
    } else {
      toast(t("chatEditErrBg")(jobName, msg), "error");
    }
  } finally {
    cs.sending = false;
    if (state.activeJobId === jobId) {
      renderChatPanel();
      if (!input.disabled && !isMobileChatLayout() && $("promoteBackdrop").hidden) {
        input.focus();
      }
    }
  }
}

async function undoChatTurn(msgKey) {
  const jobId = state.activeJobId;
  if (!jobId) return;
  const cs = getChatState(jobId);
  if (!cs.canUndo || cs.sending) return;
  const jobName = state.jobs.get(jobId)?.filename || jobId;

  cs.sending = true;
  cs.errorText = "";
  renderChatPanel();
  try {
    const res = await apiFetch(`/api/jobs/${encodeURIComponent(jobId)}/chat/undo`, {
      method: "POST",
    });
    const nextDepth = Number(res?.undo_depth ?? Math.max(0, cs.undoDepth - 1));
    cs.undoDepth = Number.isFinite(nextDepth) ? Math.max(0, nextDepth) : 0;
    cs.canUndo = Boolean(res?.can_undo ?? cs.undoDepth > 0) && cs.undoDepth > 0;
    if (!(cs.revertedMsgIds instanceof Set)) cs.revertedMsgIds = new Set();
    if (msgKey) {
      cs.revertedMsgIds.add(msgKey);
      cs.messages.forEach((m, i) => {
        if (getChatMsgKey(m, i) === msgKey) m.reverted = true;
      });
    }
    cs.blocksCache.clear();

    if (state.activeJobId === jobId) {
      if (res?.preview) {
        await refreshEpubPreviewAfterEdit(jobId, res.preview, null);
      }
      await loadChatSession(jobId, { force: true });
      if (state.activeJobId === jobId) {
        toast(t("chatRevertedToast"), "ok");
      }
    } else {
      cs.needsPreviewRefresh = true;
      await loadChatSession(jobId, { force: true });
      toast(t("chatUndoDoneBg")(jobName), "ok");
    }
  } catch (err) {
    const msg = formatChatError(err);
    cs.errorText = msg;
    if (state.activeJobId === jobId) {
      toast(msg, "error");
    } else {
      toast(t("chatUndoErrBg")(jobName, msg), "error");
    }
  } finally {
    cs.sending = false;
    if (state.activeJobId === jobId) renderChatPanel();
  }
}

async function refreshEpubPreviewAfterEdit(jobId, preview, changes = null) {
  if (!jobId || state.activeJobId !== jobId) return;

  const hasChapterObjects =
    Array.isArray(preview?.chapters) &&
    preview.chapters.length > 0 &&
    typeof preview.chapters[0] === "object" &&
    preview.chapters[0] !== null &&
    "id" in preview.chapters[0];
  if (hasChapterObjects) {
    state.chapters = preview.chapters;
    renderChapterSelect();
  } else {
    await refreshChapters(jobId);
  }
  if (state.activeJobId !== jobId) return;

  // Update job snapshot & download size info cleanly
  try {
    const fresh = await apiFetch(`/api/jobs/${encodeURIComponent(jobId)}`);
    if (fresh?.job_id) {
      state.jobs.set(jobId, fresh);
      if (state.activeJobId === jobId) {
        updateDownloadButton();
        updateJobControls();
      }
    }
  } catch { /* ignore */ }
  if (state.activeJobId !== jobId) return;

  if (preview?.epub_size_bytes != null) {
    const kb = (Number(preview.epub_size_bytes) / 1024).toFixed(1);
    const dlBtn = $("downloadEpubBtn");
    if (dlBtn) dlBtn.title = `${kb} KB`;
  }

  // Clear stale block cache so subsequent block listings reflect new structure.
  const cs = getChatState(jobId);
  cs.blocksCache.clear();

  const updatedIds = Array.isArray(preview?.updated_chapter_ids) ? preview.updated_chapter_ids : [];
  const updatedPages = Array.isArray(preview?.updated_pages) ? preview.updated_pages : [];
  const isStyleOnly =
    (updatedIds.length === 0 && updatedPages.length === 0) ||
    (Array.isArray(changes) &&
      changes.length > 0 &&
      changes.every((c) => c?.op === "update_style_overrides"));

  // P2-11: Style-only edits refresh CSS in-place WITHOUT jumping chapter or scroll position.
  if (isStyleOnly) {
    await refreshEpubCss(jobId);
    return;
  }

  // Preserve scroll position in #readerIframe while refreshing content in-place.
  const iframe = $("readerIframe");
  const doc = iframe?.contentDocument;
  const prevScroll = doc?.documentElement?.scrollTop || doc?.body?.scrollTop || 0;

  // Patch live stream chunks directly if backend sent updated_pages.
  if (state.selectedChapter === "__live__" && updatedPages.length > 0) {
    for (const up of updatedPages) {
      if (!up?.page_num) continue;
      const p = getOrCreatePage(up.page_num);
      if (typeof up.html_fragment === "string") {
        p.htmlFragment = up.html_fragment;
        appendLiveFragment(p, false);
      }
    }
    await refreshEpubCss(jobId);
    if (state.activeJobId !== jobId) return;
    if (doc?.documentElement) doc.documentElement.scrollTop = prevScroll;
    syncIframePickState();
    syncIframeChatHighlight();
    return;
  }

  // When viewing a specific chapter, refetch HTML and swap body in-place without srcdoc blink.
  const targetChapterId = state.selectedChapter !== "__live__"
    ? state.selectedChapter
    : (updatedIds[0] || state.chapters[0]?.id || null);

  if (state.selectedChapter !== "__live__" && targetChapterId) {
    try {
      const html = await apiFetch(
        `/api/jobs/${encodeURIComponent(jobId)}/chapters/${encodeURIComponent(targetChapterId)}/html`,
      );
      if (state.activeJobId !== jobId) return;
      if (doc?.body && !iframe.hidden) {
        const parsed = new DOMParser().parseFromString(html, "text/html");
        syncRootAttributes(doc, parsed);
        doc.body.innerHTML = parsed.body.innerHTML;
        const incomingStyle = parsed.head?.querySelector("style");
        if (incomingStyle) {
          injectEpubCssIntoIframe(iframe, incomingStyle.textContent);
        }
        applyReaderTheme();
        injectChatPickHooks(iframe);
        syncIframeChatHighlight();
        await refreshEpubCss(jobId);
        if (state.activeJobId !== jobId) return;
        requestAnimationFrame(() => {
          if (doc.documentElement) doc.documentElement.scrollTop = prevScroll;
          if (doc.body) doc.body.scrollTop = prevScroll;
        });
      } else {
        iframe.srcdoc = html;
        iframe.addEventListener("load", () => {
          if (state.activeJobId !== jobId) return;
          applyReaderTheme();
          injectChatPickHooks(iframe);
          syncIframeChatHighlight();
          refreshEpubCss(jobId);
          const d = iframe.contentDocument;
          if (d?.documentElement) d.documentElement.scrollTop = prevScroll;
          if (d?.body) d.body.scrollTop = prevScroll;
        }, { once: true });
      }
    } catch { /* ignore */ }
  } else if (state.selectedChapter === "__live__" && state.chapters.length > 0 && updatedIds.length > 0) {
    // Switch cleanly into the updated chapter so user immediately sees exact post-edit EPUB HTML.
    state.selectedChapter = updatedIds[0];
    renderChapterSelect();
    try {
      const html = await apiFetch(
        `/api/jobs/${encodeURIComponent(jobId)}/chapters/${encodeURIComponent(state.selectedChapter)}/html`,
      );
      if (state.activeJobId !== jobId) return;
      $("readerEmptyState").hidden = true;
      iframe.hidden = false;
      state.iframeDocReady = false;
      iframe.srcdoc = html;
      iframe.addEventListener("load", () => {
        if (state.activeJobId !== jobId) return;
        applyReaderTheme();
        injectChatPickHooks(iframe);
        syncIframeChatHighlight();
        refreshEpubCss(jobId);
        const d = iframe.contentDocument;
        if (d?.documentElement) d.documentElement.scrollTop = prevScroll;
        if (d?.body) d.body.scrollTop = prevScroll;
      }, { once: true });
    } catch { /* ignore */ }
  } else {
    await refreshEpubCss(jobId);
  }
}

function inferChatBlockKind(el) {
  if (!el) return "paragraph";
  const explicit = el.getAttribute?.("data-kind");
  if (explicit) return String(explicit).toLowerCase();
  const tagName = (el.tagName || "").toLowerCase();
  const cls = el.classList;
  if (
    el.matches?.("table, .table-wrap") ||
    cls?.contains("table-fallback-text") ||
    !!el.querySelector?.("table")
  ) {
    return "table";
  }
  if (tagName === "figure" || tagName === "img" || cls?.contains("figure")) {
    return "figure";
  }
  if (
    tagName === "pre" ||
    tagName === "code" ||
    cls?.contains("code-block") ||
    (tagName === "div" && !!el.querySelector?.(":scope > pre"))
  ) {
    return "code";
  }
  if (
    tagName === "math" ||
    cls?.contains("equation") ||
    cls?.contains("eq-wrap") ||
    el.matches?.(".equation, .eq-wrap, math")
  ) {
    return "equation";
  }
  if (tagName === "ul" || tagName === "ol") return "list";
  if (tagName === "blockquote") return "blockquote";
  if (
    (tagName === "aside" && cls?.contains("callout")) ||
    cls?.contains("callout")
  ) {
    return "callout";
  }
  if (
    el.getAttribute?.("epub:type") === "footnote" ||
    el.getAttribute?.("role") === "doc-footnote" ||
    cls?.contains("footnote")
  ) {
    return "footnote_def";
  }
  if (/^h[1-6]$/.test(tagName)) return "heading";
  return "paragraph";
}

function resolveChatBlockPage(el) {
  if (el) {
    const direct = el.getAttribute?.("data-page");
    if (direct && Number(direct) > 0) return Number(direct);
    const pagedAncestor = el.closest?.("[data-page]");
    const ancPage = pagedAncestor?.getAttribute?.("data-page");
    if (ancPage && Number(ancPage) > 0) return Number(ancPage);
    const chunk = el.closest?.("[data-chunk-page]");
    const chunkPage = chunk?.getAttribute?.("data-chunk-page");
    if (chunkPage && Number(chunkPage) > 0) return Number(chunkPage);
  }
  return state.spotlightPage || null;
}

// --- Click-to-Select & Text Selection inside #readerIframe ---
function injectChatPickHooks(iframe) {
  const doc = iframe?.contentDocument;
  if (!doc || !doc.head || !doc.body) return;

  if (!doc.getElementById("unspine-chat-pick-style")) {
    const style = doc.createElement("style");
    style.id = "unspine-chat-pick-style";
    style.textContent = `
      body.unspine-pick-active [data-block-id]:hover,
      body.unspine-pick-active [data-region-id]:hover {
        outline: 1.5px dashed var(--unspine-accent-ring, rgba(24, 24, 27, 0.42));
        outline-offset: 2px;
        border-radius: 4px;
        cursor: pointer;
      }
      .is-chat-selected {
        outline: 2px solid var(--unspine-accent, #18181B) !important;
        outline-offset: 3px;
        background: var(--unspine-accent-soft, rgba(24, 24, 27, 0.06)) !important;
        border-radius: 4px;
      }
    `;
    doc.head.appendChild(style);
  }

  if (!doc.body.dataset.unspineChatWired) {
    doc.body.dataset.unspineChatWired = "1";

    doc.addEventListener("click", (e) => {
      if (!state.chatOpen && !state.chatPickActive && !state.pickModeOnMobile) return;
      // Avoid toggling off a block right after the user dragged to select text inside it.
      let liveSel = "";
      try {
        liveSel = String(doc.getSelection?.()?.toString() || "").trim();
      } catch { /* ignore */ }
      if (liveSel.length >= 2) return;

      const target = e.target?.closest?.("[data-block-id], [data-region-id]");
      if (!target) return;
      const blockId = target.getAttribute("data-block-id") || target.getAttribute("data-region-id");
      if (!blockId) return;

      const pageNum = resolveChatBlockPage(target);
      const regLabels = t("regions") || {};
      const kind = inferChatBlockKind(target);
      const kindLabel = regLabels[kind] || kind;
      const sameKindNodes = Array.from(doc.querySelectorAll(`[data-block-id], [data-region-id]`)).filter(
        (n) => inferChatBlockKind(n) === kind && (!pageNum || resolveChatBlockPage(n) === pageNum),
      );
      const ordinal = Math.max(1, sameKindNodes.indexOf(target) + 1);
      const label = `${pageNum ? `p.${pageNum} ` : ""}${kindLabel} #${ordinal}`;

      addChatContextTag(
        {
          kind: "block",
          key: `block:${blockId}`,
          pageNum,
          blockId,
          blockKind: kind,
          ordinal,
          label,
        },
        { toggleIfExists: true },
      );

      if (state.chatPickActive) {
        state.chatPickActive = false;
        updateChatPickButton();
        document.body.classList.toggle("chat-pick-mode", state.chatOpen || state.pickModeOnMobile);
      }

      if (state.pickModeOnMobile) {
        state.pickModeOnMobile = false;
        setChatOpen(true);
      }
      e.stopPropagation();
    });

    doc.addEventListener("mouseup", () => {
      if (!state.chatOpen && !state.chatPickActive && !state.pickModeOnMobile) return;
      let selText = "";
      try {
        selText = String(doc.getSelection?.()?.toString() || "").trim().slice(0, 240);
      } catch { /* ignore */ }
      if (!selText || selText.length < 2) return;

      const anchor = doc.getSelection?.()?.anchorNode;
      const el = anchor?.nodeType === 1 ? anchor : anchor?.parentElement;
      const blockEl = el?.closest?.("[data-block-id], [data-region-id]");
      const blockId = blockEl?.getAttribute("data-block-id") || blockEl?.getAttribute("data-region-id") || null;
      const pageNum = resolveChatBlockPage(blockEl || el);
      const regLabels = t("regions") || {};
      const kind = blockEl ? inferChatBlockKind(blockEl) : "text";
      const kindLabel = regLabels[kind] || t("chatScopeBlock");
      const snippet = selText.slice(0, 18);
      const label = blockEl
        ? `${pageNum ? `p.${pageNum} ` : ""}${kindLabel} "${snippet}${selText.length > 18 ? "…" : ""}"`
        : `${pageNum ? `p.${pageNum} ` : ""}"${snippet}${selText.length > 18 ? "…" : ""}"`;

      addChatContextTag({
        kind: "block",
        key: blockId ? `block:${blockId}` : `text:${pageNum || 0}:${snippet}`,
        pageNum,
        blockId: blockId || undefined,
        blockKind: kind,
        label,
        selectedText: selText,
      });

      if (state.chatPickActive) {
        state.chatPickActive = false;
        updateChatPickButton();
        document.body.classList.toggle("chat-pick-mode", state.chatOpen || state.pickModeOnMobile);
      }
    });
  }

  syncIframePickState();
  syncIframeChatHighlight();
}

function syncIframePickState() {
  const doc = $("readerIframe")?.contentDocument;
  if (!doc?.body) return;
  doc.body.classList.toggle(
    "unspine-pick-active",
    state.chatOpen || state.chatPickActive || state.pickModeOnMobile,
  );
}

function syncIframeChatHighlight() {
  const doc = $("readerIframe")?.contentDocument;
  if (!doc) return;
  doc.querySelectorAll(".is-chat-selected").forEach((n) => n.classList.remove("is-chat-selected"));
  const blockIds = getActiveChatTags()
    .filter((tItem) => tItem.kind === "block" && tItem.blockId)
    .map((tItem) => tItem.blockId);
  for (const id of blockIds) {
    const escaped = CSS.escape(id);
    const el = doc.querySelector(`[data-block-id="${escaped}"], [data-region-id="${escaped}"]`);
    if (el) el.classList.add("is-chat-selected");
  }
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
      toast(formatApiError(err), "error");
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
      toast(formatApiError(err), "error");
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
    updateChatTriggers();
  });
  $("settingsCloseBtn").addEventListener("click", () => { $("settingsBackdrop").hidden = true; updateChatTriggers(); });
  $("settingsBackdrop").addEventListener("click", (e) => {
    if (e.target === $("settingsBackdrop")) { $("settingsBackdrop").hidden = true; updateChatTriggers(); }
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
  $("reportCloseBtn").addEventListener("click", () => { $("reportBackdrop").hidden = true; updateChatTriggers(); });
  $("reportBackdrop").addEventListener("click", (e) => {
    if (e.target === $("reportBackdrop")) { $("reportBackdrop").hidden = true; updateChatTriggers(); }
  });

  // Pre-Analysis Rules Bar
  $("docRuleInput").addEventListener("input", (e) => {
    state.docRuleText = e.target.value;
  });
  $("heroRulesViewBtn").addEventListener("click", openRulesDrawer);
  $("bypassGlobalRulesChk").addEventListener("change", (e) => {
    state.bypassGlobalRules = e.target.checked;
    renderHeroRulesBar();
  });

  // Global Rules Drawer
  $("rulesBtn").addEventListener("click", openRulesDrawer);
  $("settingsOpenRulesBtn").addEventListener("click", () => {
    $("settingsBackdrop").hidden = true;
    openRulesDrawer();
  });
  $("rulesCloseBtn").addEventListener("click", () => { closeRulesDrawer(); updateChatTriggers(); });
  $("rulesBackdrop").addEventListener("click", (e) => {
    if (e.target === $("rulesBackdrop")) { closeRulesDrawer(); updateChatTriggers(); }
  });
  $("ruleAddToggleBtn").addEventListener("click", () => {
    const form = $("ruleAddForm");
    form.hidden = !form.hidden;
    if (!form.hidden) {
      populateRuleCategorySelect($("ruleNewCategory"), "custom");
      $("ruleNewTitle").focus();
    }
  });
  $("ruleNewCancelBtn").addEventListener("click", () => {
    $("ruleAddForm").reset();
    $("ruleAddForm").hidden = true;
  });
  $("ruleAddForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    const title = $("ruleNewTitle").value.trim();
    const instruction = $("ruleNewInstruction").value.trim();
    const category = $("ruleNewCategory").value || "custom";
    if (!title || !instruction) return;
    const ok = await createGlobalRule({
      title,
      instruction,
      category,
      action: { type: "custom_prompt", prompt: instruction },
      enabled: true,
      source: "user",
    });
    if (ok) {
      $("ruleAddForm").reset();
      $("ruleAddForm").hidden = true;
      toast(t("rulesAddedToast"), "ok");
    }
  });

  // Global Rule Promotion Modal
  $("promoteCloseBtn").addEventListener("click", () => { closePromoteModal(); updateChatTriggers(); });
  $("promoteOnceBtn").addEventListener("click", () => { closePromoteModal(); updateChatTriggers(); });
  $("promoteBackdrop").addEventListener("click", (e) => {
    if (e.target === $("promoteBackdrop")) { closePromoteModal(); updateChatTriggers(); }
  });
  $("promoteSaveBtn").addEventListener("click", async () => {
    await confirmPromoteRule();
    updateChatTriggers();
  });

  // AI Edit Chat Panel
  $("chatToggleBtn").addEventListener("click", () => setChatOpen(!state.chatOpen));
  $("chatFab").addEventListener("click", () => setChatOpen(true));
  $("chatCloseBtn").addEventListener("click", () => setChatOpen(false));
  $("chatBackdrop").addEventListener("click", () => setChatOpen(false));
  $("chatMentionBtn").addEventListener("click", triggerMentionFromButton);
  $("chatPickToggleBtn").addEventListener("click", toggleChatPickMode);
  $("chatInput").addEventListener("input", () => {
    saveActiveChatDraft();
    // Clear tracked mentionBtnInsert if user modifies the inserted text
    const ins = state.mentionBtnInsert;
    if (ins && $("chatInput").value.slice(ins.start, ins.end) !== ins.text) {
      state.mentionBtnInsert = null;
    }
    autoResizeChatInput();
    updateChatCharCount();
    updateChatSendEnabled();
    detectMentionTrigger();
  });
  $("chatInput").addEventListener("click", () => detectMentionTrigger());
  $("chatInput").addEventListener("keyup", (e) => {
    if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) {
      detectMentionTrigger();
    }
  });
  $("chatInput").addEventListener("keydown", (e) => {
    if (state.mentionOpen) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        moveMentionIndex(1);
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        moveMentionIndex(-1);
        return;
      }
      if ((e.key === "Enter" || e.key === "Tab") && !e.isComposing) {
        if (state.mentionItems.length > 0) {
          e.preventDefault();
          selectMentionItem(state.mentionIndex);
        } else {
          closeMentionMenu();
        }
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closeMentionMenu();
        return;
      }
    }
    if (
      e.key === "Backspace" &&
      !e.isComposing &&
      !e.currentTarget.value &&
      e.currentTarget.selectionStart === 0 &&
      e.currentTarget.selectionEnd === 0 &&
      getActiveChatTags().length > 0
    ) {
      e.preventDefault();
      popLastChatContextTag();
      return;
    }
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      sendChatMessage();
    }
  });
  $("chatSendBtn").addEventListener("click", sendChatMessage);
  document.addEventListener("pointerdown", (e) => {
    if (!state.mentionOpen) return;
    const tEl = e.target;
    if (
      $("chatMentionMenu")?.contains(tEl) ||
      $("chatMentionBtn")?.contains(tEl) ||
      $("chatInput")?.contains(tEl)
    ) {
      return;
    }
    closeMentionMenu();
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

  // Keyboard shortcuts (Modal + Studio Page Nav + Escape priority)
  window.addEventListener("keydown", (e) => {
    const tag = document.activeElement?.tagName;
    if (e.key === "Escape") {
      if (state.mentionOpen) { closeMentionMenu(); return; }
      if (!$("promoteBackdrop").hidden) { closePromoteModal(); updateChatTriggers(); return; }
      if (!$("rulesBackdrop").hidden) { closeRulesDrawer(); updateChatTriggers(); return; }
      if (state.chatOpen && isMobileChatLayout()) { setChatOpen(false); return; }
      if (!$("reviewBackdrop").hidden) {
        if (state.modalEditMode) { state.modalEditMode = null; renderReviewModal(); }
        else closeReviewModal();
        return;
      }
      if (!$("settingsBackdrop").hidden) { $("settingsBackdrop").hidden = true; updateChatTriggers(); return; }
      if (!$("reportBackdrop").hidden) { $("reportBackdrop").hidden = true; updateChatTriggers(); return; }
      if (state.chatPickActive) {
        state.chatPickActive = false;
        updateChatPickButton();
        syncIframePickState();
        document.body.classList.toggle("chat-pick-mode", state.chatOpen || state.pickModeOnMobile);
      }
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
    if (state.chatOpen) {
      $("chatBackdrop").hidden = !isMobileChatLayout();
    }
  });
}

// --- Init ---
readSampleJobMap();
applyI18n();
wireEvents();
loadSamples();
loadConfig().finally(() => loadGlobalRules());
loadInitialJobs();
connectGlobalSse();
