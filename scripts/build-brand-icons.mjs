#!/usr/bin/env node

// Regenerates every RimeFlow brand asset from a single source of truth:
// the refined "文" (v2) glyph defined below.
//
//   node scripts/build-brand-icons.mjs            # everything
//   node scripts/build-brand-icons.mjs docs       # docs/assets/branding only
//   node scripts/build-brand-icons.mjs macos      # clients/macos icns + menu-bar PDF
//   node scripts/build-brand-icons.mjs windows    # clients/windows ico
//   node scripts/build-brand-icons.mjs android    # clients/android launcher icons
//
// Requires Google Chrome (or $CHROME_BIN) for deterministic SVG -> PNG rendering
// and macOS `iconutil` for the .icns bundle.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

// --- Brand source of truth -------------------------------------------------

// Refined "文" glyph on a 1024x1024 canvas: a standalone teardrop head, two
// upward-swept arms, a pinched waist and two symmetric splayed legs.
const HEAD_PATH =
  "M 512 236 C 476 236 450 268 450 298 C 450 332 482 386 512 402 " +
  "C 542 386 574 332 574 298 C 574 268 548 236 512 236 Z";

const BODY_PATH =
  "M 512 452 C 614 452 704 410 770 332 C 788 374 780 412 742 446 " +
  "C 694 476 606 500 536 526 C 598 610 686 726 770 812 " +
  "C 666 732 562 654 512 618 C 462 654 358 732 254 812 " +
  "C 338 726 426 610 488 526 C 418 500 330 476 282 446 " +
  "C 244 412 236 374 254 332 C 320 410 410 452 512 452 Z";

const GLYPH_PATHS = [HEAD_PATH, BODY_PATH];

// The master outline is drawn with a rounded stroke so the glyph keeps the
// brush weight of the approved artwork. Without it the tapered strokes fade
// out at menu-bar sizes (22-30 px).
const GLYPH_STROKE = 26;
const GLYPH_STROKE_ATTRIBUTES = `stroke-width="${GLYPH_STROKE}" stroke-linejoin="round" stroke-linecap="round"`;

// A1 family spec, unchanged from the 2026-12-29 master.
const TILE = { x: 100, y: 100, size: 824, radius: 186 };
const LIGHT = {
  tile: ["#FFFFFF", "#ECECEF"],
  ink: ["#242428", "#0A0A0C"],
  rim: null,
  shadowOpacity: 0.2,
};
const DARK = {
  tile: ["#2E2F34", "#1A1B1F"],
  ink: ["#FFFFFF", "#DFDFE4"],
  rim: ["#FFFFFF", 0.24, 0.04],
  shadowOpacity: 0.4,
};

// --- Small geometry helpers ------------------------------------------------

function parsePath(d) {
  const tokens = d.match(/[MLCZ]|-?\d*\.?\d+/gi) ?? [];
  const commands = [];
  let current = null;
  for (const token of tokens) {
    if (/^[MLCZ]$/i.test(token)) {
      current = { command: token.toUpperCase(), numbers: [] };
      commands.push(current);
    } else {
      current.numbers.push(Number(token));
    }
  }
  return commands;
}

function cubicPoint(p0, p1, p2, p3, t) {
  const u = 1 - t;
  return [
    u * u * u * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t * t * t * p3[0],
    u * u * u * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t * t * t * p3[1],
  ];
}

function glyphBBox(paths = GLYPH_PATHS) {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const d of paths) {
    const commands = parsePath(d);
    let cursor = [0, 0];
    let start = [0, 0];
    for (const { command, numbers } of commands) {
      if (command === "M") {
        cursor = [numbers[0], numbers[1]];
        start = cursor;
      } else if (command === "C") {
        const p1 = [numbers[0], numbers[1]];
        const p2 = [numbers[2], numbers[3]];
        const p3 = [numbers[4], numbers[5]];
        for (let step = 0; step <= 64; step += 1) {
          const point = cubicPoint(cursor, p1, p2, p3, step / 64);
          minX = Math.min(minX, point[0]);
          minY = Math.min(minY, point[1]);
          maxX = Math.max(maxX, point[0]);
          maxY = Math.max(maxY, point[1]);
        }
        cursor = p3;
      } else if (command === "L") {
        cursor = [numbers[0], numbers[1]];
      } else if (command === "Z") {
        cursor = start;
      }
    }
  }
  return { minX, minY, maxX, maxY, width: maxX - minX, height: maxY - minY };
}

