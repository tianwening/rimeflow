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

function validateDictionaryCatalogShape(catalog, label) {
  if (
    catalog?.schemaVersion !== 2 ||
    catalog?.schemaId !== "rime_ice" ||
    catalog?.dictionaryFile !== "rime_ice.dict.yaml"
  ) {
    throw new Error(`${label} has an unexpected schema`);
  }
  const fixedIDs = new Set((catalog.fixedImports || []).map((item) => item.id));
  const optionalItems = Array.isArray(catalog.optionalItems) ? catalog.optionalItems : [];
  const groups = Array.isArray(catalog.groups) ? catalog.groups : [];
  for (const fixedID of ["8105", "base", "others"]) {
    if (!fixedIDs.has(fixedID)) {
      throw new Error(`${label} is missing fixed import: ${fixedID}`);
    }
  }
  const optionalIDs = new Set(optionalItems.map((item) => item.id));
  if (optionalIDs.size !== optionalItems.length || optionalIDs.size !== 25) {
    throw new Error(`${label} must expose 25 unique optional dictionaries`);
  }
  if (optionalItems.some((item) => item.defaultEnabled !== false)) {
    throw new Error(`${label} enables optional dictionaries by default`);
  }
  const sectionIDs = new Set();
  for (const groupID of ["rime-ice-builtin", "lufsx", "msime"]) {
    if (!groups.some((group) => group.id === groupID)) {
      throw new Error(`${label} is missing group: ${groupID}`);
    }
  }
  const coveredIDs = new Set();
  for (const group of groups) {
    if (
      !group ||
      typeof group.id !== "string" ||
      typeof group.title !== "string" ||
      typeof group.description !== "string" ||
      !/^https:\/\//.test(group.sourceURL || "") ||
      typeof group.license !== "string" ||
      typeof group.version !== "string" ||
      typeof group.defaultExpanded !== "boolean" ||
      !Array.isArray(group.sections)
    ) {
      throw new Error(`${label} has an invalid group record`);
    }
    for (const section of group.sections) {
      if (
        !section ||
        typeof section.id !== "string" ||
        sectionIDs.has(section.id) ||
        typeof section.title !== "string" ||
        !Array.isArray(section.itemIDs) ||
        section.itemIDs.length === 0
      ) {
        throw new Error(`${label} has an invalid or duplicate section`);
      }
      sectionIDs.add(section.id);
      for (const itemID of section.itemIDs) {
        if (!optionalIDs.has(itemID) || coveredIDs.has(itemID)) {
          throw new Error(`${label} has an unknown or duplicate grouped item: ${itemID}`);
        }
        coveredIDs.add(itemID);
      }
    }
  }
  if (coveredIDs.size !== optionalIDs.size) {
    throw new Error(`${label} has optional dictionaries missing from groups`);
  }
  const groupCounts = new Map(
    groups.map((group) => [
      group.id,
      group.sections.reduce((count, section) => count + section.itemIDs.length, 0),
    ]),
  );
  if (
    groupCounts.get("rime-ice-builtin") !== 3 ||
    groupCounts.get("lufsx") !== 16 ||
    groupCounts.get("msime") !== 6
  ) {
    throw new Error(`${label} has unexpected group item counts`);
  }
  return { optionalItems, groups };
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
  "THIRD_PARTY_NOTICES.md",
  /LufsX\/rime[\s\S]*d75467aa5a72fd6d8ab5e145fcd337e63fe1158b[\s\S]*GPL-3\.0/s,
  "must identify the pinned LufsX dictionaries and GPL-3.0 license",
);
requireText(
  "THIRD_PARTY_NOTICES.md",
  /水杉专业词库[\s\S]*0c6b6be863cb47e1ab7410d6a27da691888dc015[\s\S]*GPL-3\.0/s,
  "must identify the pinned msime packs and GPL-3.0 license",
);
requireText(
  "licenses/lufsx/LICENSE",
  /GNU GENERAL PUBLIC LICENSE[\s\S]*Version 3, 29 June 2007/s,
  "must contain the LufsX GPLv3 license text",
);
requireText(
  "licenses/lufsx/ATTRIBUTION.md",
  /LufsX\/rime[\s\S]*16 个分库/s,
  "must preserve the LufsX source and dictionary description",
);
requireText(
  "licenses/msime/ATTRIBUTION.md",
  /0c6b6be863cb47e1ab7410d6a27da691888dc015[\s\S]*GPL-3\.0/s,
  "must identify the converted msime packs and GPL-3.0 license",
);
requireText(
  "licenses/msime/NOTICE.md",
  /packs\/?[\s\S]*GPL-3\.0/s,
  "must preserve the upstream msime pack license notice",
);
requireText(
  "licenses/msime/PACKS.md",
  /专业词库[\s\S]*quanpin\.txt/s,
  "must preserve the upstream professional pack documentation",
);
requireText(
  "resources/rime-extensions/pins.json",
  /d75467aa5a72fd6d8ab5e145fcd337e63fe1158b[\s\S]*0c6b6be863cb47e1ab7410d6a27da691888dc015/s,
  "must pin both external dictionary repositories",
);
requireText(
  "resources/rimeflow/rime-ice-overlay/rimeflow_t9.schema.yaml",
  /__include:\s*t9\.schema\.yaml:\/[\s\S]*schema_id:\s*rimeflow_t9/s,
  "must be a derived rime-ice T9 adapter",
);
requireText(
  "THIRD_PARTY_NOTICES.md",
  /Microsoft\.Web\.WebView2[\s\S]*1\.0\.3595\.46[\s\S]*licenses\/webview2\/LICENSE\.txt/s,
  "must identify the pinned WebView2 SDK and its license files",
);
requireText(
  "licenses/webview2/LICENSE.txt",
  /Copyright \(C\) Microsoft Corporation[\s\S]*Redistribution and use in source and binary forms/s,
  "must contain the Microsoft WebView2 SDK license text",
);
requireText(
  "licenses/webview2/NOTICE.txt",
  /Antlr3\.Runtime[\s\S]*StringTemplate4/s,
  "must preserve the Microsoft WebView2 SDK NOTICE",
);
requireText(
  "clients/windows/scripts/webview2-sdk.pin.json",
  /"version":\s*"1\.0\.3595\.46"[\s\S]*"sha256":\s*"f448c20859199ecd846a7d693710d143a8cd019ad1dcdc4cd6332d842d871054"/s,
  "must pin the WebView2 SDK package hash",
);

