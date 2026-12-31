#!/usr/bin/env node

import { createHash } from "node:crypto";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { inflateRawSync } from "node:zlib";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pinPath = join(root, "resources/rime-ice/pin.json");
const dictionaryCatalogPath = join(root, "resources/rime-ice/dictionaries.json");
const extensionPinsPath = join(root, "resources/rime-extensions/pins.json");
const pin = JSON.parse(readFileSync(pinPath, "utf8"));
const dictionaryCatalog = JSON.parse(readFileSync(dictionaryCatalogPath, "utf8"));
const extensionPins = JSON.parse(readFileSync(extensionPinsPath, "utf8"));

const expectedFiles = [
  "LICENSE",
  "cn_dicts/base.dict.yaml",
  "default.yaml",
  "lua/t9_preedit.lua",
  "opencc/emoji.json",
  "rime_ice.dict.yaml",
  "rime_ice.schema.yaml",
  "t9.schema.yaml",
];

function parseArgs(argv) {
  const args = {
    archive: process.env.RIMEFLOW_RIME_ICE_ARCHIVE || "",
    output: join(root, "build/resources/rime-ice"),
    refresh: false,
  };

  for (let index = 0; index < argv.length; index += 1) {
    const value = argv[index];
    if (value === "--output") {
      args.output = resolve(argv[++index] || "");
    } else if (value === "--archive") {
      args.archive = resolve(argv[++index] || "");
    } else if (value === "--refresh") {
      args.refresh = true;
    } else if (value === "--help" || value === "-h") {
      console.log(
        "usage: prepare-rime-ice.mjs [--output DIR] [--archive full.zip] [--refresh]",
      );
      process.exit(0);
    } else {
      throw new Error(`unknown argument: ${value}`);
    }
  }
  return args;
}

