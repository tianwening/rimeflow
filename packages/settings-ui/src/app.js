import {
  COLOR_FIELDS,
  METRIC_FIELDS,
  PAGE_SIZES,
  SKINS_PER_PAGE,
  baselineFromSnapshot,
  clampNumber,
  customSchemeFromTheme,
  draftFromSnapshot,
  isDraftDirty,
  normalizeHex,
  normalizeSnapshot,
  pageCount,
  schemePayload,
  validateThemeDraft,
} from "./domain.js";
import { createBridge } from "./bridge.js";

const SAMPLE_WORDS = ["时间", "事件", "实践", "世界", "试件", "世间", "视界", "视线", "失眠"];
const SCHEME_MODE_LABELS = { light: "浅色", dark: "深色" };
const TRIAL_EXAMPLES = {
  shijian: ["时间", "事件", "实践", "世界", "试件", "世间", "视界", "视线", "失眠"],
  shi: [..."是时事实试市十师诗"],
  jian: [..."见间建件简健剑检兼"],
  nihao: ["你好", "拟好", "你", "尼", "呢", "泥"],
  ni: [..."你呢尼泥拟逆妮腻"],
  hao: [..."好号浩毫豪耗郝昊"],
  zhongguo: ["中国", "中过", "中", "种", "重"],
  zhong: [..."中种重众终钟忠"],
  guo: [..."国过果锅郭裹"],
  shijie: ["世界", "视界", "时节", "十届", "师姐", "使节", "石阶"],
  tianqi: ["天气", "天启", "天琪", "天齐", "天奇"],
  pinyin: ["拼音", "拼印", "拼", "品"],
  shurufa: ["输入法", "输入", "书", "输"],
  shuru: ["输入", "书入", "输", "树"],
  xingyun: ["行云", "幸运", "星云", "行运"],
  xingyunjian: ["行云笺", "行云间", "行云", "星云"],
  yun: [..."云运韵晕允匀蕴"],
  shan: [..."山闪善删衫扇杉"],
  shui: [..."水谁睡税"],
  wo: [..."我握窝卧沃"],
  women: ["我们", "我", "握"],
  wanan: ["晚安", "万安", "晚", "万"],
  zaoshanghao: ["早上好", "早上", "早"],
  xiexie: ["谢谢", "写写", "歇歇", "些许"],
  ceshi: ["测试", "侧视", "测", "策"],
  rime: ["Rime", "日", "入"],
  beijing: ["北京", "背景", "背静", "北", "被"],
  jintian: ["今天", "金田", "近天"],
  mingtian: ["明天", "鸣天", "明"],
  pingguo: ["苹果", "评过", "平", "苹"],
  henhao: ["很好", "很耗", "很"],
  ai: [..."爱哎唉艾挨矮"],
  woaini: ["我爱你", "我爱", "我"],
};

let appBridge = null;
let appSnapshot = null;
let baselineDraft = null;
let draftState = null;
let themeDirty = false;
let selectedPage = 0;
let isBusy = false;
let statusText = "正在读取外观设置…";
let statusKind = "info";
let themeDraftState = null;
let trialState = { entries: [], active: 0, raw: "", key: "", start: 0 };

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");
const byId = (id) => document.getElementById(id);

function escapeHtml(value) {
  return String(value ?? "").replace(/[&<>"']/g, (character) => ({
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    '"': "&quot;",
    "'": "&#39;",
  })[character]);
}

function cloneValue(value) {
  return JSON.parse(JSON.stringify(value));
}

function isValidHex(value) {
  return /^#[0-9a-f]{6}$/i.test(String(value ?? ""));
}

function setStatus(text, kind = "info") {
  statusText = text;
  statusKind = kind;
  const label = byId("statusLabel");
  if (!label) {
    return;
  }
  label.textContent = text;
  label.classList.toggle("is-error", kind === "error");
  label.classList.toggle("is-success", kind === "success");
}

function isDarkPreview() {
  if (!draftState) {
    return systemDark.matches;
  }
  if (draftState.appearanceMode === "dark") {
    return true;
  }
  if (draftState.appearanceMode === "light") {
    return false;
  }
  return systemDark.matches;
}

function selectedTheme() {
  if (!appSnapshot) {
    return null;
  }
  return appSnapshot.themes.find((themeRecord) => themeRecord.id === draftState?.selectedThemeId)
    ?? appSnapshot.themes[0]
    ?? null;
}

function selectedScheme() {
  const themeRecord = selectedTheme();
  const mode = isDarkPreview() ? "dark" : "light";
  if (themeRecord) {
    return themeRecord[mode];
  }
  return customSchemeFromTheme(null, mode, draftState?.style ?? { fontPoint: 16 });
}

function selectedFontOption() {
  const options = appSnapshot?.style.fontOptions ?? [];
  return options.find((item) => item.value === draftState?.style.fontFace)
    ?? options[0]
    ?? { previewFamily: "sans-serif" };
}

function hasDraftChanges() {
  return Boolean(
    draftState
      && baselineDraft
      && (themeDirty || isDraftDirty(draftState, baselineDraft, false)),
  );
}

function refreshDraftStatus() {
  if (hasDraftChanges()) {
    setStatus("预览尚未应用；点击「应用」后写入配置并生效。", "info");
  } else {
    setStatus("当前预览与已生效配置一致。", "info");
  }
}

function pageForTheme(themeId) {
  const index = appSnapshot?.themes.findIndex((item) => item.id === themeId) ?? -1;
  return index < 0 ? 0 : Math.floor(index / SKINS_PER_PAGE);
}

