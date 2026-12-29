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
const pin = JSON.parse(readFileSync(pinPath, "utf8"));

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

function writeMetadata(output, archivePath) {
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
    writeMetadata(staging, archivePath);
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