function sha256(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

function hashFile(path) {
  return sha256(readFileSync(path));
}

function verifyArchive(path) {
  const info = statSync(path);
  if (info.size !== pin.asset.sizeBytes) {
    throw new Error(
      `${path}: size ${info.size} does not match pinned ${pin.asset.sizeBytes}`,
    );
  }
  const digest = hashFile(path);
  if (digest !== pin.asset.sha256) {
    throw new Error(`${path}: SHA-256 ${digest} does not match pinned ${pin.asset.sha256}`);
  }
}

async function ensureArchive(args) {
  if (args.archive) {
    verifyArchive(args.archive);
    return args.archive;
  }

  const cacheDir = join(root, "build/cache/rime-ice");
  const cachePath = join(cacheDir, pin.asset.name);
  if (!args.refresh && existsSync(cachePath)) {
    verifyArchive(cachePath);
    return cachePath;
  }

  mkdirSync(cacheDir, { recursive: true });
  console.log(`fetching ${pin.asset.url}`);
  const response = await fetch(pin.asset.url, {
    headers: { "User-Agent": "rimeflow-rime-ice-resource" },
    redirect: "follow",
  });
  if (!response.ok) {
    throw new Error(`download failed (${response.status}) for ${pin.asset.url}`);
  }
  const bytes = Buffer.from(await response.arrayBuffer());
  if (bytes.length !== pin.asset.sizeBytes) {
    throw new Error(`downloaded size ${bytes.length} does not match ${pin.asset.sizeBytes}`);
  }
  if (sha256(bytes) !== pin.asset.sha256) {
    throw new Error(
      `downloaded SHA-256 does not match pinned ${pin.asset.sha256}; refusing to use it`,
    );
  }
  const temporary = `${cachePath}.tmp-${process.pid}`;
  writeFileSync(temporary, bytes);
  renameSync(temporary, cachePath);
  return cachePath;
}

function assertSafeEntryName(name) {
  if (!name || name.includes("\0") || name.includes("\\")) {
    throw new Error(`unsafe archive path: ${JSON.stringify(name)}`);
  }
  if (isAbsolute(name) || /^[A-Za-z]:/.test(name)) {
    throw new Error(`absolute archive path: ${name}`);
  }
  const parts = name.replace(/\/$/, "").split("/");
  if (parts.some((part) => part === "" || part === "." || part === "..")) {
    throw new Error(`non-canonical archive path: ${name}`);
  }
}

function findEndOfCentralDirectory(buffer) {
  const minimum = Math.max(0, buffer.length - 0xffff - 22);
  for (let offset = buffer.length - 22; offset >= minimum; offset -= 1) {
    if (buffer.readUInt32LE(offset) === 0x06054b50) {
      return offset;
    }
  }
  throw new Error("ZIP end-of-central-directory record not found");
}

const crcTable = new Uint32Array(256);
for (let index = 0; index < 256; index += 1) {
  let value = index;
  for (let bit = 0; bit < 8; bit += 1) {
    value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
  }
  crcTable[index] = value >>> 0;
}

function crc32(buffer) {
  let value = 0xffffffff;
  for (const byte of buffer) {
    value = crcTable[(value ^ byte) & 0xff] ^ (value >>> 8);
  }
  return (value ^ 0xffffffff) >>> 0;
}

function readZip(buffer) {
  const end = findEndOfCentralDirectory(buffer);
  const entryCount = buffer.readUInt16LE(end + 10);
  const centralSize = buffer.readUInt32LE(end + 12);
  const centralOffset = buffer.readUInt32LE(end + 16);
  if (centralOffset + centralSize > buffer.length) {
    throw new Error("ZIP central directory is truncated");
  }

  const entries = [];
  let offset = centralOffset;
  for (let index = 0; index < entryCount; index += 1) {
    if (offset + 46 > buffer.length || buffer.readUInt32LE(offset) !== 0x02014b50) {
      throw new Error(`invalid ZIP central-directory entry at ${offset}`);
    }
    const flags = buffer.readUInt16LE(offset + 8);
    const method = buffer.readUInt16LE(offset + 10);
    const expectedCrc = buffer.readUInt32LE(offset + 16);
    const compressedSize = buffer.readUInt32LE(offset + 20);
    const uncompressedSize = buffer.readUInt32LE(offset + 24);
    const nameLength = buffer.readUInt16LE(offset + 28);
    const extraLength = buffer.readUInt16LE(offset + 30);
    const commentLength = buffer.readUInt16LE(offset + 32);
    const externalAttributes = buffer.readUInt32LE(offset + 38);
    const localOffset = buffer.readUInt32LE(offset + 42);
    const nameEnd = offset + 46 + nameLength;
    if (nameEnd > buffer.length) {
      throw new Error("ZIP entry name is truncated");
    }
    const name = buffer.subarray(offset + 46, nameEnd).toString("utf8");
    assertSafeEntryName(name);
    if (flags & 0x1) {
      throw new Error(`encrypted ZIP entry is not supported: ${name}`);
    }
    const unixMode = externalAttributes >>> 16;
    if ((unixMode & 0o170000) === 0o120000) {
      throw new Error(`symlink ZIP entry is not allowed: ${name}`);
    }
    if (localOffset + 30 > buffer.length || buffer.readUInt32LE(localOffset) !== 0x04034b50) {
      throw new Error(`invalid ZIP local header for ${name}`);
    }
    const localNameLength = buffer.readUInt16LE(localOffset + 26);
    const localExtraLength = buffer.readUInt16LE(localOffset + 28);
    const localName = buffer
      .subarray(localOffset + 30, localOffset + 30 + localNameLength)
      .toString("utf8");
    if (localName !== name) {
      throw new Error(`ZIP local filename mismatch for ${name}`);
    }
    const dataStart = localOffset + 30 + localNameLength + localExtraLength;
    const dataEnd = dataStart + compressedSize;
    if (dataEnd > buffer.length) {
      throw new Error(`ZIP data is truncated for ${name}`);
    }
    const compressed = buffer.subarray(dataStart, dataEnd);
    let data;
    if (method === 0) {
      data = Buffer.from(compressed);
    } else if (method === 8) {
      data = inflateRawSync(compressed);
    } else {
      throw new Error(`unsupported ZIP compression method ${method} for ${name}`);
    }
    if (data.length !== uncompressedSize) {
      throw new Error(`unexpected uncompressed size for ${name}`);
    }
    if (crc32(data) !== expectedCrc) {
      throw new Error(`CRC-32 mismatch for ${name}`);
    }
    entries.push({ data, mode: (unixMode & 0o777) || 0o644, name });
    offset = nameEnd + extraLength + commentLength;
  }
  return entries;
}

function extractZip(entries, destination) {
  mkdirSync(destination, { recursive: true });
  for (const entry of entries) {
    const target = resolve(destination, entry.name);
    const pathFromDestination = relative(destination, target);
    if (
      pathFromDestination.startsWith("..") ||
      isAbsolute(pathFromDestination) ||
      pathFromDestination.split(sep).includes("..")
    ) {
      throw new Error(`archive entry escapes output directory: ${entry.name}`);
    }
    if (entry.name.endsWith("/")) {
      mkdirSync(target, { recursive: true });
      continue;
    }
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, entry.data);
    chmodSync(target, entry.mode);
  }
}