function keepSelectedThemeVisible() {
  if (!draftState) {
    return;
  }
  const pages = pageCount(appSnapshot?.themes.length ?? 0, SKINS_PER_PAGE);
  selectedPage = Math.max(0, Math.min(pages - 1, selectedPage));
  if (!appSnapshot?.themes.some((item) => item.id === draftState.selectedThemeId)) {
    return;
  }
  selectedPage = pageForTheme(draftState.selectedThemeId);
}

function sceneSvg(dark, prefix) {
  const mountains = [
    [[0, 215], [97, 224], [200, 199], [305, 210], [365, 185], [414, 166], [442, 158], [464, 164], [496, 143], [533, 126], [565, 128], [604, 105], [635, 94], [658, 102], [711, 75], [736, 80]],
    [[0, 228], [156, 217], [233, 227], [322, 197], [374, 203], [447, 178], [485, 151], [498, 155], [517, 141], [533, 142], [547, 154], [561, 160], [610, 134], [636, 123], [673, 133], [700, 114], [736, 112]],
    [[0, 236], [80, 219], [116, 220], [199, 248], [258, 245], [319, 230], [355, 206], [395, 203], [453, 176], [485, 180], [542, 202], [586, 189], [635, 154], [670, 153], [712, 132], [736, 120]],
    [[0, 232], [61, 245], [84, 242], [163, 268], [268, 277], [375, 262], [453, 228], [526, 214], [567, 191], [596, 186], [660, 203], [705, 183], [736, 169]],
    [[0, 258], [40, 250], [179, 286], [362, 298], [490, 252], [548, 245], [603, 223], [642, 220], [680, 200], [707, 203], [736, 184]],
  ];
  const ink = dark ? "#90b1cc" : "#416579";
  const peaks = mountains.map((points, layer) => {
    let path = "M0 282";
    for (let step = 1; step < points.length; step += 1) {
      const [start, base] = points[step - 1];
      const [end, high] = points[step];
      for (let position = start; position < end; position += 2) {
        const phase = position + layer * 39;
        const roughness = 2 * Math.sin(phase * 0.17)
          + 1.15 * Math.sin(phase * 0.47)
          + 0.69 * Math.cos(phase * 1.4)
          + 0.56 * Math.sin(phase * 0.94);
        const level = base + (high - base) * ((position - start) / (end - start)) + roughness;
        path += `L${position} ${level.toFixed(1)}`;
      }
    }
    const lastPoint = points[points.length - 1];
    return `<path opacity="${[0.14, 0.19, 0.23, 0.27, 0.34][layer]}" fill="url(#${prefix}Mist)" d="${path}L736 ${lastPoint[1]}V282Z"/>`;
  }).join("");
  return `<svg class="scene" aria-hidden="true" viewBox="0 0 736 280" preserveAspectRatio="none">
    <defs>
      <linearGradient id="${prefix}Mist" x1="0" y1="0" x2="0" y2="1">
        <stop stop-color="${ink}"/>
        <stop offset="1" stop-color="${ink}" stop-opacity=".08"/>
      </linearGradient>
    </defs>
    <circle cx="590" cy="57" r="18" fill="${dark ? "#f8edd5" : "#d98160"}" opacity=".7"/>
    ${peaks}
    <g transform="translate(0,-33)" fill="none" stroke="${ink}" stroke-width="1.3" opacity=".72" stroke-linecap="round">
      <path d="M466 97q5 0 7 4q2 -6 8 -8M490 85q4 0 6 3q2 -4 6 -5M501 101q3 0 5 2q2 -4 6 -4"/>
    </g>
  </svg>`;
}

function stageMarkup(kind, trialMode) {
  const dark = isDarkPreview();
  const vertical = draftState.layout === "vertical";
  const themeRecord = selectedTheme();
  const title = themeRecord?.title ?? "未命名皮肤";
  const classes = ["stage", dark ? "dark" : "", vertical ? "vertical" : "", trialMode ? "trialStage" : ""]
    .filter(Boolean)
    .join(" ");
  const identity = `<div class="previewIdentity">
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true">
      <path d="M2 12Q12 -2 22 12Q12 26 2 12Z"/><circle cx="12" cy="12" r="3"/>
    </svg>
    ${trialMode ? "试打预览" : "实时预览"}
    <b>· ${escapeHtml(title)}</b>
  </div>`;
  const action = trialMode
    ? '<button class="stageLink" id="trialCloseButton" type="button">关闭</button>'
    : `<button class="stageLink" id="previewOpenButton" type="button">
        试打预览
        <svg width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.3" viewBox="0 0 16 16" aria-hidden="true">
          <path d="M9 2h5v5M14 2L9 7M7 14H2V9M2 14L7 9"/>
        </svg>
      </button>`;
  const input = trialMode
    ? `<input class="trialInput" id="trialInput" type="text" autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="80" aria-label="试打拼音" placeholder="试试输入 nihao 或 shijie" value="shijian"/>`
    : `<div class="stageInput" id="stageInput" role="button" tabindex="0" aria-label="打开试打预览">
        <span>我们约个</span><i class="caret"></i><span class="tail">去山里走走吧。</span>
      </div>`;
  const hint = trialMode ? '<div class="trialHint" id="trialHint"></div>' : "";
  return `<div class="${classes}" data-stage-kind="${kind}">
    ${sceneSvg(dark, kind)}
    <div class="stageTop">${identity}${action}</div>
    ${input}
    <div class="sample">
      <div class="panel">
        <div class="panelPreedit" id="${kind}Preedit">${trialMode ? "" : "shi jian"}</div>
        <div class="candidateList" id="${kind}Candidates"></div>
      </div>
    </div>
    ${hint}
  </div>`;
}