// Applies an affine transform to an absolute-coordinate path (M/C/L/Z only).
function transformPath(d, { scale, translateX = 0, translateY = 0 }) {
  return parsePath(d)
    .map(({ command, numbers }) => {
      if (command === "Z") return "Z";
      const out = [];
      for (let i = 0; i < numbers.length; i += 2) {
        out.push(numbers[i] * scale + translateX, numbers[i + 1] * scale + translateY);
      }
      return `${command} ${out.map((value) => Number(value.toFixed(3))).join(" ")}`;
    })
    .join(" ");
}

function round(value) {
  return Number(value.toFixed(2));
}

// --- SVG masters -----------------------------------------------------------

function glyphMarkup() {
  return GLYPH_PATHS.map((d) => `    <path d="${d}"/>`).join("\n");
}

function tileSvg(theme, { label, includeTile = true }) {
  const defs = [
    '    <linearGradient id="tile" x1="512" y1="100" x2="512" y2="924" gradientUnits="userSpaceOnUse">',
    `      <stop offset="0" stop-color="${theme.tile[0]}"/>`,
    `      <stop offset="1" stop-color="${theme.tile[1]}"/>`,
    "    </linearGradient>",
    '    <linearGradient id="ink" x1="512" y1="220" x2="512" y2="830" gradientUnits="userSpaceOnUse">',
    `      <stop offset="0" stop-color="${theme.ink[0]}"/>`,
    `      <stop offset="1" stop-color="${theme.ink[1]}"/>`,
    "    </linearGradient>",
  ];
  if (theme.rim) {
    defs.push(
      '    <linearGradient id="rim" x1="512" y1="100" x2="512" y2="924" gradientUnits="userSpaceOnUse">',
      `      <stop offset="0" stop-color="${theme.rim[0]}" stop-opacity="${theme.rim[1]}"/>`,
      '      <stop offset="0.35" stop-color="#FFFFFF" stop-opacity="0.06"/>',
      `      <stop offset="1" stop-color="#FFFFFF" stop-opacity="${theme.rim[2]}"/>`,
      "    </linearGradient>",
    );
  }
  defs.push(
    '    <filter id="lift" x="40" y="60" width="944" height="944" filterUnits="userSpaceOnUse">',
    `      <feDropShadow dx="0" dy="10" stdDeviation="15" flood-color="#000000" flood-opacity="${theme.shadowOpacity}"/>`,
    "    </filter>",
  );

  const body = [];
  if (includeTile) {
    body.push(
      `  <rect x="${TILE.x}" y="${TILE.y}" width="${TILE.size}" height="${TILE.size}" rx="${TILE.radius}" fill="url(#tile)" filter="url(#lift)"/>`,
    );
    if (theme.rim) {
      body.push(
        '  <rect x="100.5" y="100.5" width="823" height="823" rx="185.5" fill="none" stroke="url(#rim)" stroke-width="2.5"/>',
      );
    } else {
      body.push(
        '  <rect x="100.5" y="100.5" width="823" height="823" rx="185.5" fill="none" stroke="#000000" stroke-opacity="0.10" stroke-width="2"/>',
      );
    }
  }
  body.push(
    `  <g fill="url(#ink)" stroke="url(#ink)" ${GLYPH_STROKE_ATTRIBUTES} transform="translate(0,-12)">`,
    glyphMarkup(),
    "  </g>",
  );

  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024" role="img" aria-label="${label}">
  <title>${label}</title>
  <defs>
${defs.join("\n")}
  </defs>
${body.join("\n")}
</svg>
`;
}

function monoSvg() {
  const box = glyphBBox();
  const pad = 16;
  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="${round(
    box.minX - pad,
  )} ${round(box.minY - pad)} ${round(box.width + pad * 2)} ${round(box.height + pad * 2)}" role="img" aria-label="RimeFlow 流韵单色字形（「文」）">
  <title>RimeFlow 单色字形 · 「文」</title>
  <g fill="#111113" stroke="#111113" ${GLYPH_STROKE_ATTRIBUTES}>
${glyphMarkup()}
  </g>
</svg>
`;
}