function prepareOwnedOutput(output) {
  if (!existsSync(output)) {
    return;
  }
  if (!statSync(output).isDirectory()) {
    throw new Error(`output exists and is not a directory: ${output}`);
  }
  const manifestPath = join(output, ".rimeflow/manifest.json");
  if (readdirSync(output).length === 0) {
    rmSync(output, { recursive: true, force: true });
    return;
  }
  if (!existsSync(manifestPath)) {
    throw new Error(
      `refusing to replace non-RimeFlow output directory without .rimeflow/manifest.json: ${output}`,
    );
  }
  const existing = JSON.parse(readFileSync(manifestPath, "utf8"));
  if (existing.component !== pin.id) {
    throw new Error(
      `refusing to replace resource directory owned by ${existing.component || "unknown"}: ${output}`,
    );
  }
  rmSync(output, { recursive: true, force: true });
}

function applyRimeFlowOverlays(output) {
  const overlayFile = join(root, "resources/rimeflow/rime-ice-overlay/rimeflow_t9.schema.yaml");
  copyFileSync(overlayFile, join(output, "rimeflow_t9.schema.yaml"));

  const defaultYamlPath = join(output, "default.yaml");
  const defaultYaml = readFileSync(defaultYamlPath, "utf8");
  const entry = /^(\s*-\s*schema:\s+)t9(?:\s*#.*)?$/m;
  if (!entry.test(defaultYaml)) {
    throw new Error("upstream default.yaml does not contain the expected '- schema: t9' entry");
  }
  const patched = defaultYaml.replace(entry, "$1rimeflow_t9              # 雾凇九键（RimeFlow 适配）");
  writeFileSync(defaultYamlPath, patched);
}

function validateDictionaryCatalog(output, catalog) {
  if (catalog.schemaVersion !== 2) {
    throw new Error("rime-ice dictionary catalog must use schemaVersion 2");
  }
  if (catalog.schemaId !== pin.schemas.default) {
    throw new Error(
      `dictionary catalog schema must be ${pin.schemas.default}, got ${catalog.schemaId}`,
    );
  }
  if (catalog.dictionaryFile !== `${catalog.schemaId}.dict.yaml`) {
    throw new Error("dictionary catalog must point at the active rime-ice dictionary");
  }
  const fixedImports = Array.isArray(catalog.fixedImports) ? catalog.fixedImports : [];
  const optionalItems = Array.isArray(catalog.optionalItems) ? catalog.optionalItems : [];
  const groups = Array.isArray(catalog.groups) ? catalog.groups : [];
  if (fixedImports.length === 0 || optionalItems.length === 0 || groups.length === 0) {
    throw new Error("dictionary catalog must declare fixed imports, optional items and groups");
  }

  const seenIDs = new Set();
  const seenPaths = new Set();
  const seenOrders = new Set();
  const resolveItem = (item, optional) => {
    if (typeof item.id !== "string" || !/^[a-z0-9][a-z0-9-]*$/.test(item.id)) {
      throw new Error(`invalid dictionary id: ${JSON.stringify(item.id)}`);
    }
    if (seenIDs.has(item.id)) {
      throw new Error(`duplicate dictionary id: ${item.id}`);
    }
    seenIDs.add(item.id);

    if (typeof item.path !== "string" || item.path.length === 0) {
      throw new Error(`dictionary ${item.id} is missing path`);
    }
    const resourcePath = resolve(output, item.path);
    const relativePath = relative(output, resourcePath).split(sep).join("/");
    if (
      !relativePath ||
      relativePath.startsWith("..") ||
      isAbsolute(relativePath) ||
      relativePath !== item.path
    ) {
      throw new Error(`dictionary ${item.id} has unsafe path: ${item.path}`);
    }
    if (seenPaths.has(relativePath)) {
      throw new Error(`duplicate dictionary path: ${relativePath}`);
    }
    seenPaths.add(relativePath);
    if (!existsSync(resourcePath) || !statSync(resourcePath).isFile()) {
      throw new Error(`dictionary ${item.id} is missing prepared file: ${relativePath}`);
    }
    if (
      typeof item.import !== "string" ||
      item.import.length === 0 ||
      item.import.startsWith("/") ||
      item.import.includes("..")
    ) {
      throw new Error(`dictionary ${item.id} has unsafe import: ${JSON.stringify(item.import)}`);
    }
    if (!Number.isSafeInteger(item.order) || item.order < 0) {
      throw new Error(`dictionary ${item.id} has invalid order`);
    }
    if (seenOrders.has(item.order)) {
      throw new Error(`duplicate dictionary order: ${item.order}`);
    }
    seenOrders.add(item.order);

    if (optional) {
      if (typeof item.title !== "string" || item.title.trim().length === 0) {
        throw new Error(`optional dictionary ${item.id} is missing title`);
      }
      if (typeof item.description !== "string" || item.description.trim().length === 0) {
        throw new Error(`optional dictionary ${item.id} is missing description`);
      }
      if (typeof item.defaultEnabled !== "boolean") {
        throw new Error(`optional dictionary ${item.id} must set defaultEnabled`);
      }
      if (item.defaultEnabled) {
        throw new Error(
          `optional dictionary ${item.id} must not be enabled by default in this release`,
        );
      }
    }

    return {
      ...item,
      sizeBytes: statSync(resourcePath).size,
      sha256: hashFile(resourcePath),
    };
  };

  const resolvedOptionalItems = optionalItems.map((item) => resolveItem(item, true));
  const optionalIDs = new Set(resolvedOptionalItems.map((item) => item.id));
  const seenGroupAndSectionIDs = new Set();
  const assignedOptionalIDs = new Set();

  const resolvedGroups = groups.map((group) => {
    for (const field of ["id", "title", "description", "source", "sourceURL", "version", "license"]) {
      if (typeof group[field] !== "string" || group[field].trim().length === 0) {
        throw new Error(`dictionary group is missing string field: ${field}`);
      }
    }
    if (!/^[a-z0-9][a-z0-9-]*$/.test(group.id)) {
      throw new Error(`invalid dictionary group id: ${JSON.stringify(group.id)}`);
    }
    if (seenGroupAndSectionIDs.has(group.id)) {
      throw new Error(`duplicate group or section id: ${group.id}`);
    }
    seenGroupAndSectionIDs.add(group.id);
    if (typeof group.defaultExpanded !== "boolean") {
      throw new Error(`dictionary group ${group.id} must set defaultExpanded`);
    }
    const sections = Array.isArray(group.sections) ? group.sections : [];
    if (sections.length === 0) {
      throw new Error(`dictionary group ${group.id} must contain at least one section`);
    }
    const resolvedSections = sections.map((section) => {
      if (
        typeof section.id !== "string" ||
        !/^[a-z0-9][a-z0-9-]*$/.test(section.id)
      ) {
        throw new Error(`invalid dictionary section id: ${JSON.stringify(section.id)}`);
      }
      if (seenGroupAndSectionIDs.has(section.id)) {
        throw new Error(`duplicate group or section id: ${section.id}`);
      }
      seenGroupAndSectionIDs.add(section.id);
      if (typeof section.title !== "string" || section.title.trim().length === 0) {
        throw new Error(`dictionary section ${section.id} is missing title`);
      }
      const itemIDs = Array.isArray(section.itemIDs) ? section.itemIDs : [];
      if (itemIDs.length === 0) {
        throw new Error(`dictionary section ${section.id} must contain at least one item`);
      }
      for (const itemID of itemIDs) {
        if (typeof itemID !== "string" || !optionalIDs.has(itemID)) {
          throw new Error(`dictionary section ${section.id} references unknown item: ${itemID}`);
        }
        if (assignedOptionalIDs.has(itemID)) {
          throw new Error(`dictionary item appears in more than one group or section: ${itemID}`);
        }
        assignedOptionalIDs.add(itemID);
      }
      return {
        id: section.id,
        title: section.title,
        itemIDs: [...itemIDs],
      };
    });
    return {
      id: group.id,
      title: group.title,
      description: group.description,
      source: group.source,
      sourceURL: group.sourceURL,
      version: group.version,
      license: group.license,
      defaultExpanded: group.defaultExpanded,
      sections: resolvedSections,
    };
  });

  for (const item of resolvedOptionalItems) {
    if (!assignedOptionalIDs.has(item.id)) {
      throw new Error(`optional dictionary is not assigned to a visible group: ${item.id}`);
    }
  }

  return {
    schemaVersion: catalog.schemaVersion,
    schemaId: catalog.schemaId,
    dictionaryFile: catalog.dictionaryFile,
    fixedImports: fixedImports.map((item) => resolveItem(item, false)),
    optionalItems: resolvedOptionalItems,
    groups: resolvedGroups,
  };
}

function assertSafeRelativePath(path, label) {
  if (
    typeof path !== "string" ||
    path.length === 0 ||
    path.startsWith("/") ||
    path.includes("\\") ||
    path.split("/").some((part) => part === "" || part === "." || part === "..")
  ) {
    throw new Error(`unsafe ${label}: ${JSON.stringify(path)}`);
  }
}

function validateExtensionPins(pins) {
  if (pins.schemaVersion !== 1 || !Array.isArray(pins.sources)) {
    throw new Error("rime dictionary extension pins must use schemaVersion 1");
  }
  const sourceIDs = new Set();
  for (const source of pins.sources) {
    if (typeof source.id !== "string" || sourceIDs.has(source.id)) {
      throw new Error(`invalid or duplicate extension source id: ${JSON.stringify(source.id)}`);
    }
    sourceIDs.add(source.id);
    if (!/^[a-f0-9]{40}$/.test(source.upstreamCommit)) {
      throw new Error(`extension source ${source.id} must pin a full commit`);
    }
    for (const field of ["name", "repository", "version", "license", "commitDate"]) {
      if (typeof source[field] !== "string" || source[field].trim().length === 0) {
        throw new Error(`extension source ${source.id} is missing ${field}`);
      }
    }
    if (!Array.isArray(source.files) || source.files.length === 0) {
      throw new Error(`extension source ${source.id} has no pinned files`);
    }
    const outputPaths = new Set();
    for (const file of source.files) {
      assertSafeRelativePath(file.sourcePath, "extension source path");
      assertSafeRelativePath(file.outputPath, "extension output path");
      if (!/^[a-f0-9]{64}$/.test(file.sha256)) {
        throw new Error(`extension file must pin SHA-256: ${file.sourcePath}`);
      }
      if (!["copy", "quanpin-rime"].includes(file.transform)) {
        throw new Error(`unsupported extension transform: ${file.transform}`);
      }
      if (file.transform === "quanpin-rime") {
        if (
          typeof file.dictionaryName !== "string" ||
          !/^[a-z0-9][a-z0-9_]*$/.test(file.dictionaryName)
        ) {
          throw new Error(`invalid Rime dictionary name for ${file.sourcePath}`);
        }
      }
      if (outputPaths.has(file.outputPath)) {
        throw new Error(`duplicate extension output path: ${file.outputPath}`);
      }
      outputPaths.add(file.outputPath);
    }
  }
}

async function ensurePinnedExtensionBytes(source, file, refresh) {
  const cacheDirectory = join(
    root,
    "build/cache/rime-extensions",
    source.id,
    source.upstreamCommit,
  );
  const cachePath = join(cacheDirectory, `${file.sha256}.bin`);

  if (!refresh && existsSync(cachePath)) {
    const cached = readFileSync(cachePath);
    if (sha256(cached) !== file.sha256) {
      throw new Error(`cached extension file hash mismatch: ${cachePath}`);
    }
    return cached;
  }

  const repositoryPath = new URL(source.repository).pathname.replace(/^\/+|\/+$/g, "");
  const url =
    `https://raw.githubusercontent.com/${repositoryPath}/` +
    `${source.upstreamCommit}/${file.sourcePath}`;
  console.log(`fetching ${source.id}/${file.sourcePath}@${source.upstreamCommit.slice(0, 12)}`);
  const response = await fetch(url, {
    headers: { "User-Agent": "rimeflow-dictionary-extension-resource" },
    redirect: "follow",
  });
  if (!response.ok) {
    throw new Error(`download failed (${response.status}) for ${url}`);
  }
  const bytes = Buffer.from(await response.arrayBuffer());
  const digest = sha256(bytes);
  if (digest !== file.sha256) {
    throw new Error(
      `extension file SHA-256 mismatch for ${file.sourcePath}: ${digest} != ${file.sha256}`,
    );
  }
  mkdirSync(cacheDirectory, { recursive: true });
  const temporary = `${cachePath}.tmp-${process.pid}`;
  writeFileSync(temporary, bytes);
  renameSync(temporary, cachePath);
  return bytes;
}

function renderQuanpinRimeDictionary(bytes, file, source) {
  let raw = bytes.toString("utf8");
  if (!Buffer.from(raw, "utf8").equals(bytes)) {
    throw new Error(`quanpin source is not valid UTF-8: ${file.sourcePath}`);
  }
  if (raw.startsWith("\uFEFF")) {
    raw = raw.slice(1);
  }
  const entries = [];
  const seen = new Set();
  for (const [index, sourceLine] of raw.split(/\r?\n/).entries()) {
    if (sourceLine.length === 0) {
      continue;
    }
    const columns = sourceLine.split("\t");
    if (columns.length !== 3) {
      throw new Error(`invalid quanpin row ${index + 1} in ${file.sourcePath}`);
    }
    const [word, rawPinyin, rawWeight] = columns;
    if (word.length === 0 || /\s/.test(word)) {
      throw new Error(`invalid word on row ${index + 1} in ${file.sourcePath}`);
    }
    const syllables = rawPinyin.split("'");
    if (
      syllables.length === 0 ||
      syllables.some((syllable) => !/^[a-zü]+$/i.test(syllable))
    ) {
      throw new Error(`invalid pinyin on row ${index + 1} in ${file.sourcePath}`);
    }
    const weight = Number(rawWeight);
    if (!Number.isSafeInteger(weight) || weight < 1 || weight > 10000) {
      throw new Error(`invalid weight on row ${index + 1} in ${file.sourcePath}`);
    }
    const pinyin = syllables.join(" ");
    const key = `${word}\t${pinyin}`;
    if (seen.has(key)) {
      throw new Error(`duplicate word and reading on row ${index + 1} in ${file.sourcePath}`);
    }
    seen.add(key);
    entries.push(`${word}\t${pinyin}\t${weight}`);
  }
  if (entries.length === 0) {
    throw new Error(`empty quanpin dictionary: ${file.sourcePath}`);
  }
  return Buffer.from(
    [
      "# Rime dictionary",
      "# encoding: utf-8",
      `# Derived from ${source.repository} commit ${source.upstreamCommit}`,
      `# Source file: ${file.sourcePath}`,
      `# License: ${source.license}`,
      "---",
      `name: ${file.dictionaryName}`,
      `version: "${source.version}"`,
      "sort: by_weight",
      "...",
      ...entries,
      "",
    ].join("\n"),
    "utf8",
  );
}

async function mapWithLimit(values, limit, worker) {
  const results = new Array(values.length);
  let next = 0;
  async function run() {
    while (next < values.length) {
      const index = next;
      next += 1;
      results[index] = await worker(values[index], index);
    }
  }
  await Promise.all(Array.from({ length: Math.min(limit, values.length) }, run));
  return results;
}

async function prepareDictionaryExtensions(output, refresh) {
  validateExtensionPins(extensionPins);
  const jobs = extensionPins.sources.flatMap((source) =>
    source.files.map((file) => ({ source, file })),
  );
  const fetched = await mapWithLimit(jobs, 6, async ({ source, file }) => ({
    source,
    file,
    bytes: await ensurePinnedExtensionBytes(source, file, refresh),
  }));

  const preparedSources = new Map();
  for (const source of extensionPins.sources) {
    preparedSources.set(source.id, {
      id: source.id,
      name: source.name,
      repository: source.repository,
      upstreamCommit: source.upstreamCommit,
      commitDate: source.commitDate,
      version: source.version,
      license: source.license,
      files: [],
    });
  }

  for (const { source, file, bytes } of fetched) {
    const rendered =
      file.transform === "quanpin-rime"
        ? renderQuanpinRimeDictionary(bytes, file, source)
        : bytes;
    const destination = resolve(output, file.outputPath);
    const relativeDestination = relative(output, destination).split(sep).join("/");
    if (
      !relativeDestination ||
      relativeDestination.startsWith("..") ||
      isAbsolute(relativeDestination)
    ) {
      throw new Error(`extension output escapes resource directory: ${file.outputPath}`);
    }
    mkdirSync(dirname(destination), { recursive: true });
    writeFileSync(destination, rendered);
    preparedSources.get(source.id).files.push({
      sourcePath: file.sourcePath,
      outputPath: file.outputPath,
      transform: file.transform,
      ...(file.dictionaryName ? { dictionaryName: file.dictionaryName } : {}),
      sourceSha256: file.sha256,
      outputSha256: sha256(rendered),
      outputSizeBytes: rendered.length,
    });
  }

  return [...preparedSources.values()];
}

function writeDictionaryExtensionMetadata(metadataRoot, sources) {
  mkdirSync(metadataRoot, { recursive: true });
  writeFileSync(
    join(metadataRoot, "extensions.json"),
    `${JSON.stringify(
      {
        schemaVersion: 1,
        sources: sources.map((source) => ({
          ...source,
          files: [...source.files].sort((lhs, rhs) =>
            lhs.outputPath.localeCompare(rhs.outputPath),
          ),
        })),
      },
      null,
      2,
    )}\n`,
  );
}

function writeDictionaryCatalog(output, catalog) {
  const resolved = validateDictionaryCatalog(output, catalog);
  const metadataRoot = join(output, ".rimeflow");
  mkdirSync(metadataRoot, { recursive: true });
  writeFileSync(
    join(metadataRoot, "dictionaries.json"),
    `${JSON.stringify(resolved, null, 2)}\n`,
  );
}

function listFiles(directory, base = directory) {
  const files = [];
  for (const name of readdirSync(directory).sort()) {
    const path = join(directory, name);
    const info = statSync(path);
    if (info.isDirectory()) {
      files.push(...listFiles(path, base));
    } else if (info.isFile()) {
      files.push(relative(base, path).split(sep).join("/"));
    }
  }
  return files;
}

function writeMetadata(output, archivePath, extensionSources) {
  const metadataRoot = join(output, ".rimeflow");
  const licenseRoot = join(metadataRoot, "licenses/rime-ice");
  mkdirSync(licenseRoot, { recursive: true });

  const archiveLicense = readFileSync(join(output, pin.license.archivePath));
  if (sha256(archiveLicense) !== pin.license.sha256) {
    throw new Error("the LICENSE extracted from full.zip does not match the pinned hash");
  }
  writeFileSync(join(licenseRoot, "LICENSE"), archiveLicense);
  copyFileSync(join(root, pin.documentation.credits), join(licenseRoot, "CREDITS.md"));
  copyFileSync(join(root, pin.documentation.sourceOffer), join(licenseRoot, "SOURCE_OFFER.md"));
  copyFileSync(join(root, "THIRD_PARTY_NOTICES.md"), join(metadataRoot, "THIRD_PARTY_NOTICES.md"));
  copyFileSync(pinPath, join(metadataRoot, "provenance.json"));

  const files = {};
  for (const file of listFiles(output)) {
    if (file === ".rimeflow/manifest.json") {
      continue;
    }
    if (/wanxiang/i.test(file) || /\.gram$/i.test(file)) {
      throw new Error(`unexpected forbidden resource in rime-ice output: ${file}`);
    }
    files[file] = hashFile(join(output, file));
  }

  const manifest = {
    schemaVersion: 1,
    component: pin.id,
    name: pin.name,
    version: pin.version,
    upstreamCommit: pin.upstream.commit,
    sourceArchive: pin.asset.url,
    sourceArchiveSha256: pin.asset.sha256,
    sourceArchiveSize: pin.asset.sizeBytes,
    license: pin.license.spdx,
    overlays: pin.overlays.map((item) => item.id),
    extensions: extensionSources.map((source) => ({
      id: source.id,
      name: source.name,
      repository: source.repository,
      upstreamCommit: source.upstreamCommit,
      commitDate: source.commitDate,
      version: source.version,
      license: source.license,
    })),
    files,
  };
  writeFileSync(
    join(metadataRoot, "manifest.json"),
    `${JSON.stringify(manifest, null, 2)}\n`,
  );
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const archivePath = await ensureArchive(args);
  const archiveBytes = readFileSync(archivePath);
  const entries = readZip(archiveBytes);
  const names = new Set(entries.map((entry) => entry.name));

  for (const required of expectedFiles) {
    if (!names.has(required)) {
      throw new Error(`pinned rime-ice archive is missing ${required}`);
    }
  }
  for (const name of names) {
    if (/wanxiang/i.test(name)) {
      throw new Error(`rime-ice archive unexpectedly contains ${name}`);
    }
  }

  prepareOwnedOutput(args.output);
  mkdirSync(dirname(args.output), { recursive: true });
  const staging = join(
    dirname(args.output),
    `.${basename(args.output)}.tmp-${process.pid}`,
  );
  rmSync(staging, { recursive: true, force: true });

  try {
    extractZip(entries, staging);
    applyRimeFlowOverlays(staging);
    const extensionSources = await prepareDictionaryExtensions(staging, args.refresh);
    writeDictionaryExtensionMetadata(join(staging, ".rimeflow"), extensionSources);
    writeDictionaryCatalog(staging, dictionaryCatalog);
    writeMetadata(staging, archivePath, extensionSources);
    renameSync(staging, args.output);
  } catch (error) {
    rmSync(staging, { recursive: true, force: true });
    throw error;
  }

  const manifest = JSON.parse(readFileSync(join(args.output, ".rimeflow/manifest.json"), "utf8"));
  console.log(
    `prepared ${manifest.component} ${manifest.version} at ${args.output} ` +
      `(${Object.keys(manifest.files).length} files)`,
  );
}

main().catch((error) => {
  console.error(`prepare-rime-ice: ${error.message}`);
  process.exitCode = 1;
});