function applyStagePalette(stage, scheme, fontPoint, fontFamily) {
  if (!stage) {
    return;
  }
  const point = clampNumber(fontPoint, 12, 28, 16);
  stage.style.setProperty("--accent", scheme.accent);
  stage.style.setProperty("--contrast", scheme.selectedText);
  stage.style.setProperty("--panel", scheme.back);
  stage.style.setProperty("--ink", scheme.candidateText);
  stage.style.setProperty("--label", scheme.label);
  stage.style.setProperty("--comment", scheme.comment);
  stage.style.setProperty("--panel-radius", `${clampNumber(scheme.radius, 0, 24, 13)}px`);
  stage.style.setProperty("--panel-border-width", `${clampNumber(scheme.borderWidth, 0, 8, 1)}px`);
  stage.style.setProperty("--panel-border-color", scheme.border);
  stage.style.setProperty(
    "--panel-shadow-y",
    `${(6 + clampNumber(scheme.borderHeight, 0, 8, 1) * 1.2).toFixed(1)}px`,
  );
  const panel = stage.querySelector(".panel");
  if (panel) {
    panel.style.fontSize = `${point}px`;
    panel.style.fontFamily = fontFamily || "sans-serif";
  }
}

function renderPreview() {
  const mount = byId("previewMount");
  const scheme = selectedScheme();
  const point = clampNumber(draftState.style.fontPoint, 12, 28, 16);
  mount.innerHTML = stageMarkup("preview", false);
  const stage = mount.querySelector(".stage");
  applyStagePalette(stage, scheme, point, selectedFontOption().previewFamily);
  fitLiveCandidates();
}

function fillLiveCandidates(visibleCount, totalCount) {
  const list = byId("previewCandidates");
  if (!list) {
    return;
  }
  list.replaceChildren();
  for (let index = 0; index < visibleCount; index += 1) {
    const entry = document.createElement("span");
    entry.className = "entry";
    const label = document.createElement("small");
    label.textContent = String(index + 1);
    entry.append(label, document.createTextNode(SAMPLE_WORDS[index]));
    if (index === 0 || index === 1) {
      const note = document.createElement("em");
      note.textContent = index === 0 ? "shi'jian" : "shi";
      entry.append(note);
    }
    list.append(entry);
  }
  if (visibleCount < totalCount) {
    const more = document.createElement("span");
    more.className = "more";
    more.textContent = `另有 ${totalCount - visibleCount} 个`;
    list.append(more);
  }
}

function previewCandidatesFit() {
  const mount = byId("previewMount");
  const stage = mount?.querySelector(".stage");
  const sample = stage?.querySelector(".sample");
  const list = stage?.querySelector(".candidateList");
  const lastEntry = list?.lastElementChild;
  if (!sample || !list || !lastEntry) {
    return true;
  }
  const sampleRect = sample.getBoundingClientRect();
  const listRect = list.getBoundingClientRect();
  const lastRect = lastEntry.getBoundingClientRect();
  if (stage.classList.contains("vertical")) {
    return listRect.bottom <= sampleRect.bottom + 0.5
      && Math.max(listRect.right, lastRect.right) <= sampleRect.right + 0.5;
  }
  return lastRect.right <= sampleRect.right + 0.5
    && Math.max(listRect.bottom, lastRect.bottom) <= sampleRect.bottom + 0.5;
}

function fitLiveCandidates() {
  const total = clampNumber(draftState.pageSize, 3, 9, 7);
  let visible = total;
  while (visible >= 2) {
    fillLiveCandidates(visible, total);
    if (previewCandidatesFit() || visible === 2) {
      break;
    }
    visible -= 1;
  }
}

function renderSkins() {
  const themes = appSnapshot.themes;
  const pages = pageCount(themes.length, SKINS_PER_PAGE);
  selectedPage = Math.max(0, Math.min(pages - 1, selectedPage));
  const start = selectedPage * SKINS_PER_PAGE;
  const visible = themes.slice(start, start + SKINS_PER_PAGE);
  const grid = byId("skinGrid");
  if (visible.length === 0) {
    grid.innerHTML = '<div class="skinHint">暂无可用的皮肤配置。</div>';
  } else {
    grid.innerHTML = visible.map((themeRecord) => {
      const selected = themeRecord.id === draftState.selectedThemeId;
      const applied = themeRecord.id === appSnapshot.appliedThemeId;
      return `<button
        class="skin${applied ? " applied" : ""}"
        type="button"
        role="option"
        data-theme-id="${escapeHtml(themeRecord.id)}"
        aria-selected="${selected}"
        aria-pressed="${selected}"
        title="${escapeHtml(themeRecord.detail || themeRecord.title)}"
      >
        <span class="swatch">
          <i style="background:${themeRecord.light.accent}"></i>
          <i style="background:${themeRecord.dark.accent}"></i>
        </span>
        <span class="skinName">${escapeHtml(themeRecord.title)}</span>
      </button>`;
    }).join("");
  }
  const pager = byId("pager");
  pager.hidden = pages <= 1;
  byId("pageLabel").textContent = `${selectedPage + 1} / ${pages}`;
  byId("previousPageButton").disabled = selectedPage === 0 || isBusy;
  byId("nextPageButton").disabled = selectedPage >= pages - 1 || isBusy;
}

function renderIssues() {
  const banner = byId("issueBanner");
  const issues = appSnapshot.issues ?? [];
  banner.hidden = issues.length === 0;
  banner.innerHTML = issues
    .map((item) => `<div>${escapeHtml(item.file || "主题")}：${escapeHtml(item.message)}</div>`)
    .join("");
}