// macOS input methods use a compact, template-style PDF for the menu-bar
// item. Keep its 22×16 pt canvas and the same centerline geometry as the
// app icon so the menu symbol cannot drift from the current brand glyph.
function menuBarSvg() {
  const box = glyphBBox();
  const halfStroke = GLYPH_STROKE / 2;
  const outer = {
    minX: box.minX - halfStroke,
    minY: box.minY - halfStroke,
    maxX: box.maxX + halfStroke,
    maxY: box.maxY + halfStroke,
  };
  const width = outer.maxX - outer.minX;
  const height = outer.maxY - outer.minY;
  const pageWidth = 22;
  const pageHeight = 16;
  const horizontalInset = 1;
  const verticalInset = 0.4;
  const scale = Math.min(
    (pageWidth - horizontalInset * 2) / width,
    (pageHeight - verticalInset * 2) / height,
  );
  const translateX = pageWidth / 2 - ((outer.minX + outer.maxX) / 2) * scale;
  const translateY = pageHeight / 2 - ((outer.minY + outer.maxY) / 2) * scale;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${pageWidth}" height="${pageHeight}" viewBox="0 0 ${pageWidth} ${pageHeight}" role="img" aria-label="RimeFlow 菜单栏图标（「文」）">
  <g fill="#000000" stroke="#000000" ${GLYPH_STROKE_ATTRIBUTES} transform="translate(${round(translateX)} ${round(translateY)}) scale(${Number(scale.toFixed(6))})">
${glyphMarkup()}
  </g>
</svg>`;
}

// Same glyph on the full 1024 canvas, so the Icon Composer art layers keep
// identical placement in the light, dark and tinted variants.
function monoCanvasSvg() {
  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024" role="img" aria-label="RimeFlow 流韵单色字形（「文」）">
  <title>RimeFlow 单色字形 · 「文」</title>
  <g fill="#111113" stroke="#111113" ${GLYPH_STROKE_ATTRIBUTES} transform="translate(0,-12)">
${glyphMarkup()}
  </g>
</svg>
`;
}

// --- Rendering -------------------------------------------------------------

const chromeCandidates = [
  process.env.CHROME_BIN,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].filter(Boolean);

function findChrome() {
  for (const candidate of chromeCandidates) {
    if (existsSync(candidate)) return candidate;
  }
  throw new Error(
    "Google Chrome not found. Set CHROME_BIN to a Chrome/Chromium binary to regenerate brand assets.",
  );
}

const chrome = findChrome();

function renderSvg(svg, size, outPath, { background = null, deviceScaleFactor = 1 } = {}) {
  const html = `<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;padding:0;background:${background ?? "transparent"}}
img{display:block;width:${size}px;height:${size}px}
</style></head><body><img src="file://${resolve(svg)}"></body></html>`;
  const htmlPath = `${outPath}.html`;
  writeFileSync(htmlPath, html);
  execFileSync(
    chrome,
    [
      "--headless",
      "--disable-gpu",
      "--hide-scrollbars",
      "--default-background-color=00000000",
      `--force-device-scale-factor=${deviceScaleFactor}`,
      `--screenshot=${outPath}`,
      `--window-size=${size * deviceScaleFactor},${size * deviceScaleFactor}`,
      `file://${htmlPath}`,
    ],
    { stdio: "ignore" },
  );
  rmSync(htmlPath, { force: true });
}

// --- ICO writer ------------------------------------------------------------

