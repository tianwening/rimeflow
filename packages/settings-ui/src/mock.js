import { normalizeSnapshot } from "./domain.js";

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

const fontOptions = [
  {
    title: "苹方 · 中黑（macOS）",
    value: "PingFangSC-Medium",
    previewFamily: '"PingFang SC", "Hiragino Sans GB", sans-serif',
  },
  {
    title: "微软雅黑 UI（Windows）",
    value: "Microsoft YaHei UI",
    previewFamily: '"Microsoft YaHei UI", "Microsoft YaHei", sans-serif',
  },
  {
    title: "系统字体",
    value: ".AppleSystemUIFont",
    previewFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif',
  },
  {
    title: "宋体",
    value: "SimSun",
    previewFamily: '"Songti SC", SimSun, serif',
  },
  {
    title: "等宽字体",
    value: "Menlo",
    previewFamily: 'Menlo, Consolas, monospace',
  },
];

function scheme(
  back,
  accent,
  candidateText,
  selectedText,
  border,
  label,
  comment,
  overrides = {},
) {
  return {
    back,
    accent,
    candidateText,
    selectedText,
    border,
    label,
    comment,
    radius: 13,
    borderHeight: 1,
    borderWidth: 1,
    fontPoint: 16,
    ...overrides,
  };
}

function theme(id, title, detail, origin, light, dark) {
  return {
    id,
    title,
    detail,
    origin,
    isUser: origin === "user",
    light,
    dark,
  };
}

const initialThemes = [
  theme(
    "builtin:ink",
    "宣纸 / 墨夜",
    "默认推荐 · 温润纸感，朱砂点睛",
    "builtIn",
    scheme("#F7FCFF", "#3040AD", "#1F2429", "#F4F9FF", "#CCDBE4", "#5D6E7A", "#6D7D8A"),
    scheme("#1C1F21", "#657BDE", "#DCE8F1", "#111525", "#2E353B", "#8694A0", "#909DA7"),
  ),
  theme(
    "builtin:sea",
    "海盐 / 深海",
    "冷白海雾，清透蓝调",
    "builtIn",
    scheme("#FCFAF7", "#B7781C", "#3A2D1F", "#FFFFFF", "#ECE2D5", "#877561", "#92826D"),
    scheme("#2F2315", "#E6B759", "#F8F1E7", "#281D0D", "#54422C", "#B9A78F", "#C5B6A2"),
  ),
  theme(
    "builtin:jade",
    "青岚 / 松夜",
    "竹白松绿，清新耐看",
    "builtIn",
    scheme("#F3FAF8", "#5E7B27", "#2B3525", "#FFFFFF", "#CFE2D7", "#667662", "#6F806D"),
    scheme("#1F2517", "#A2C970", "#E9F1E6", "#18200E", "#38412B", "#9BAB93", "#AFBCA7"),
  ),
  theme(
    "builtin:sunset",
    "霞光 / 暮紫",
    "杏桃玫瑰，暮紫夜色",
    "builtIn",
    scheme("#F5F8FF", "#5B41B5", "#2D2738", "#FAF8FF", "#D3D8EE", "#726A82", "#746F80"),
    scheme("#261A21", "#A28BE3", "#F5EAF2", "#1F142B", "#442E3A", "#B398A9", "#C0A9B7"),
  ),
  theme(
    "builtin:native_blue",
    "原生蓝 / 暗夜蓝",
    "系统原生蓝，明暗成对",
    "builtIn",
    scheme("#F7F7F7", "#FF7A00", "#1F1D1D", "#FFFFFF", "#CCC9C9", "#5E5A5A", "#736E6E"),
    scheme("#000000", "#FF840A", "#FFFFFF", "#FFFFFF", "#3C3A3A", "#BDB8B8", "#BDB8B8", {
      borderWidth: 0,
    }),
  ),
  theme(
    "user:rain.yaml",
    "雨青",
    "我的主题 · rain.yaml",
    "user",
    scheme("#F5F9FA", "#46828A", "#24353A", "#F7FCFD", "#D4E1E4", "#66797D", "#758A8E", {
      radius: 14,
    }),
    scheme("#1B2426", "#8CD4DF", "#E7F1F3", "#142326", "#314246", "#9BB0B4", "#AABEC1", {
      radius: 14,
    }),
  ),
  theme(
    "user:camellia.yaml",
    "山茶",
    "我的主题 · camellia.yaml",
    "user",
    scheme("#FFF8F5", "#BF5830", "#38272D", "#FFF9F6", "#EED8D3", "#826A72", "#806F74"),
    scheme("#211A26", "#F0A27A", "#F2EAF5", "#2B141F", "#3A2E44", "#A998B3", "#B7A9C0"),
  ),
  theme(
    "user:mist.yaml",
    "雾紫",
    "我的主题 · mist.yaml",
    "user",
    scheme("#FAF7FC", "#8566AE", "#2D2637", "#FCFAFF", "#E1D9EA", "#766C83", "#81788D"),
    scheme("#1E1927", "#C9B0EB", "#F0EAF7", "#20142F", "#382F47", "#ABA0BA", "#B8AEC6"),
  ),
];

