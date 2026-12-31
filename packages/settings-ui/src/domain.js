export const PAGE_SIZES = [3, 4, 5, 6, 7, 8, 9];
export const PAGE_SIZE_DEFAULT = 7;
export const SKINS_PER_PAGE = 6;

export const COLOR_FIELDS = [
  { key: "back", label: "背景色" },
  { key: "accent", label: "选中背景" },
  { key: "candidateText", label: "候选文字" },
  { key: "selectedText", label: "选中文字" },
  { key: "border", label: "边框颜色" },
];

export const METRIC_FIELDS = [
  { key: "radius", label: "圆角", min: 0, max: 24, fallback: 13 },
  { key: "borderHeight", label: "边框高", min: 0, max: 8, fallback: 1 },
  { key: "borderWidth", label: "边框宽", min: 0, max: 8, fallback: 1 },
  { key: "fontPoint", label: "字号", min: 12, max: 28, fallback: 16 },
];

const APPEARANCE_MODES = new Set(["system", "light", "dark"]);
const LAYOUTS = new Set(["horizontal", "vertical"]);
const HEX_PATTERN = /^#[0-9a-f]{6}$/i;

export function clampNumber(value, min, max, fallback) {
  const number = Number(value);
  if (!Number.isFinite(number)) {
    return fallback;
  }
  return Math.max(min, Math.min(max, Math.round(number)));
}

export function normalizeHex(value, fallback = "#ffffff") {
  let raw = String(value ?? "").trim();
  if (raw.startsWith("#")) {
    raw = raw.slice(1);
  } else if (/^0x/i.test(raw)) {
    raw = raw.slice(2);
    if (raw.length === 8) {
      raw = raw.slice(2);
    }
  }
  if (/^[0-9a-f]{3}$/i.test(raw)) {
    raw = raw
      .split("")
      .map((part) => part + part)
      .join("");
  }
  return HEX_PATTERN.test(`#${raw}`) ? `#${raw.toLowerCase()}` : fallback;
}

export function normalizeScheme(source, style = {}) {
  const fallbackFont = clampNumber(style.fontPoint, 12, 28, 16);
  return {
    back: normalizeHex(source?.back, "#ffffff"),
    accent: normalizeHex(source?.accent, "#347ff0"),
    candidateText: normalizeHex(source?.candidateText, "#20232c"),
    selectedText: normalizeHex(source?.selectedText, "#ffffff"),
    border: normalizeHex(source?.border, "#d0d5dd"),
    label: normalizeHex(source?.label, "#6b7280"),
    comment: normalizeHex(source?.comment, "#8a94a6"),
    radius: clampNumber(source?.radius, 0, 24, 13),
    borderHeight: clampNumber(source?.borderHeight, 0, 8, 1),
    borderWidth: clampNumber(source?.borderWidth, 0, 8, 1),
    fontPoint: clampNumber(source?.fontPoint, 12, 28, fallbackFont),
  };
}

export function normalizeFontOptions(source, fallbackFace) {
  const options = Array.isArray(source)
    ? source
        .map((item) => ({
          title: String(item?.title ?? "").trim(),
          value: String(item?.value ?? "").trim(),
          previewFamily: String(item?.previewFamily ?? "").trim(),
        }))
        .filter((item) => item.title && item.value)
    : [];
  if (options.length === 0) {
    const value = String(fallbackFace || "sans-serif");
    options.push({
      title: value,
      value,
      previewFamily: `"PingFang SC", "Microsoft YaHei UI", "Microsoft YaHei", sans-serif`,
    });
  }
  for (const option of options) {
    if (!option.previewFamily) {
      option.previewFamily = `"${option.value.replaceAll('"', "")}", sans-serif`;
    }
  }
  return options;
}

export function normalizeStyle(raw = {}) {
  const fontOptions = normalizeFontOptions(raw.fontOptions, raw.fontFace);
  const requestedFace = String(raw.fontFace || "").trim();
  const fontFace = fontOptions.some((item) => item.value === requestedFace)
    ? requestedFace
    : fontOptions[0].value;
  return {
    fontFace,
    fontPoint: clampNumber(raw.fontPoint, 12, 28, 16),
    labelFontPoint: clampNumber(raw.labelFontPoint, 9, 22, 14),
    commentFontPoint: clampNumber(raw.commentFontPoint, 9, 22, 16),
    candidateFormat: String(raw.candidateFormat ?? ""),
    fontOptions,
  };
}

export function normalizeTheme(raw, style) {
  const origin = ["builtIn", "user", "protectedExternal"].includes(raw?.origin)
    ? raw.origin
    : "builtIn";
  return {
    id: String(raw?.id ?? ""),
    title: String(raw?.title ?? "未命名皮肤"),
    detail: String(raw?.detail ?? ""),
    origin,
    isUser: raw?.isUser === true || origin === "user",
    light: normalizeScheme(raw?.light, style),
    dark: normalizeScheme(raw?.dark, style),
  };
}

function normalizeIssues(raw) {
  if (!Array.isArray(raw)) {
    return [];
  }
  return raw
    .map((item) => ({
      file: String(item?.file ?? ""),
      message: String(item?.message ?? "").trim(),
    }))
    .filter((item) => item.message);
}

