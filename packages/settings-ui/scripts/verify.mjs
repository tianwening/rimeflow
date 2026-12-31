import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const packageRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const outputRoot = join(packageRoot, "dist", "v1");
const manifestPath = join(outputRoot, "manifest.json");
const packageJson = JSON.parse(readFileSync(join(packageRoot, "package.json"), "utf8"));

if (!existsSync(manifestPath)) {
  throw new Error("dist/v1/manifest.json is missing; run npm run build first");
}

const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
if (manifest.schemaVersion !== 1) {
  throw new Error(`Unsupported manifest schema: ${manifest.schemaVersion}`);
}
if (manifest.name !== packageJson.name) {
  throw new Error(`Manifest package mismatch: ${manifest.name}`);
}
if (manifest.version !== packageJson.version) {
  throw new Error(`Manifest version mismatch: ${manifest.version}`);
}
if (manifest.artifact !== "index.html") {
  throw new Error(`Unexpected artifact name: ${manifest.artifact}`);
}

const artifactPath = join(outputRoot, manifest.artifact);
if (!existsSync(artifactPath)) {
  throw new Error(`Artifact is missing: ${artifactPath}`);
}
const artifact = readFileSync(artifactPath);
if (artifact.byteLength !== manifest.bytes) {
  throw new Error(`Artifact byte count mismatch: ${artifact.byteLength}`);
}
const digest = createHash("sha256").update(artifact).digest("hex");
if (digest !== manifest.sha256) {
  throw new Error(`Artifact checksum mismatch: ${digest}`);
}
const html = artifact.toString("utf8");
if (html.includes("__RIMEFLOW_STYLES__") || html.includes("__RIMEFLOW_SCRIPT__")) {
  throw new Error("Generated HTML contains unresolved build markers");
}
if (!html.includes("globalThis.webkit") || !html.includes("globalThis.chrome")) {
  throw new Error("Generated HTML does not contain the native bridge");
}

process.stdout.write(
  `Verified ${manifest.name}@${manifest.version} (${manifest.bytes} bytes, ${manifest.sha256})\n`,
);