const pinPath = resolve(root, "resources/rime-ice/pin.json");
const dictionaryCatalogPath = resolve(root, "resources/rime-ice/dictionaries.json");
const extensionPinsPath = resolve(root, "resources/rime-extensions/pins.json");
let pin = null;
let extensionPins = null;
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

if (!existsSync(extensionPinsPath)) {
  fail("missing resource pin: resources/rime-extensions/pins.json");
} else {
  try {
    extensionPins = JSON.parse(readFileSync(extensionPinsPath, "utf8"));
  } catch (error) {
    fail(`invalid JSON in resources/rime-extensions/pins.json: ${error.message}`);
  }
}

if (extensionPins) {
  if (extensionPins.schemaVersion !== 1 || !Array.isArray(extensionPins.sources)) {
    fail("extension dictionary pins must use schemaVersion 1");
  } else {
    const sourceIDs = new Set();
    const outputPaths = new Set();
    for (const source of extensionPins.sources) {
      if (
        typeof source.id !== "string" ||
        sourceIDs.has(source.id) ||
        !/^[0-9a-f]{40}$/.test(source.upstreamCommit || "") ||
        !/^[\d-]+$/.test(source.version || "") ||
        typeof source.license !== "string" ||
        !Array.isArray(source.files)
      ) {
        fail(`invalid extension dictionary source pin: ${JSON.stringify(source.id)}`);
        continue;
      }
      sourceIDs.add(source.id);
      let dictionaryCount = 0;
      for (const file of source.files) {
        if (
          typeof file.sourcePath !== "string" ||
          typeof file.outputPath !== "string" ||
          !/^[0-9a-f]{64}$/.test(file.sha256 || "") ||
          !["copy", "quanpin-rime"].includes(file.transform) ||
          outputPaths.has(file.outputPath)
        ) {
          fail(`invalid extension dictionary file pin: ${source.id}/${file.sourcePath}`);
          continue;
        }
        outputPaths.add(file.outputPath);
        if (String(file.outputPath).startsWith("rimeflow_extensions/")) {
          dictionaryCount += 1;
        }
      }
      const expectedDictionaryCount = source.id === "lufsx" ? 16 : source.id === "msime" ? 6 : -1;
      if (dictionaryCount !== expectedDictionaryCount) {
        fail(`extension source ${source.id} must pin ${expectedDictionaryCount} dictionary files`);
      }
    }
    for (const sourceID of ["lufsx", "msime"]) {
      if (!sourceIDs.has(sourceID)) {
        fail(`extension dictionary pins are missing source: ${sourceID}`);
      }
    }
    const lufsxPin = extensionPins.sources.find((source) => source.id === "lufsx");
    const pinnedLicense = lufsxPin?.files.find((file) => file.sourcePath === "LICENSE");
    if (
      !pinnedLicense ||
      !existsSync(resolve(root, "licenses/lufsx/LICENSE")) ||
      sha256(resolve(root, "licenses/lufsx/LICENSE")) !== pinnedLicense.sha256
    ) {
      fail("licenses/lufsx/LICENSE does not match the pinned LufsX LICENSE");
    }
    console.log(
      `ok: extension dictionary pins cover ${extensionPins.sources.length} sources and ${outputPaths.size} files`,
    );
  }
}