export function normalizeSnapshot(raw = {}) {
  const style = normalizeStyle(raw.style);
  const themes = Array.isArray(raw.themes)
    ? raw.themes.map((theme) => normalizeTheme(theme, style)).filter((theme) => theme.id)
    : [];
  const requestedSelected = String(raw.selectedThemeId || raw.appliedThemeId || "");
  const selectedThemeId = themes.some((theme) => theme.id === requestedSelected)
    ? requestedSelected
    : themes[0]?.id ?? "";
  const requestedApplied = String(raw.appliedThemeId || "");
  const appliedThemeId = themes.some((theme) => theme.id === requestedApplied)
    ? requestedApplied
    : selectedThemeId;
  const capabilities = {
    createTheme: true,
    editTheme: true,
    deleteTheme: true,
    batchManage: true,
    openFolder: true,
    advanced: true,
    trialPreview: true,
    ...(raw.capabilities && typeof raw.capabilities === "object"
      ? raw.capabilities
      : {}),
  };
  return {
    platform: ["macos", "windows", "web"].includes(raw.platform)
      ? raw.platform
      : "web",
    capabilities,
    appearanceMode: APPEARANCE_MODES.has(raw.appearanceMode)
      ? raw.appearanceMode
      : "system",
    layout: LAYOUTS.has(raw.layout) ? raw.layout : "horizontal",
    pageSize: clampNumber(raw.pageSize, 3, 9, PAGE_SIZE_DEFAULT),
    selectedThemeId,
    appliedThemeId,
    style,
    themes,
    issues: normalizeIssues(raw.issues),
  };
}

export function baselineFromSnapshot(snapshot) {
  return {
    appearanceMode: snapshot.appearanceMode,
    layout: snapshot.layout,
    pageSize: snapshot.pageSize,
    selectedThemeId: snapshot.selectedThemeId,
    style: {
      fontFace: snapshot.style.fontFace,
      fontPoint: snapshot.style.fontPoint,
    },
  };
}

export function draftFromSnapshot(snapshot) {
  return {
    appearanceMode: snapshot.appearanceMode,
    layout: snapshot.layout,
    pageSize: snapshot.pageSize,
    selectedThemeId: snapshot.selectedThemeId,
    style: {
      fontFace: snapshot.style.fontFace,
      fontPoint: snapshot.style.fontPoint,
    },
  };
}

export function isDraftDirty(draft, baseline, themeDirty = false) {
  if (themeDirty) {
    return true;
  }
  return (
    draft.appearanceMode !== baseline.appearanceMode ||
    draft.layout !== baseline.layout ||
    draft.pageSize !== baseline.pageSize ||
    draft.selectedThemeId !== baseline.selectedThemeId ||
    draft.style.fontFace !== baseline.style.fontFace ||
    draft.style.fontPoint !== baseline.style.fontPoint
  );
}

export function customSchemeFromTheme(theme, appearance, style) {
  const source = theme?.[appearance] ?? {};
  return {
    back: normalizeHex(source.back, "#ffffff"),
    accent: normalizeHex(source.accent, "#347ff0"),
    candidateText: normalizeHex(source.candidateText, "#20232c"),
    selectedText: normalizeHex(source.selectedText, "#ffffff"),
    border: normalizeHex(source.border, "#d0d5dd"),
    radius: clampNumber(source.radius, 0, 24, 13),
    borderHeight: clampNumber(source.borderHeight, 0, 8, 1),
    borderWidth: clampNumber(source.borderWidth, 0, 8, 1),
    fontPoint: clampNumber(source.fontPoint, 12, 28, style.fontPoint),
  };
}

export function schemePayload(scheme) {
  return {
    back: normalizeHex(scheme?.back, "#ffffff"),
    accent: normalizeHex(scheme?.accent, "#347ff0"),
    candidateText: normalizeHex(scheme?.candidateText, "#20232c"),
    selectedText: normalizeHex(scheme?.selectedText, "#ffffff"),
    border: normalizeHex(scheme?.border, "#d0d5dd"),
    radius: clampNumber(scheme?.radius, 0, 24, 13),
    borderHeight: clampNumber(scheme?.borderHeight, 0, 8, 1),
    borderWidth: clampNumber(scheme?.borderWidth, 0, 8, 1),
    fontPoint: clampNumber(scheme?.fontPoint, 12, 28, 16),
  };
}

export function validateThemeDraft(title, light, dark) {
  const cleanTitle = String(title ?? "").trim();
  if (!cleanTitle) {
    return { ok: false, error: "请输入皮肤名称。" };
  }
  if (Array.from(cleanTitle).length > 80) {
    return { ok: false, error: "皮肤名称不能超过 80 个字符。" };
  }
  for (const [modeLabel, scheme] of [
    ["浅色", light],
    ["深色", dark],
  ]) {
    for (const field of COLOR_FIELDS) {
      if (!HEX_PATTERN.test(String(scheme?.[field.key] ?? ""))) {
        return { ok: false, error: `${modeLabel}方案的「${field.label}」不是有效颜色。` };
      }
    }
    for (const field of METRIC_FIELDS) {
      const value = Number(scheme?.[field.key]);
      if (
        !Number.isFinite(value) ||
        value < field.min ||
        value > field.max ||
        Math.round(value) !== value
      ) {
        return {
          ok: false,
          error: `${modeLabel}方案的「${field.label}」需在 ${field.min}–${field.max} 之间。`,
        };
      }
    }
  }
  return { ok: true, title: cleanTitle };
}

export function pageCount(total, perPage = SKINS_PER_PAGE) {
  return Math.max(1, Math.ceil(Math.max(0, total) / perPage));
}

export function contrastTextFor(hex) {
  const value = normalizeHex(hex, "#ffffff").slice(1);
  const red = Number.parseInt(value.slice(0, 2), 16);
  const green = Number.parseInt(value.slice(2, 4), 16);
  const blue = Number.parseInt(value.slice(4, 6), 16);
  return red * 0.3 + green * 0.59 + blue * 0.11 > 151 ? "#151721" : "#ffffff";
}