function buildIco(entries) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(entries.length, 4);

  const directory = Buffer.alloc(16 * entries.length);
  let offset = 6 + directory.length;
  entries.forEach((entry, index) => {
    const at = index * 16;
    directory.writeUInt8(entry.size >= 256 ? 0 : entry.size, at);
    directory.writeUInt8(entry.size >= 256 ? 0 : entry.size, at + 1);
    directory.writeUInt8(0, at + 2);
    directory.writeUInt8(0, at + 3);
    directory.writeUInt16LE(1, at + 4);
    directory.writeUInt16LE(32, at + 6);
    directory.writeUInt32LE(entry.png.length, at + 8);
    directory.writeUInt32LE(offset, at + 12);
    offset += entry.png.length;
  });

  return Buffer.concat([header, directory, ...entries.map((entry) => entry.png)]);
}

// --- Target builders -------------------------------------------------------

const docsDir = join(repoRoot, "docs/assets/branding");

function buildDocs(workDir) {
  const light = tileSvg(LIGHT, { label: "RimeFlow 流韵输入法图标 · 浅色定稿（「文」）" });
  const dark = tileSvg(DARK, { label: "RimeFlow 流韵输入法图标 · 深色定稿（「文」）" });
  writeFileSync(join(docsDir, "rimeflow-icon-light.svg"), light);
  writeFileSync(join(docsDir, "rimeflow-icon-dark.svg"), dark);
  writeFileSync(join(docsDir, "rimeflow-glyph-mono.svg"), monoSvg());

  const lightSvgPath = join(workDir, "light.svg");
  const darkSvgPath = join(workDir, "dark.svg");
  const monoSvgPath = join(workDir, "mono.svg");
  writeFileSync(lightSvgPath, light);
  writeFileSync(darkSvgPath, dark);
  writeFileSync(monoSvgPath, monoSvg());

  for (const size of [16, 24, 32, 64, 128, 1024]) {
    renderSvg(lightSvgPath, size, join(workDir, `light-${size}.png`));
    renderSvg(darkSvgPath, size, join(workDir, `dark-${size}.png`));
  }
  for (const size of [16, 32, 64]) {
    renderSvg(monoSvgPath, size, join(workDir, `mono-${size}.png`));
  }

  // macOS Icon Composer art layers: glyph only, transparent background.
  const macosAssets = join(repoRoot, "clients/macos/RimeFlow.icon/Assets");
  if (existsSync(macosAssets)) {
    const artLight = join(workDir, "art-light.svg");
    const artDark = join(workDir, "art-dark.svg");
    const artMono = join(workDir, "art-mono.svg");
    writeFileSync(
      artLight,
      tileSvg(LIGHT, { label: "RimeFlow 图标 · 浅色字形", includeTile: false }),
    );
    writeFileSync(
      artDark,
      tileSvg(DARK, { label: "RimeFlow 图标 · 深色字形", includeTile: false }),
    );
    writeFileSync(artMono, monoCanvasSvg());
    renderSvg(artLight, 1024, join(macosAssets, "art-light.png"));
    renderSvg(artDark, 1024, join(macosAssets, "art-dark.png"));
    renderSvg(artMono, 1024, join(macosAssets, "mono.png"));
  }

  return { lightSvgPath, darkSvgPath, monoSvgPath };
}

