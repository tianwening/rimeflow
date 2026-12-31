import test from "node:test";
import assert from "node:assert/strict";

import { createMockBridge } from "../src/mock.js";

function customPayload(sourceThemeId, title) {
  const scheme = {
    back: "#faf8f5",
    accent: "#915c45",
    candidateText: "#2d2622",
    selectedText: "#fffaf6",
    border: "#e4d9d2",
    radius: 15,
    borderHeight: 2,
    borderWidth: 1,
    fontPoint: 18,
  };
  return {
    sourceThemeId,
    title,
    light: scheme,
    dark: { ...scheme, back: "#211d1b", accent: "#e0a587", candidateText: "#f2e9e3", selectedText: "#24140e" },
  };
}

test("mock bridge applies and persists appearance state in memory", async () => {
  const bridge = createMockBridge();
  const initial = await bridge.request("getState");
  assert.equal(initial.appearanceMode, "system");
  assert.equal(initial.layout, "horizontal");
  assert.equal(initial.selectedThemeId, "builtin:ink");

  const result = await bridge.request("apply", {
    draft: {
      appearanceMode: "dark",
      layout: "vertical",
      pageSize: 9,
      themeId: "builtin:sea",
      style: { fontFace: "Menlo", fontPoint: 20 },
    },
  });
  assert.equal(result.state.appearanceMode, "dark");
  assert.equal(result.state.layout, "vertical");
  assert.equal(result.state.pageSize, 9);
  assert.equal(result.state.selectedThemeId, "builtin:sea");
  assert.equal(result.state.appliedThemeId, "builtin:sea");
  assert.equal(result.state.style.fontFace, "Menlo");
  assert.equal(result.state.style.fontPoint, 20);
});

test("mock bridge creates, updates, and deletes user themes", async () => {
  const bridge = createMockBridge();
  const created = await bridge.request(
    "createTheme",
    customPayload("builtin:ink", "测试皮肤"),
  );
  assert.match(created.createdThemeId, /^user:demo-/);

  let state = await bridge.request("getState");
  let themeRecord = state.themes.find((item) => item.id === created.createdThemeId);
  assert.equal(themeRecord.title, "测试皮肤");
  assert.equal(themeRecord.light.radius, 15);
  assert.equal(themeRecord.dark.accent, "#e0a587");

  const update = customPayload("builtin:ink", "测试皮肤 2");
  update.themeId = created.createdThemeId;
  update.light.radius = 21;
  const updated = await bridge.request("updateTheme", update);
  assert.equal(updated.updatedThemeId, created.createdThemeId);
  state = await bridge.request("getState");
  themeRecord = state.themes.find((item) => item.id === created.createdThemeId);
  assert.equal(themeRecord.title, "测试皮肤 2");
  assert.equal(themeRecord.light.radius, 21);

  await bridge.request("apply", {
    draft: {
      appearanceMode: "light",
      layout: "horizontal",
      pageSize: 7,
      themeId: created.createdThemeId,
      style: { fontFace: "PingFangSC-Medium", fontPoint: 16 },
    },
  });
  const deleted = await bridge.request("deleteTheme", { themeId: created.createdThemeId });
  assert.equal(deleted.cancelled, false);
  assert.notEqual(deleted.state.selectedThemeId, created.createdThemeId);
  assert.equal(deleted.state.selectedThemeId, "builtin:ink");
});

test("mock bridges keep independent state", async () => {
  const first = createMockBridge();
  const second = createMockBridge();
  await first.request("apply", {
    draft: {
      appearanceMode: "dark",
      layout: "vertical",
      pageSize: 8,
      themeId: "builtin:jade",
      style: { fontFace: "PingFangSC-Medium", fontPoint: 16 },
    },
  });
  const secondState = await second.request("getState");
  assert.equal(secondState.appearanceMode, "system");
  assert.equal(secondState.selectedThemeId, "builtin:ink");
});
