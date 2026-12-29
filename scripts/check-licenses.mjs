#!/usr/bin/env node

import { createHash } from "node:crypto";
import {
  existsSync,
  readFileSync,
  readdirSync,
  statSync,
} from "node:fs";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const resourceDirArgIndex = process.argv.indexOf("--resource-dir");
const resourceDir =
  resourceDirArgIndex >= 0 ? resolve(process.argv[resourceDirArgIndex + 1] || "") : "";

const checks = [
  ["clients/windows/LICENSE.txt", /GNU GENERAL PUBLIC LICENSE/i],
  ["clients/windows/librime/LICENSE", /Redistribution and use in source and binary forms/i],
  ["clients/macos/LICENSE.txt", /GNU GENERAL PUBLIC LICENSE/i],
  ["clients/macos/librime/LICENSE", /Redistribution and use in source and binary forms/i],
  ["clients/android/LICENSE", /GNU GENERAL PUBLIC LICENSE/i],
  [
    "clients/android/app/src/main/jni/librime/LICENSE",
    /Redistribution and use in source and binary forms/i,
  ],
  ["server/LICENSE", /GNU AFFERO GENERAL PUBLIC LICENSE/i],
  ["LICENSE", /Apache License/i],
];

let failures = 0;

function fail(message) {
  console.error(message);
  failures += 1;
}

for (const [relativePath, pattern] of checks) {
  const absolutePath = resolve(root, relativePath);
  if (!existsSync(absolutePath)) {
    fail(`missing license file: ${relativePath}`);
    continue;
  }

  const text = readFileSync(absolutePath, "utf8");
  if (!pattern.test(text)) {
    fail(`unexpected license text: ${relativePath}`);
  } else {
    console.log(`ok: ${relativePath}`);
  }
}

function requireFile(relativePath) {
  const absolutePath = resolve(root, relativePath);
  if (!existsSync(absolutePath) || !statSync(absolutePath).isFile()) {
    fail(`missing required compliance file: ${relativePath}`);
    return null;
  }
  console.log(`ok: ${relativePath}`);
  return absolutePath;
}

function requireText(relativePath, pattern, description) {
  const absolutePath = requireFile(relativePath);
  if (!absolutePath) return;
  if (!pattern.test(readFileSync(absolutePath, "utf8"))) {
    fail(`${relativePath}: ${description}`);
  }
}