function mergeSchemeEdits(base, edits) {
  return {
    ...base,
    back: edits.back,
    accent: edits.accent,
    candidateText: edits.candidateText,
    selectedText: edits.selectedText,
    border: edits.border,
    radius: edits.radius,
    borderHeight: edits.borderHeight,
    borderWidth: edits.borderWidth,
    fontPoint: edits.fontPoint,
  };
}

export function createMockBridge() {
  let catalogThemes = clone(initialThemes);
  const issues = [];
  const persisted = normalizeSnapshot({
    platform: "web",
    capabilities: {
      createTheme: true,
      editTheme: true,
      deleteTheme: true,
      batchManage: true,
      openFolder: true,
      advanced: true,
      trialPreview: true,
    },
    appearanceMode: "system",
    layout: "horizontal",
    pageSize: 7,
    selectedThemeId: "builtin:ink",
    appliedThemeId: "builtin:ink",
    style: {
      fontFace: "PingFangSC-Medium",
      fontPoint: 16,
      labelFontPoint: 14,
      commentFontPoint: 16,
      fontOptions,
    },
    themes: catalogThemes,
    issues,
  });
  let nextThemeSequence = 1;

  function buildSnapshot() {
    return normalizeSnapshot({
      ...clone(persisted),
      themes: clone(catalogThemes),
      issues: clone(issues),
    });
  }

  function themeFromPayload(params, existing) {
    const source =
      existing
      ?? catalogThemes.find((item) => item.id === params.sourceThemeId)
      ?? catalogThemes[0];
    const id =
      existing?.id
      ?? `user:demo-${nextThemeSequence}.yaml`;
    nextThemeSequence += 1;
    return {
      id,
      title: String(params.title || "").trim(),
      detail: `我的主题 · ${id.replace(/^user:/, "")}`,
      origin: "user",
      isUser: true,
      light: mergeSchemeEdits(source.light, params.light),
      dark: mergeSchemeEdits(source.dark, params.dark),
    };
  }

  function firstBuiltIn() {
    return catalogThemes.find((item) => item.origin === "builtIn") ?? catalogThemes[0];
  }

  return {
    isNative: false,
    platform: "web",
    async request(method, params = {}) {
      switch (method) {
        case "getState":
          return buildSnapshot();
        case "getDefaults":
          return {
            appearanceMode: "system",
            layout: "horizontal",
            pageSize: 7,
            themeId: firstBuiltIn()?.id ?? "",
            style: { fontFace: "PingFangSC-Medium", fontPoint: 16 },
          };
        case "apply": {
          const draft = params.draft ?? {};
          persisted.appearanceMode = draft.appearanceMode ?? persisted.appearanceMode;
          persisted.layout = draft.layout ?? persisted.layout;
          persisted.pageSize = draft.pageSize ?? persisted.pageSize;
          persisted.selectedThemeId = draft.themeId ?? persisted.selectedThemeId;
          persisted.appliedThemeId = persisted.selectedThemeId;
          if (draft.style?.fontFace) {
            persisted.style.fontFace = draft.style.fontFace;
          }
          if (Number.isFinite(Number(draft.style?.fontPoint))) {
            persisted.style.fontPoint = Number(draft.style.fontPoint);
          }
          return { state: buildSnapshot() };
        }
        case "createTheme": {
          const created = themeFromPayload(params);
          catalogThemes.push(created);
          return {
            themes: clone(catalogThemes),
            issues: clone(issues),
            createdThemeId: created.id,
          };
        }
        case "updateTheme": {
          const index = catalogThemes.findIndex((item) => item.id === params.themeId);
          if (index < 0) {
            throw new Error("找不到要编辑的自定义皮肤。");
          }
          const updated = themeFromPayload(params, catalogThemes[index]);
          catalogThemes[index] = updated;
          return {
            themes: clone(catalogThemes),
            issues: clone(issues),
            updatedThemeId: updated.id,
          };
        }
        case "deleteTheme": {
          const index = catalogThemes.findIndex((item) => item.id === params.themeId);
          if (index < 0) {
            throw new Error("找不到要删除的自定义皮肤。");
          }
          catalogThemes.splice(index, 1);
          const deletedWasApplied =
            persisted.appliedThemeId === params.themeId ||
            persisted.selectedThemeId === params.themeId;
          if (deletedWasApplied) {
            const fallback = firstBuiltIn();
            persisted.appliedThemeId = fallback?.id ?? "";
            persisted.selectedThemeId = fallback?.id ?? "";
          }
          return { cancelled: false, state: buildSnapshot() };
        }
        case "manageThemes":
          return { opened: true, state: buildSnapshot() };
        case "openFolder":
        case "openAdvanced":
          return { ok: true, demo: true };
        default:
          throw new Error(`不支持的操作：${method}`);
      }
    },
    onEvent() {
      return () => {};
    },
  };
}