function renderModeAndLayout() {
  for (const button of byId("modeGroup").querySelectorAll("button[value]")) {
    button.setAttribute("aria-pressed", String(button.value === draftState.appearanceMode));
    button.disabled = isBusy;
  }
  for (const button of byId("layoutGroup").querySelectorAll("button[value]")) {
    button.setAttribute("aria-pressed", String(button.value === draftState.layout));
    button.disabled = isBusy;
  }
}

function renderSelectOptions() {
  const pageSizeSelect = byId("pageSizeSelect");
  if (pageSizeSelect.options.length === 0) {
    for (const value of PAGE_SIZES) {
      pageSizeSelect.add(new Option(String(value), String(value)));
    }
  }
  pageSizeSelect.value = String(draftState.pageSize);
  pageSizeSelect.disabled = isBusy;

  const fontSelect = byId("fontSelect");
  fontSelect.replaceChildren();
  const fontOptions = [...appSnapshot.style.fontOptions];
  if (!fontOptions.some((item) => item.value === draftState.style.fontFace)) {
    fontOptions.push({
      title: draftState.style.fontFace,
      value: draftState.style.fontFace,
      previewFamily: `"${draftState.style.fontFace}", sans-serif`,
    });
  }
  for (const option of fontOptions) {
    const element = new Option(option.title, option.value);
    element.title = option.previewFamily;
    fontSelect.add(element);
  }
  fontSelect.value = draftState.style.fontFace;
  fontSelect.disabled = isBusy;

  const fontSizeSelect = byId("fontSizeSelect");
  if (fontSizeSelect.options.length === 0) {
    for (let size = 12; size <= 28; size += 1) {
      fontSizeSelect.add(new Option(`${size} px`, String(size)));
    }
  }
  fontSizeSelect.value = String(draftState.style.fontPoint);
  fontSizeSelect.disabled = isBusy;
}

function renderControls() {
  renderModeAndLayout();
  renderSelectOptions();

  const capabilities = appSnapshot.capabilities;
  const themeRecord = selectedTheme();
  const canEdit = Boolean(
    capabilities.editTheme && themeRecord?.isUser && themeRecord.origin === "user",
  );
  const canDelete = Boolean(
    capabilities.deleteTheme && themeRecord?.isUser && themeRecord.origin === "user",
  );
  const userThemes = appSnapshot.themes.filter((item) => item.isUser);

  byId("addSkinButton").hidden = !capabilities.createTheme;
  byId("addSkinButton").disabled = isBusy || !capabilities.createTheme;
  byId("editButton").disabled = isBusy || !canEdit;
  byId("deleteButton").disabled = isBusy || !canDelete;
  const manageButton = byId("manageButton");
  manageButton.hidden = !capabilities.batchManage || userThemes.length === 0;
  manageButton.disabled = isBusy || !capabilities.batchManage;
  byId("advancedLink").hidden = !capabilities.advanced;
  byId("advancedLink").disabled = isBusy || !capabilities.advanced;
  byId("openFolderButton").disabled = isBusy || !capabilities.openFolder;

  const dirty = hasDraftChanges();
  byId("applyButton").disabled = isBusy || !dirty;
  byId("cancelButton").disabled = isBusy || !dirty;
  byId("resetButton").disabled = isBusy;

  const selectedIsApplied = draftState.selectedThemeId === appSnapshot.appliedThemeId
    && !themeDirty;
  byId("skinHint").textContent = selectedIsApplied
    ? "已应用"
    : draftState.selectedThemeId
      ? "待应用"
      : "";
}

function renderAll() {
  renderPreview();
  renderSkins();
  renderIssues();
  renderControls();
  byId("app").classList.remove("is-loading");
}

function acceptSnapshot(rawState, { preserveDraft = false, selectThemeId = null } = {}) {
  const nextSnapshot = normalizeSnapshot(rawState);
  const previousDraft = draftState ? cloneValue(draftState) : null;
  const previousSnapshot = appSnapshot;
  appSnapshot = nextSnapshot;
  baselineDraft = baselineFromSnapshot(nextSnapshot);
  if (preserveDraft && previousDraft) {
    draftState = previousDraft;
    draftState.selectedThemeId = nextSnapshot.themes.some((item) => item.id === selectThemeId)
      ? selectThemeId
      : nextSnapshot.themes.some((item) => item.id === draftState.selectedThemeId)
        ? draftState.selectedThemeId
        : nextSnapshot.selectedThemeId;
    const hasFont = nextSnapshot.style.fontOptions.some(
      (item) => item.value === draftState.style.fontFace,
    );
    if (!hasFont) {
      draftState.style.fontFace = nextSnapshot.style.fontFace;
    }
    if (
      previousSnapshot
      && previousDraft.style.fontPoint === previousSnapshot.style.fontPoint
    ) {
      draftState.style.fontPoint = nextSnapshot.style.fontPoint;
    }
  } else {
    draftState = draftFromSnapshot(nextSnapshot);
    themeDirty = false;
  }
  keepSelectedThemeVisible();
  renderAll();
}

async function refreshSnapshot(options = {}) {
  const rawState = await appBridge.request("getState");
  acceptSnapshot(rawState, options);
}

function themeDraftPayload() {
  const resolved = validateThemeDraft(
    byId("customNameInput").value,
    themeDraftState.light,
    themeDraftState.dark,
  );
  if (!resolved.ok) {
    throw new Error(resolved.error);
  }
  return {
    title: resolved.title,
    light: schemePayload(themeDraftState.light),
    dark: schemePayload(themeDraftState.dark),
  };
}

