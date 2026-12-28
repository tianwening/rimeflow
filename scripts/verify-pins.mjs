#!/usr/bin/env node

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pinsPath = resolve(root, ".github/upstream-pins.json");
const pins = JSON.parse(readFileSync(pinsPath, "utf8"));
const checkRemotes = process.argv.includes("--remotes");

function git(args, cwd = root) {
  return execFileSync("git", args, {
    cwd,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  }).trim();
}

function normalizeRemote(url) {
  return url.replace(/\.git$/, "").toLowerCase();
}

let failures = 0;

for (const client of pins.clients) {
  const actualHead = git(["rev-parse", "HEAD"], resolve(root, client.path));
  if (actualHead !== client.commit) {
    console.error(
      `${client.id}: HEAD ${actualHead} does not match pinned commit ${client.commit}`,
    );
    failures += 1;
  } else {
    console.log(`${client.id}: HEAD matches ${client.ref} (${client.commit.slice(0, 12)})`);
  }

  const stageLine = git(["ls-files", "--stage", "--", client.path]);
  const indexCommit = stageLine.split(/\s+/)[1];
  if (indexCommit !== client.commit) {
    console.error(
      `${client.id}: superproject gitlink ${indexCommit ?? "<missing>"} does not match ${client.commit}`,
    );
    failures += 1;
  }

  if (checkRemotes) {
    const cwd = resolve(root, client.path);
    const origin = git(["remote", "get-url", "origin"], cwd);
    const upstream = git(["remote", "get-url", "upstream"], cwd);

    if (normalizeRemote(origin) !== normalizeRemote(client.fork_url)) {
      console.error(`${client.id}: origin is ${origin}, expected ${client.fork_url}`);
      failures += 1;
    }
    if (normalizeRemote(upstream) !== normalizeRemote(client.upstream_url)) {
      console.error(
        `${client.id}: upstream is ${upstream}, expected ${client.upstream_url}`,
      );
      failures += 1;
    }
  }
}

if (failures > 0) {
  process.exitCode = 1;
} else {
  console.log("All Phase 0 submodule pins are consistent.");
}
