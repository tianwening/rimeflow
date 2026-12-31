import { createServer } from "node:http";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const packageRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const outputRoot = join(packageRoot, "dist", "v1");
const port = Number(process.argv[2] || process.env.PORT || 4173);
const host = process.env.HOST || "127.0.0.1";
const files = {
  "/": { name: "index.html", type: "text/html; charset=utf-8" },
  "/index.html": { name: "index.html", type: "text/html; charset=utf-8" },
  "/manifest.json": { name: "manifest.json", type: "application/json; charset=utf-8" },
};

if (!existsSync(join(outputRoot, "index.html"))) {
  throw new Error("dist/v1/index.html is missing; run npm run build first");
}

const server = createServer((request, response) => {
  const pathname = new URL(request.url || "/", `http://${host}`).pathname;
  const file = files[pathname];
  if (!file) {
    response.writeHead(404, { "content-type": "text/plain; charset=utf-8" });
    response.end("Not found");
    return;
  }
  const content = readFileSync(join(outputRoot, file.name));
  response.writeHead(200, {
    "content-type": file.type,
    "content-length": content.byteLength,
    "cache-control": "no-store",
  });
  response.end(content);
});

server.listen(port, host, () => {
  process.stdout.write(`Settings UI preview: http://${host}:${port}/\n`);
});