function syncCustomFields() {
  if (!themeDraftState) {
    return;
  }
  for (const button of byId("schemeTabs").querySelectorAll("button[value]")) {
    button.setAttribute("aria-pressed", String(button.value === themeDraftState.schemeMode));
  }
  const scheme = themeDraftState[themeDraftState.schemeMode];
  for (const tile of byId("colorGrid").querySelectorAll(".colorTile")) {
    const input = tile.querySelector("input[type='color']");
    const value = normalizeHex(scheme[input.dataset.key], "#ffffff");
    input.value = value;
    tile.querySelector("code").textContent = value.toUpperCase();
  }
  for (const field of METRIC_FIELDS) {
    const input = byId("metricGrid").querySelector(`input[data-metric="${field.key}"]`);
    if (input) {
      input.value = String(clampNumber(scheme[field.key], field.min, field.max, field.fallback));
    }
  }
  byId("colorCaption").textContent =
    `${SCHEME_MODE_LABELS[themeDraftState.schemeMode]}方案 · ${COLOR_FIELDS.length} 项`;
  updateCustomPreview();
}

function updateCustomPreview() {
  if (!themeDraftState) {
    return;
  }
  const scheme = themeDraftState[themeDraftState.schemeMode];
  const preview = byId("customPreview");
  preview.classList.toggle("dark", themeDraftState.schemeMode === "dark");
  preview.style.setProperty("--cp-back", scheme.back);
  preview.style.setProperty("--cp-accent", scheme.accent);
  preview.style.setProperty("--cp-text", scheme.candidateText);
  preview.style.setProperty("--cp-contrast", scheme.selectedText);
  preview.style.setProperty("--cp-border", scheme.border);
  preview.style.setProperty("--cp-radius", `${clampNumber(scheme.radius, 0, 24, 13)}px`);
  preview.style.setProperty("--cp-border-width", `${clampNumber(scheme.borderWidth, 0, 8, 1)}px`);
  preview.style.setProperty(
    "--cp-shadow-y",
    `${(6 + clampNumber(scheme.borderHeight, 0, 8, 1) * 1.2).toFixed(1)}px`,
  );
  byId("customPreviewWindow").style.fontSize =
    `${Math.min(clampNumber(scheme.fontPoint, 12, 28, 16), 17)}px`;
}

function openThemeDialog() {
  const themeRecord = selectedTheme();
  const editing = Boolean(themeRecord?.isUser && themeRecord.origin === "user");
  if (editing && !appSnapshot.capabilities.editTheme) {
    return;
  }
  if (!editing && !appSnapshot.capabilities.createTheme) {
    return;
  }
  const source = themeRecord;
  const userCount = appSnapshot.themes.filter((item) => item.isUser).length;
  themeDraftState = {
    isEdit: editing,
    themeId: editing ? source.id : null,
    sourceThemeId: source?.id ?? appSnapshot.themes[0]?.id ?? null,
    schemeMode: isDarkPreview() ? "dark" : "light",
    light: source
      ? customSchemeFromTheme(source, "light", draftState.style)
      : customSchemeFromTheme(null, "light", draftState.style),
    dark: source
      ? customSchemeFromTheme(source, "dark", draftState.style)
      : customSchemeFromTheme(null, "dark", draftState.style),
  };
  byId("customTitle").textContent = editing ? "编辑皮肤" : "自定义皮肤";
  byId("customSubtitle").textContent = editing
    ? "修改后会写回当前自定义皮肤，点击「应用」后生效"
    : "浅色与深色各保存一套配色与窗口细节";
  byId("customSubmitButton").textContent = editing ? "保存修改" : "添加皮肤";
  byId("customNameInput").value = editing
    ? source.title
    : `我的皮肤 ${userCount + 1}`;
  byId("customError").textContent = "";
  syncCustomFields();
  byId("customDialog").showModal();
  byId("customNameInput").focus();
  byId("customNameInput").select();
}

async function submitCustomForm(event) {
  event.preventDefault();
  if (!themeDraftState || isBusy) {
    return;
  }
  byId("customError").textContent = "";
  let payload;
  try {
    payload = themeDraftPayload();
  } catch (error) {
    byId("customError").textContent = error.message;
    return;
  }
  isBusy = true;
  byId("customSubmitButton").disabled = true;
  byId("customCancelButton").disabled = true;
  try {
    const editing = themeDraftState.isEdit;
    const params = editing
      ? { themeId: themeDraftState.themeId, ...payload }
      : { sourceThemeId: themeDraftState.sourceThemeId, ...payload };
    const response = await appBridge.request(editing ? "updateTheme" : "createTheme", params);
    const selectedThemeId = editing
      ? themeDraftState.themeId
      : response?.createdThemeId ?? null;
    if (editing) {
      themeDirty = true;
    }
    byId("customDialog").close();
    await refreshSnapshot({
      preserveDraft: true,
      selectThemeId: selectedThemeId,
    });
    setStatus(
      editing
        ? "修改已保存，点击「应用」后生效。"
        : "已添加自定义皮肤，点击「应用」后生效。",
      "info",
    );
  } catch (error) {
    byId("customError").textContent = error.message;
  } finally {
    isBusy = false;
    byId("customSubmitButton").disabled = false;
    byId("customCancelButton").disabled = false;
    renderControls();
  }
}

function handleCustomColorInput(event) {
  if (!themeDraftState || !event.target.matches("input[type='color'][data-key]")) {
    return;
  }
  const key = event.target.dataset.key;
  if (!COLOR_FIELDS.some((field) => field.key === key)) {
    return;
  }
  const current = themeDraftState[themeDraftState.schemeMode];
  const value = normalizeHex(event.target.value, current[key]);
  current[key] = value;
  event.target.value = value;
  event.target.closest(".colorTile").querySelector("code").textContent = value.toUpperCase();
  updateCustomPreview();
}