if (!existsSync(dictionaryCatalogPath)) {
  fail("missing resource dictionary catalog: resources/rime-ice/dictionaries.json");
} else {
  try {
    const catalog = JSON.parse(readFileSync(dictionaryCatalogPath, "utf8"));
    validateDictionaryCatalogShape(catalog, "rime-ice dictionary catalog");
    console.log(
      "ok: hierarchical dictionary catalog covers rime-ice, LufsX and msime with opt-in leaves",
    );
  } catch (error) {
    fail(`invalid rime-ice dictionary catalog: ${error.message}`);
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
  if (
    !Array.isArray(preparedManifest.extensions) ||
    preparedManifest.extensions.length !== 2 ||
    extensionPins?.sources?.some(
      (source) =>
        !preparedManifest.extensions.some(
          (item) =>
            item.id === source.id &&
            item.upstreamCommit === source.upstreamCommit &&
            item.license === source.license,
        ),
    )
  ) {
    fail("prepared manifest does not match resources/rime-extensions/pins.json");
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
    ".rimeflow/dictionaries.json",
    ".rimeflow/extensions.json",
    ".rimeflow/provenance.json",
    ".rimeflow/licenses/rime-ice/CREDITS.md",
    ".rimeflow/licenses/rime-ice/SOURCE_OFFER.md",
    ".rimeflow/licenses/lufsx/LICENSE",
    ".rimeflow/licenses/lufsx/README.md",
    ".rimeflow/licenses/msime/NOTICE.md",
    ".rimeflow/licenses/msime/PACKS.md",
    "rime_ice.schema.yaml",
    "rimeflow_t9.schema.yaml",
    "default.yaml",
  ]) {
    if (!existsSync(join(resourceDir, required))) {
      fail(`prepared rime-ice resource is missing ${required}`);
    }
  }
  const preparedCatalogPath = join(resourceDir, ".rimeflow/dictionaries.json");
  if (existsSync(preparedCatalogPath)) {
    try {
      const catalog = JSON.parse(readFileSync(preparedCatalogPath, "utf8"));
      const { optionalItems } = validateDictionaryCatalogShape(
        catalog,
        "prepared dictionary catalog",
      );
      for (const item of optionalItems) {
        const path = join(resourceDir, item.path);
        if (!existsSync(path)) {
          fail(`prepared dictionary catalog references missing file: ${item.path}`);
          continue;
        }
        if (item.sizeBytes !== statSync(path).size || item.sha256 !== sha256(path)) {
          fail(`prepared dictionary metadata does not match file: ${item.id}`);
        }
        if (item.defaultEnabled !== false) {
          fail(`prepared optional dictionary is enabled by default: ${item.id}`);
        }
      }
      const extensionsPath = join(resourceDir, ".rimeflow/extensions.json");
      if (existsSync(extensionsPath)) {
        const extensionMetadata = JSON.parse(readFileSync(extensionsPath, "utf8"));
        if (
          extensionMetadata.schemaVersion !== 1 ||
          !Array.isArray(extensionMetadata.sources) ||
          extensionMetadata.sources.length !== extensionPins?.sources?.length
        ) {
          fail("prepared dictionary extension metadata has an unexpected schema");
        } else {
          for (const source of extensionMetadata.sources) {
            const pinnedSource = extensionPins.sources.find((item) => item.id === source.id);
            if (
              !pinnedSource ||
              source.upstreamCommit !== pinnedSource.upstreamCommit ||
              source.license !== pinnedSource.license
            ) {
              fail(`prepared extension metadata does not match pin: ${source.id}`);
              continue;
            }
            for (const file of source.files || []) {
              const outputPath = join(resourceDir, file.outputPath);
              if (
                !existsSync(outputPath) ||
                statSync(outputPath).size !== file.outputSizeBytes ||
                sha256(outputPath) !== file.outputSha256
              ) {
                fail(`prepared extension output does not match metadata: ${file.outputPath}`);
              }
            }
          }
        }
      }
    } catch (error) {
      fail(`invalid prepared dictionary catalog: ${error.message}`);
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
