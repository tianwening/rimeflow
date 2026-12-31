import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const packageRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const outputRoot = join(packageRoot, "dist", "v1");
const manifestPath = join(outputRoot, "manifest.json");

const lockPaths = process.argv.slice(2);
if (lockPaths.length === 0) {
  throw new Error("Usage: node verify-lock.mjs <lock.json> [...]");
}
if (!existsSync(manifestPath)) {
  throw new Error("dist/v1/manifest.json is missing; run npm run build first");
}

const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
const artifactPath = join(outputRoot, manifest.artifact);
if (!existsSync(artifactPath)) {
  throw new Error(`Artifact is missing: ${artifactPath}`);
}
const artifact = readFileSync(artifactPath);
const digest = createHash("sha256").update(artifact).digest("hex");
if (artifact.byteLength !== manifest.bytes || digest !== manifest.sha256) {
  throw new Error("dist artifact does not match dist/v1/manifest.json; rebuild first");
}

for (const rawPath of lockPaths) {
  const lockPath = resolve(rawPath);
  if (!existsSync(lockPath)) {
    throw new Error(`Lock file is missing: ${lockPath}`);
  }
  const lock = JSON.parse(readFileSync(lockPath, "utf8"));
  if (lock.schemaVersion !== 1) {
    throw new Error(`Unsupported lock schema in ${lockPath}: ${lock.schemaVersion}`);
  }
  const expected = {
    package: manifest.name,
    version: manifest.version,
    artifact: manifest.artifact,
    sha256: manifest.sha256,
    bytes: manifest.bytes,
  };
  for (const [key, value] of Object.entries(expected)) {
    if (lock[key] !== value) {
      throw new Error(
        `${lockPath} ${key} mismatch: lock=${lock[key]} manifest=${value}. ` +
          "Update the pinned lock together with the shared settings UI build.",
      );
    }
  }
  process.stdout.write(
    `Lock OK ${lockPath} -> ${manifest.name}@${manifest.version} (${manifest.bytes} bytes, ${manifest.sha256})\n`,
  );
}