function handleCustomMetricInput(event) {
  if (!themeDraftState || !event.target.matches("input[data-metric]")) {
    return;
  }
  const field = METRIC_FIELDS.find((item) => item.key === event.target.dataset.metric);
  if (!field || event.target.value === "") {
    return;
  }
  const current = themeDraftState[themeDraftState.schemeMode];
  current[field.key] = clampNumber(event.target.value, field.min, field.max, field.fallback);
  updateCustomPreview();
}

function normalizeCustomMetricInput(event) {
  if (!themeDraftState || !event.target.matches("input[data-metric]")) {
    return;
  }
  const field = METRIC_FIELDS.find((item) => item.key === event.target.dataset.metric);
  if (!field) {
    return;
  }
  const current = themeDraftState[themeDraftState.schemeMode];
  const value = clampNumber(event.target.value, field.min, field.max, field.fallback);
  current[field.key] = value;
  event.target.value = String(value);
  updateCustomPreview();
}

function trialCandidatesFor(rawValue) {
  const key = rawValue.toLowerCase().replaceAll("'", "");
  if (!key) {
    return [];
  }
  if (TRIAL_EXAMPLES[key]) {
    return TRIAL_EXAMPLES[key];
  }
  const matches = Object.keys(TRIAL_EXAMPLES).filter((example) => example.startsWith(key));
  return [...new Set(matches.flatMap((example) => TRIAL_EXAMPLES[example]))];
}

