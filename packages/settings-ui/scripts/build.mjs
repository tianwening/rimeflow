import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const packageRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const sourceRoot = join(packageRoot, "src");
const outputRoot = join(packageRoot, "dist", "v1");
const moduleOrder = ["domain.js", "mock.js", "bridge.js", "app.js"];
const styleMarker = "/*__RIMEFLOW_STYLES__*/";
const scriptMarker = "/*__RIMEFLOW_SCRIPT__*/";

function stripModuleSyntax(source, fileName) {
  const stripped = source
    .replace(/^\s*import[\s\S]*?from\s+["'][^"']+["'];?\s*$/gm, "")
    .replace(/^\s*export\s+(?=(?:async\s+)?(?:function|const|let|var|class)\b)/gm, "");
  if (/^\s*(?:import|export)\s/m.test(stripped)) {
    throw new Error(`Unsupported module syntax remained in ${fileName}`);
  }
  return stripped.trim();
}

function bundleScript() {
  const modules = moduleOrder.map((fileName) => {
    const source = readFileSync(join(sourceRoot, fileName), "utf8");
    return `// ${fileName}\n${stripModuleSyntax(source, fileName)}`;
  });
  return [
    "(() => {",
    '"use strict";',
    ...modules,
    "})();",
  ].join("\n\n").replaceAll("</script", "<\\/script");
}

function build() {
  const templatePath = join(sourceRoot, "index.html");
  const template = readFileSync(templatePath, "utf8");
  if (!template.includes(styleMarker) || !template.includes(scriptMarker)) {
    throw new Error("index.html is missing build markers");
  }
  const styles = readFileSync(join(sourceRoot, "styles.css"), "utf8");
  const script = bundleScript();
  const html = template
    .replace(styleMarker, () => styles)
    .replace(scriptMarker, () => script);
  if (html.includes(styleMarker) || html.includes(scriptMarker)) {
    throw new Error("Build markers remained in generated HTML");
  }

  const packageJson = JSON.parse(
    readFileSync(join(packageRoot, "package.json"), "utf8"),
  );
  const htmlBuffer = Buffer.from(html, "utf8");
  const sha256 = createHash("sha256").update(htmlBuffer).digest("hex");
  const manifest = {
    schemaVersion: 1,
    name: packageJson.name,
    version: packageJson.version,
    artifact: "index.html",
    sha256,
    bytes: htmlBuffer.byteLength,
  };

  mkdirSync(outputRoot, { recursive: true });
  writeFileSync(join(outputRoot, "index.html"), htmlBuffer);
  writeFileSync(
    join(outputRoot, "manifest.json"),
    `${JSON.stringify(manifest, null, 2)}\n`,
    "utf8",
  );
  process.stdout.write(
    `Built ${packageJson.name}@${packageJson.version} -> ${join(outputRoot, "index.html")}\n`,
  );
  process.stdout.write(`SHA-256 ${sha256}\n`);
}

build();