function buildMacos(workDir) {
  const macosDir = join(repoRoot, "clients/macos");
  if (!existsSync(macosDir)) return;
  const lightSvgPath = join(workDir, "light.svg");
  if (!existsSync(lightSvgPath)) {
    writeFileSync(
      lightSvgPath,
      tileSvg(LIGHT, { label: "RimeFlow 流韵输入法图标 · 浅色定稿（「文」）" }),
    );
  }

  const iconset = join(workDir, "RimeFlow.iconset");
  mkdirSync(iconset, { recursive: true });
  const entries = [
    ["icon_16x16.png", 16],
    ["icon_16x16@2x.png", 32],
    ["icon_32x32.png", 32],
    ["icon_32x32@2x.png", 64],
    ["icon_128x128.png", 128],
    ["icon_128x128@2x.png", 256],
    ["icon_256x256.png", 256],
    ["icon_256x256@2x.png", 512],
    ["icon_512x512.png", 512],
    ["icon_512x512@2x.png", 1024],
  ];
  for (const [name, size] of entries) {
    renderSvg(lightSvgPath, size, join(iconset, name));
  }
  execFileSync("iconutil", [
    "-c",
    "icns",
    iconset,
    "-o",
    join(macosDir, "resources/RimeFlow.icns"),
  ]);

  const menuHtml = join(workDir, "rimeflow-menu-icon.html");
  const menuPdf = join(workDir, "rimeflow.pdf");
  writeFileSync(
    menuHtml,
    `<!doctype html><html><head><meta charset="utf-8"><title>RimeFlow menu bar icon</title><style>
@page { size: 22pt 16pt; margin: 0; }
html, body { width: 22pt; height: 16pt; margin: 0; padding: 0; overflow: hidden; background: transparent; }
svg { display: block; width: 22pt; height: 16pt; }
</style></head><body>${menuBarSvg()}</body></html>`,
  );
  execFileSync(
    chrome,
    [
      "--headless",
      "--disable-gpu",
      "--hide-scrollbars",
      "--no-pdf-header-footer",
      `--print-to-pdf=${menuPdf}`,
      `file://${menuHtml}`,
    ],
    { stdio: "ignore" },
  );
  writeFileSync(join(macosDir, "resources/rimeflow.pdf"), readFileSync(menuPdf));
}

function buildWindows(workDir) {
  const resourceDir = join(repoRoot, "clients/windows/resource/rimeflow");
  if (!existsSync(resourceDir)) return;
  const lightSvgPath = join(workDir, "light.svg");
  if (!existsSync(lightSvgPath)) {
    writeFileSync(
      lightSvgPath,
      tileSvg(LIGHT, { label: "RimeFlow 流韵输入法图标 · 浅色定稿（「文」）" }),
    );
  }

  const sizes = [16, 24, 32, 48, 64, 128, 256];
  const entries = sizes.map((size) => {
    const pngPath = join(workDir, `win-${size}.png`);
    renderSvg(lightSvgPath, size, pngPath);
    return { size, png: readFileSync(pngPath) };
  });
  const ico = buildIco(entries);
  writeFileSync(join(resourceDir, "weasel.ico"), ico);
  writeFileSync(join(resourceDir, "zh.ico"), ico);
}