function highlightTrialCandidate() {
  const list = byId("trialCandidates");
  if (!list) {
    return;
  }
  for (const [index, item] of [...list.children].entries()) {
    item.classList.toggle("chosen", index === trialState.active);
  }
  list.children[trialState.active]?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

function updateTrialResults() {
  const field = byId("trialInput");
  const list = byId("trialCandidates");
  const panel = list?.closest(".panel");
  const preedit = byId("trialPreedit");
  const hint = byId("trialHint");
  if (!field || !list || !panel || !preedit || !hint) {
    return;
  }
  const raw = field.value.match(/[a-z']+$/i)?.[0] ?? "";
  const start = field.value.length - raw.length;
  const key = raw.toLowerCase().replaceAll("'", "");
  const entries = trialCandidatesFor(key).slice(0, clampNumber(draftState.pageSize, 3, 9, 7));
  trialState = { entries, active: 0, raw, key, start };
  list.replaceChildren();
  panel.hidden = entries.length === 0;
  preedit.textContent = key === "shijian" ? "shi jian" : raw;
  if (key && entries.length === 0) {
    hint.textContent = "示例词库未收录该拼音，试试 nihao、shijie 或 shijian";
  } else {
    hint.textContent = "示例词库 · 输入拼音，方向键切换，空格或数字键选词";
  }
  if (entries.length === 0) {
    return;
  }
  entries.forEach((word, index) => {
    const entry = document.createElement("button");
    entry.type = "button";
    entry.className = "entry";
    entry.dataset.index = String(index);
    const label = document.createElement("small");
    label.textContent = String(index + 1);
    entry.append(label, document.createTextNode(word));
    if (index === 0 && key.length > 2) {
      const note = document.createElement("em");
      note.textContent = key === "shijian" ? "shi'jian" : key;
      entry.append(note);
    }
    list.append(entry);
  });
  highlightTrialCandidate();
}

function selectTrialCandidate(index) {
  if (!trialState.entries[index]) {
    return;
  }
  const field = byId("trialInput");
  field.value = field.value.slice(0, trialState.start) + trialState.entries[index];
  updateTrialResults();
  field.focus();
  field.setSelectionRange(field.value.length, field.value.length);
}

function handleTrialKeydown(event) {
  if (
    event.isComposing
    || event.ctrlKey
    || event.metaKey
    || event.altKey
    || trialState.entries.length === 0
  ) {
    return;
  }
  if (["ArrowUp", "ArrowDown", "ArrowRight", "ArrowLeft"].includes(event.key)) {
    event.preventDefault();
    const step = ["ArrowUp", "ArrowLeft"].includes(event.key) ? -1 : 1;
    trialState.active =
      (trialState.active + step + trialState.entries.length) % trialState.entries.length;
    highlightTrialCandidate();
    return;
  }
  if (event.key === " " || event.key === "Enter" || /^[1-9]$/.test(event.key)) {
    event.preventDefault();
    const offset = event.key.length === 1 && event.key !== " "
      ? Number(event.key) - 1
      : trialState.active;
    selectTrialCandidate(offset);
  }
}

function trialStageHeight() {
  const size = clampNumber(draftState.style.fontPoint, 12, 28, 16);
  const count = clampNumber(draftState.pageSize, 3, 9, 7);
  const height = draftState.layout === "vertical"
    ? 164 + size * 1.25 + (size * 1.25 + 9) * count
    : 194 + size * 2.5;
  return Math.ceil(height);
}

function renderTrialStage(initialValue = "shijian") {
  const dialog = byId("trialDialog");
  dialog.innerHTML = `<div class="trialWrap">${stageMarkup("trial", true)}</div>`;
  const stage = dialog.querySelector(".stage");
  const scheme = selectedScheme();
  applyStagePalette(
    stage,
    scheme,
    clampNumber(draftState.style.fontPoint, 12, 28, 16),
    selectedFontOption().previewFamily,
  );
  stage.style.height = `${trialStageHeight()}px`;
  const field = byId("trialInput");
  if (field) {
    field.value = initialValue;
  }
  updateTrialResults();
  if (field) {
    field.focus();
    field.select();
  }
}

function openTrialDialog() {
  const dialog = byId("trialDialog");
  if (dialog.open) {
    return;
  }
  renderTrialStage("shijian");
  dialog.showModal();
  byId("trialInput")?.focus();
  byId("trialInput")?.select();
}

function closeTrialDialog() {
  const dialog = byId("trialDialog");
  if (dialog.open) {
    dialog.close();
  }
}

function applyDraft() {
  if (!draftState || isBusy || !hasDraftChanges()) {
    return;
  }
  isBusy = true;
  renderControls();
  setStatus("正在保存外观设置…", "info");
  const draftPayload = {
    appearanceMode: draftState.appearanceMode,
    layout: draftState.layout,
    pageSize: draftState.pageSize,
    themeId: draftState.selectedThemeId,
    style: {
      fontFace: draftState.style.fontFace,
      fontPoint: draftState.style.fontPoint,
    },
  };
  appBridge.request("apply", { draft: draftPayload })
    .then(async (response) => {
      const rawState = response?.state ?? await appBridge.request("getState");
      acceptSnapshot(rawState);
      setStatus("外观设置已应用。", "success");
    })
    .catch((error) => {
      setStatus(`应用失败：${error.message}`, "error");
    })
    .finally(() => {
      isBusy = false;
      renderControls();
    });
}

async function cancelDraft() {
  if (isBusy) {
    return;
  }
  try {
    await refreshSnapshot();
    setStatus("已撤销未应用的更改。", "info");
  } catch (error) {
    setStatus(`刷新失败：${error.message}`, "error");
  }
}

async function resetDraft() {
  if (isBusy) {
    return;
  }
  try {
    const defaults = await appBridge.request("getDefaults");
    const defaultThemeId = defaults.themeId ?? defaults.selectedThemeId;
    draftState.appearanceMode = ["system", "light", "dark"].includes(defaults.appearanceMode)
      ? defaults.appearanceMode
      : "system";
    draftState.layout = ["horizontal", "vertical"].includes(defaults.layout)
      ? defaults.layout
      : "horizontal";
    draftState.pageSize = clampNumber(defaults.pageSize, 3, 9, 7);
    if (defaultThemeId && appSnapshot.themes.some((item) => item.id === defaultThemeId)) {
      draftState.selectedThemeId = defaultThemeId;
    }
    if (defaults.style?.fontFace) {
      const available = appSnapshot.style.fontOptions.some(
        (item) => item.value === defaults.style.fontFace,
      );
      if (available) {
        draftState.style.fontFace = defaults.style.fontFace;
      }
    }
    draftState.style.fontPoint = clampNumber(defaults.style?.fontPoint, 12, 28, 16);
    keepSelectedThemeVisible();
    renderAll();
    refreshDraftStatus();
  } catch (error) {
    setStatus(`恢复默认失败：${error.message}`, "error");
  }
}

async function deleteSelectedTheme() {
  const themeRecord = selectedTheme();
  if (
    !themeRecord?.isUser
    || themeRecord.origin !== "user"
    || !appSnapshot.capabilities.deleteTheme
    || isBusy
  ) {
    return;
  }
  isBusy = true;
  renderControls();
  try {
    const response = await appBridge.request("deleteTheme", { themeId: themeRecord.id });
    if (response?.cancelled) {
      setStatus("已取消删除。", "info");
      return;
    }
    const rawState = response?.state ?? await appBridge.request("getState");
    acceptSnapshot(rawState);
    setStatus(`已删除自定义皮肤「${themeRecord.title}」。`, "success");
  } catch (error) {
    setStatus(`删除失败：${error.message}`, "error");
  } finally {
    isBusy = false;
    renderControls();
  }
}

async function openThemeManager() {
  if (isBusy) {
    return;
  }
  try {
    const response = await appBridge.request("manageThemes", {});
    if (response?.state) {
      acceptSnapshot(response.state);
    }
    setStatus("已打开自定义皮肤管理。", "info");
  } catch (error) {
    setStatus(`无法打开管理窗口：${error.message}`, "error");
  }
}

async function openFolder() {
  try {
    await appBridge.request("openFolder", {});
    setStatus("已打开主题目录。", "info");
  } catch (error) {
    setStatus(`无法打开主题目录：${error.message}`, "error");
  }
}

async function openAdvanced() {
  try {
    const response = await appBridge.request("openAdvanced", {});
    setStatus(
      response?.demo ? "桌面端会在这里进入完整的高级设置。" : "已打开高级设置。",
      "info",
    );
  } catch (error) {
    setStatus(`无法打开高级设置：${error.message}`, "error");
  }
}

function buildStaticControls() {
  byId("colorGrid").innerHTML = COLOR_FIELDS.map((field) => `
    <label class="colorTile">
      <input type="color" data-key="${field.key}" aria-label="${escapeHtml(field.label)}"/>
      <span>
        <b>${escapeHtml(field.label)}</b>
        <code></code>
      </span>
    </label>
  `).join("");
  byId("metricGrid").innerHTML = METRIC_FIELDS.map((field) => `
    <label class="metric">
      <span>${escapeHtml(field.label)}</span>
      <em>
        <input
          type="number"
          data-metric="${field.key}"
          min="${field.min}"
          max="${field.max}"
          step="1"
          inputmode="numeric"
          aria-label="${escapeHtml(field.label)}"
        />
        <i>px</i>
      </em>
    </label>
  `).join("");
}

function bindEvents() {
  byId("modeGroup").addEventListener("click", (event) => {
    const button = event.target.closest("button[value]");
    if (!button || isBusy) {
      return;
    }
    draftState.appearanceMode = button.value;
    renderAll();
    refreshDraftStatus();
  });

  byId("layoutGroup").addEventListener("click", (event) => {
    const button = event.target.closest("button[value]");
    if (!button || isBusy) {
      return;
    }
    draftState.layout = button.value;
    renderAll();
    refreshDraftStatus();
  });

  byId("pageSizeSelect").addEventListener("change", (event) => {
    draftState.pageSize = clampNumber(event.target.value, 3, 9, 7);
    renderAll();
    refreshDraftStatus();
  });

  byId("fontSelect").addEventListener("change", (event) => {
    draftState.style.fontFace = event.target.value;
    renderAll();
    refreshDraftStatus();
  });

  byId("fontSizeSelect").addEventListener("change", (event) => {
    draftState.style.fontPoint = clampNumber(event.target.value, 12, 28, 16);
    renderAll();
    refreshDraftStatus();
  });

  byId("previousPageButton").addEventListener("click", () => {
    selectedPage = Math.max(0, selectedPage - 1);
    renderSkins();
  });

  byId("nextPageButton").addEventListener("click", () => {
    selectedPage += 1;
    renderSkins();
  });

  byId("skinGrid").addEventListener("click", (event) => {
    const button = event.target.closest("button[data-theme-id]");
    if (!button || isBusy || draftState.selectedThemeId === button.dataset.themeId) {
      return;
    }
    draftState.selectedThemeId = button.dataset.themeId;
    renderAll();
    refreshDraftStatus();
  });

  byId("skinGrid").addEventListener("dblclick", (event) => {
    const button = event.target.closest("button[data-theme-id]");
    if (!button) {
      return;
    }
    const themeRecord = appSnapshot.themes.find((item) => item.id === button.dataset.themeId);
    if (themeRecord?.isUser) {
      draftState.selectedThemeId = themeRecord.id;
      openThemeDialog();
    }
  });

  byId("addSkinButton").addEventListener("click", openThemeDialog);
  byId("editButton").addEventListener("click", openThemeDialog);
  byId("deleteButton").addEventListener("click", deleteSelectedTheme);
  byId("manageButton").addEventListener("click", openThemeManager);
  byId("openFolderButton").addEventListener("click", openFolder);
  byId("advancedLink").addEventListener("click", openAdvanced);
  byId("resetButton").addEventListener("click", resetDraft);
  byId("cancelButton").addEventListener("click", cancelDraft);
  byId("applyButton").addEventListener("click", applyDraft);

  byId("previewMount").addEventListener("click", (event) => {
    if (event.target.closest("#previewOpenButton") || event.target.closest("#stageInput")) {
      openTrialDialog();
    }
  });
  byId("previewMount").addEventListener("keydown", (event) => {
    if (
      event.target.closest("#stageInput")
      && (event.key === "Enter" || event.key === " ")
    ) {
      event.preventDefault();
      openTrialDialog();
    }
  });

  const trialDialog = byId("trialDialog");
  trialDialog.addEventListener("click", (event) => {
    if (event.target === trialDialog || event.target.closest("#trialCloseButton")) {
      closeTrialDialog();
      return;
    }
    const candidate = event.target.closest(".entry[data-index]");
    if (candidate) {
      selectTrialCandidate(Number(candidate.dataset.index));
    }
  });
  trialDialog.addEventListener("input", (event) => {
    if (event.target.id === "trialInput" && !event.isComposing) {
      updateTrialResults();
    }
  });
  trialDialog.addEventListener("compositionend", (event) => {
    if (event.target.id === "trialInput") {
      updateTrialResults();
    }
  });
  trialDialog.addEventListener("keydown", (event) => {
    if (event.target.id === "trialInput") {
      handleTrialKeydown(event);
    }
  });
  trialDialog.addEventListener("close", () => {
    trialDialog.replaceChildren();
    byId("previewOpenButton")?.focus();
  });

  const customDialog = byId("customDialog");
  customDialog.addEventListener("click", (event) => {
    if (event.target === customDialog) {
      customDialog.close();
    }
  });
  byId("customForm").addEventListener("submit", submitCustomForm);
  byId("customCancelButton").addEventListener("click", () => customDialog.close());
  byId("schemeTabs").addEventListener("click", (event) => {
    const button = event.target.closest("button[value]");
    if (!button || !themeDraftState) {
      return;
    }
    themeDraftState.schemeMode = button.value;
    syncCustomFields();
  });
  byId("colorGrid").addEventListener("input", handleCustomColorInput);
  byId("metricGrid").addEventListener("input", handleCustomMetricInput);
  byId("metricGrid").addEventListener("focusout", normalizeCustomMetricInput);

  systemDark.addEventListener("change", () => {
    if (!draftState) {
      return;
    }
    renderPreview();
    if (byId("trialDialog").open) {
      const field = byId("trialInput");
      const value = field?.value ?? "shijian";
      renderTrialStage(value);
    }
  });
}

async function initialize() {
  appBridge = createBridge();
  buildStaticControls();
  bindEvents();
  try {
    await refreshSnapshot();
    refreshDraftStatus();
    appBridge.onEvent((event) => {
      if (event.event !== "refresh") {
        return;
      }
      refreshSnapshot()
        .then(() => setStatus("外观设置已更新。", "info"))
        .catch((error) => setStatus(`刷新失败：${error.message}`, "error"));
    });
  } catch (error) {
    byId("app").classList.remove("is-loading");
    setStatus(`读取外观设置失败：${error.message}`, "error");
  }
}

initialize();