function sha256(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

function walkFiles(directory) {
  if (!existsSync(directory)) return [];
  const files = [];
  for (const name of readdirSync(directory)) {
    const path = join(directory, name);
    const info = statSync(path);
    if (info.isDirectory()) {
      files.push(...walkFiles(path));
    } else if (info.isFile()) {
      files.push(path);
    }
  }
  return files;
}

requireText(
  "THIRD_PARTY_NOTICES.md",
  /雾凇拼音[\s\S]*iDvel\/rime-ice[\s\S]*GPL-3\.0-only/s,
  "must identify the bundled rime-ice version and GPL-3.0-only license",
);
requireText(
  "THIRD_PARTY_NOTICES.md",
  /万象拼音[\s\S]*不随 RimeFlow/,
  "must state that Wanxiang is not bundled",
);
requireText(
  "licenses/README.md",
  /rime-ice[\s\S]*GPL-3\.0-only/s,
  "must index the rime-ice license record",
);
requireText(
  "licenses/rime-ice/CREDITS.md",
  /腾讯词向量[\s\S]*CC BY 3\.0/s,
  "must preserve the upstream third-party data credits",
);
requireText(
  "licenses/rime-ice/SOURCE_OFFER.md",
  /6810e8916d160498620a16fef2135956fecbd485[\s\S]*GPLv3/s,
  "must identify the pinned upstream source and GPL source-offer process",
);
requireText(
  "licenses/rime-ice/LICENSE",
  /GNU GENERAL PUBLIC LICENSE[\s\S]*Version 3, 29 June 2007/s,
  "must contain the GPLv3 text for the bundled rime-ice release",
);
requireText(
  "resources/rimeflow/rime-ice-overlay/rimeflow_t9.schema.yaml",
  /__include:\s*t9\.schema\.yaml:\/[\s\S]*schema_id:\s*rimeflow_t9/s,
  "must be a derived rime-ice T9 adapter",
);

const pinPath = resolve(root, "resources/rime-ice/pin.json");
let pin = null;
if (!existsSync(pinPath)) {
  fail("missing resource pin: resources/rime-ice/pin.json");
} else {
  try {
    pin = JSON.parse(readFileSync(pinPath, "utf8"));
  } catch (error) {
    fail(`invalid JSON in resources/rime-ice/pin.json: ${error.message}`);
  }
}

if (pin) {
  const requiredPinValues = [
    ["id", pin.id === "rime-ice"],
    ["version", typeof pin.version === "string" && pin.version.length > 0],
    ["upstream.commit", /^[0-9a-f]{40}$/.test(pin.upstream?.commit || "")],
    ["upstream.releaseTag", pin.upstream?.releaseTag === pin.version],
    ["asset.name", pin.asset?.name === "full.zip"],
    [
      "asset.url",
      typeof pin.asset?.url === "string" &&
        pin.asset.url.includes(`/releases/download/${pin.version}/${pin.asset.name}`),
    ],
    ["asset.sizeBytes", Number.isSafeInteger(pin.asset?.sizeBytes) && pin.asset.sizeBytes > 0],
    ["asset.sha256", /^[0-9a-f]{64}$/.test(pin.asset?.sha256 || "")],
    ["license.spdx", pin.license?.spdx === "GPL-3.0-only"],
    ["license.sha256", /^[0-9a-f]{64}$/.test(pin.license?.sha256 || "")],
    ["minimumLibrime", /^\d+\.\d+\.\d+$/.test(pin.compatibility?.minimumLibrime || "")],
  ];
  for (const [field, valid] of requiredPinValues) {
    if (!valid) {
      fail(`invalid or incomplete rime-ice pin field: ${field}`);
    }
  }
  if (!pin.compatibility?.requiredPlugins?.includes("librime-lua")) {
    fail("rime-ice pin must declare librime-lua as a required plugin");
  }
  if (!pin.schemas?.displayed?.includes("rimeflow_t9")) {
    fail("rime-ice pin must include the rimeflow_t9 display schema");
  }
  if (pin.overlays?.some((item) => item.file?.includes("rimeflow_t9.schema.yaml")) !== true) {
    fail("rime-ice pin must record the RimeFlow T9 overlay");
  }
  console.log(
    `ok: rime-ice pin ${pin.version} (${pin.upstream.commit.slice(0, 12)}, sha256 ${pin.asset.sha256.slice(0, 12)}…)`,
  );
  const repoLicensePath = resolve(root, "licenses/rime-ice/LICENSE");
  if (existsSync(repoLicensePath) && sha256(repoLicensePath) !== pin.license.sha256) {
    fail("licenses/rime-ice/LICENSE does not match the pinned upstream LICENSE hash");
  }
}

const forbiddenSearchRoots = [
  resolve(root, "resources"),
  resolve(root, "licenses"),
  resolve(root, "clients/android/app/src/main/assets"),
  resolve(root, "clients/macos/data"),
  resolve(root, "clients/windows/output/data"),
];
for (const directory of forbiddenSearchRoots) {
  for (const file of walkFiles(directory)) {
    const name = basename(file);
    if (/wanxiang/i.test(name)) {
      fail(`forbidden bundled third-party asset: ${relative(root, file)}`);
    }
  }
}

let preparedManifest = null;
if (resourceDir) {
  const manifestPath = join(resourceDir, ".rimeflow/manifest.json");
  if (!existsSync(manifestPath)) {
    fail(`prepared resource is missing ${manifestPath}`);
  } else {
    try {
      preparedManifest = JSON.parse(readFileSync(manifestPath, "utf8"));
    } catch (error) {
      fail(`invalid prepared manifest: ${error.message}`);
    }
  }
}

if (preparedManifest && pin) {
  if (
    preparedManifest.component !== pin.id ||
    preparedManifest.version !== pin.version ||
    preparedManifest.sourceArchiveSha256 !== pin.asset.sha256 ||
    preparedManifest.upstreamCommit !== pin.upstream.commit
  ) {
    fail("prepared rime-ice manifest does not match resources/rime-ice/pin.json");
  }

  const manifestFiles = preparedManifest.files || {};
  const actualFiles = [];
  for (const path of walkFiles(resourceDir)) {
    const relativePath = relative(resourceDir, path).split(sep).join("/");
    if (relativePath === ".rimeflow/manifest.json") continue;
    actualFiles.push(relativePath);
    if (/wanxiang/i.test(relativePath)) {
      fail(`prepared rime-ice resource contains forbidden file: ${relativePath}`);
    }
    if (!(relativePath in manifestFiles)) {
      fail(`prepared rime-ice file is not listed in manifest: ${relativePath}`);
    } else if (sha256(path) !== manifestFiles[relativePath]) {
      fail(`prepared rime-ice file hash mismatch: ${relativePath}`);
    }
  }
  for (const relativePath of Object.keys(manifestFiles)) {
    if (!actualFiles.includes(relativePath)) {
      fail(`prepared rime-ice manifest lists a missing file: ${relativePath}`);
    }
  }
  const licensePath = join(resourceDir, ".rimeflow/licenses/rime-ice/LICENSE");
  if (!existsSync(licensePath) || sha256(licensePath) !== pin.license.sha256) {
    fail("prepared rime-ice LICENSE is missing or does not match the pinned hash");
  }
  for (const required of [
    ".rimeflow/THIRD_PARTY_NOTICES.md",
    ".rimeflow/provenance.json",
    ".rimeflow/licenses/rime-ice/CREDITS.md",
    ".rimeflow/licenses/rime-ice/SOURCE_OFFER.md",
    "rime_ice.schema.yaml",
    "rimeflow_t9.schema.yaml",
    "default.yaml",
  ]) {
    if (!existsSync(join(resourceDir, required))) {
      fail(`prepared rime-ice resource is missing ${required}`);
    }
  }
  const defaultYaml = join(resourceDir, "default.yaml");
  if (existsSync(defaultYaml)) {
    const text = readFileSync(defaultYaml, "utf8");
    if (!/^\s*-\s*schema:\s*rimeflow_t9\b/m.test(text)) {
      fail("prepared rime-ice default.yaml does not expose rimeflow_t9");
    }
    if (/^\s*-\s*schema:\s*t9\b/m.test(text)) {
      fail("prepared rime-ice default.yaml still exposes the Hamster-only t9 schema");
    }
  }
  console.log(`ok: prepared rime-ice resource verified at ${resourceDir}`);
}

if (failures > 0) {
  process.exitCode = 1;
}