function buildAndroid(workDir) {
  const resDir = join(repoRoot, "clients/android/app/src/main/res");
  if (!existsSync(resDir)) return;
  const lightSvgPath = join(workDir, "light.svg");
  if (!existsSync(lightSvgPath)) {
    writeFileSync(
      lightSvgPath,
      tileSvg(LIGHT, { label: "RimeFlow 流韵输入法图标 · 浅色定稿（「文」）" }),
    );
  }

  const densities = [
    ["mdpi", 48],
    ["hdpi", 72],
    ["xhdpi", 96],
    ["xxhdpi", 144],
    ["xxxhdpi", 192],
  ];
  for (const [density, size] of densities) {
    const dir = join(resDir, `mipmap-${density}`);
    mkdirSync(dir, { recursive: true });
    renderSvg(lightSvgPath, size, join(dir, "ic_app_icon.png"));
    renderSvg(lightSvgPath, size, join(dir, "ic_app_icon_round.png"));
  }

  // Adaptive icon foreground: the glyph alone, centred inside the 108dp
  // viewport and scaled to stay inside the 66dp guaranteed-visible zone.
  const box = glyphBBox();
  const padded = {
    width: box.width + GLYPH_STROKE,
    height: box.height + GLYPH_STROKE,
  };
  const scale = 66 / Math.max(padded.width, padded.height);
  const centerX = (box.minX + box.maxX) / 2;
  const centerY = (box.minY + box.maxY) / 2;
  const translateX = 54 - centerX * scale;
  const translateY = 54 - centerY * scale;
  const strokeWidth = Number((GLYPH_STROKE * scale).toFixed(3));
  const foreground = `<?xml version="1.0" encoding="utf-8"?>

<!--
  ~ SPDX-FileCopyrightText: 2015 - 2025 Rime community
  ~ SPDX-License-Identifier: GPL-3.0-or-later
  -->

<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
${GLYPH_PATHS.map(
  (d) =>
    `  <path android:pathData="${transformPath(d, {
      scale,
      translateX,
      translateY,
    })}" android:fillColor="#000000" android:strokeColor="#000000" android:strokeWidth="${strokeWidth}" android:strokeLineJoin="round"/>`,
).join("\n")}
</vector>
`;
  writeFileSync(join(resDir, "drawable/ic_app_icon_foreground.xml"), foreground);
}

function buildPreview(workDir, svgPaths) {
  const previewPath = join(docsDir, "rimeflow-icon-final-preview.png");
  const oldLight = join(workDir, "old-light.svg");
  const oldSvg = execFileSync(
    "git",
    ["show", "HEAD:docs/assets/branding/rimeflow-icon-light.svg"],
    { cwd: repoRoot, stdio: ["ignore", "pipe", "ignore"] },
  );
  writeFileSync(oldLight, oldSvg);

  const row = (label, files) =>
    `<div class="row"><div class="label">${label}</div>${files
      .map((file) => `<img src="file://${file}">`)
      .join("")}</div>`;

  const rowSized = (label, files, size) =>
    `<div class="row"><div class="label">${label}</div>${files
      .map((file) => `<img src="file://${file}" width="${size}" height="${size}">`)
      .join("")}</div>`;

  const html = `<!doctype html><html><head><meta charset="utf-8"><style>
body{margin:0;background:#F5F5F7;font:14px/1.5 -apple-system,"PingFang SC","Helvetica Neue",sans-serif;color:#1D1D1F}
.wrap{padding:36px 44px}
h1{font-size:26px;margin:0 0 4px}
p.sub{margin:0 0 28px;color:#6E6E73}
.row{display:flex;align-items:flex-end;gap:26px;margin-bottom:26px}
.label{width:120px;color:#6E6E73;font-size:13px}
.row img{display:block}
</style></head><body><div class="wrap">
<h1>RimeFlow 品牌图标 v2 ·「文」</h1>
<p class="sub">旧版（甲骨文「文」）→ 新版（第二版「文」设计稿精修）：独立水滴形头部 · 舒展上扬的双臂 · 收腰 · 对称展开的双腿</p>
${rowSized("新旧对比", [oldLight, svgPaths.lightSvgPath], 220)}
${rowSized("浅色 / 深色", [svgPaths.lightSvgPath, svgPaths.darkSvgPath], 220)}
${row(
  "尺寸验证",
  [16, 24, 32, 64, 128].map((size) => join(workDir, `light-${size}.png`)),
)}
${row("菜单栏 / 托盘", [16, 32, 64].map((size) => join(workDir, `mono-${size}.png`)))}
</div></body></html>`;
  const htmlPath = join(workDir, "preview.html");
  writeFileSync(htmlPath, html);
  execFileSync(
    chrome,
    [
      "--headless",
      "--disable-gpu",
      "--hide-scrollbars",
      "--force-device-scale-factor=1",
      `--screenshot=${previewPath}`,
      "--window-size=1400,960",
      `file://${htmlPath}`,
    ],
    { stdio: "ignore" },
  );
}

// --- Entry point -----------------------------------------------------------

const targets = process.argv.slice(2);
const runAll = targets.length === 0;
const should = (name) => runAll || targets.includes(name);

const workDir = mkdtempSync(join(tmpdir(), "rimeflow-brand-"));
try {
  const svgPaths = buildDocs(workDir);
  if (should("macos")) buildMacos(workDir);
  if (should("windows")) buildWindows(workDir);
  if (should("android")) buildAndroid(workDir);
  if (should("preview")) buildPreview(workDir, svgPaths);
  console.log("brand assets regenerated");
} finally {
  rmSync(workDir, { recursive: true, force: true });
}
