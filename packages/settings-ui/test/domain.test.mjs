import test from "node:test";
import assert from "node:assert/strict";

import {
  baselineFromSnapshot,
  clampNumber,
  contrastTextFor,
  customSchemeFromTheme,
  draftFromSnapshot,
  isDraftDirty,
  normalizeHex,
  normalizeSnapshot,
  pageCount,
  schemePayload,
  validateThemeDraft,
} from "../src/domain.js";

test("normalizeHex accepts common color forms", () => {
  assert.equal(normalizeHex("#ABC"), "#aabbcc");
  assert.equal(normalizeHex("0xFF336699"), "#336699");
  assert.equal(normalizeHex("bad-value", "#123456"), "#123456");
});

test("clampNumber rounds and respects bounds", () => {
  assert.equal(clampNumber(13.6, 0, 24, 13), 14);
  assert.equal(clampNumber(-4, 0, 24, 13), 0);
  assert.equal(clampNumber(30, 0, 24, 13), 24);
  assert.equal(clampNumber("not-a-number", 0, 24, 13), 13);
});

test("normalizeSnapshot repairs missing and invalid fields", () => {
  const snapshot = normalizeSnapshot({
    platform: "macos",
    appearanceMode: "neon",
    layout: "grid",
    pageSize: 99,
    selectedThemeId: "missing",
    themes: [
      {
        id: "builtin:one",
        title: "One",
        origin: "builtIn",
        light: { back: "#ABC", accent: "invalid", radius: 80, borderWidth: -2 },
        dark: {},
      },
    ],
    style: {
      fontFace: "Missing Font",
      fontPoint: 40,
      fontOptions: [{ title: "Demo", value: "Demo Font" }],
    },
  });
  assert.equal(snapshot.platform, "macos");
  assert.equal(snapshot.appearanceMode, "system");
  assert.equal(snapshot.layout, "horizontal");
  assert.equal(snapshot.pageSize, 9);
  assert.equal(snapshot.selectedThemeId, "builtin:one");
  assert.equal(snapshot.appliedThemeId, "builtin:one");
  assert.equal(snapshot.style.fontFace, "Demo Font");
  assert.equal(snapshot.style.fontPoint, 28);
  assert.equal(snapshot.themes[0].light.back, "#aabbcc");
  assert.equal(snapshot.themes[0].light.accent, "#347ff0");
  assert.equal(snapshot.themes[0].light.radius, 24);
  assert.equal(snapshot.themes[0].light.borderWidth, 0);
});

test("draft dirtiness tracks common settings but not page navigation", () => {
  const snapshot = normalizeSnapshot({
    themes: [{ id: "builtin:a", title: "A", origin: "builtIn" }],
    style: { fontOptions: [{ title: "A", value: "FontA" }], fontFace: "FontA" },
  });
  const baseline = baselineFromSnapshot(snapshot);
  const draft = draftFromSnapshot(snapshot);
  assert.equal(isDraftDirty(draft, baseline), false);
  assert.equal(isDraftDirty(draft, baseline, true), true);
  draft.layout = "vertical";
  assert.equal(isDraftDirty(draft, baseline), true);
  draft.layout = baseline.layout;
  draft.style.fontPoint = 20;
  assert.equal(isDraftDirty(draft, baseline), true);
});

test("validateThemeDraft rejects empty names and out-of-range values", () => {
  const validScheme = schemePayload({});
  assert.equal(validateThemeDraft("", validScheme, validScheme).ok, false);
  assert.equal(validateThemeDraft("测试", validScheme, validScheme).ok, true);
  assert.equal(
    validateThemeDraft("测试", { ...validScheme, radius: 99 }, validScheme).ok,
    false,
  );
  assert.equal(
    validateThemeDraft("测试", validScheme, { ...validScheme, back: "red" }).ok,
    false,
  );
});

test("customSchemeFromTheme and schemePayload return normalized editable data", () => {
  const source = customSchemeFromTheme(
    {
      light: {
        back: "#fff",
        accent: "#123456",
        candidateText: "#111",
        selectedText: "#eee",
        border: "#ccc",
        radius: 18,
        borderHeight: 2,
        borderWidth: 3,
        fontPoint: 19,
        label: "#777",
      },
    },
    "light",
    { fontPoint: 16 },
  );
  assert.deepEqual(schemePayload(source), {
    back: "#ffffff",
    accent: "#123456",
    candidateText: "#111111",
    selectedText: "#eeeeee",
    border: "#cccccc",
    radius: 18,
    borderHeight: 2,
    borderWidth: 3,
    fontPoint: 19,
  });
});

test("pagination and contrast helper have stable behavior", () => {
  assert.equal(pageCount(0), 1);
  assert.equal(pageCount(6), 1);
  assert.equal(pageCount(7), 2);
  assert.equal(contrastTextFor("#ffffff"), "#151721");
  assert.equal(contrastTextFor("#000000"), "#ffffff");
});
