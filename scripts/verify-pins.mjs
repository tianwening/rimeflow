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

function isAncestor(base, commit, cwd) {
  try {
    git(["merge-base", "--is-ancestor", base, commit], cwd);
    return true;
  } catch {
    return false;
  }
}

function ensureBaseCommit(client, cwd) {
  try {
    git(["cat-file", "-e", `${client.base_commit}^{commit}`], cwd);
    return;
  } catch {
    // Shallow CI checkouts do not contain the upstream tag commit yet.
  }

  for (const remote of ["origin", "upstream"]) {
    try {
      git(["fetch", "--no-tags", "--depth=1", remote, client.ref], cwd);
      git(["cat-file", "-e", `${client.base_commit}^{commit}`], cwd);
      return;
    } catch {
      // Try the next remote or fall through to the explicit failure below.
    }
  }

  throw new Error(
    `${client.id}: unable to fetch base commit ${client.base_commit} from origin/upstream`,
  );
}

function verifyBaseAncestry(client, cwd) {
  if (isAncestor(client.base_commit, client.commit, cwd)) {
    return;
  }

  if (git(["rev-parse", "--is-shallow-repository"], cwd) !== "true") {
    throw new Error("not an ancestor");
  }

  ensureBaseCommit(client, cwd);
  if (isAncestor(client.base_commit, client.commit, cwd)) {
    return;
  }

  // Connect the shallow boundary with a small amount of history before
  // falling back to unshallowing the repository.
  for (const depth of [50, 500]) {
    for (const remote of ["origin", "upstream"]) {
      try {
        git(["fetch", "--no-tags", `--depth=${depth}`, remote, client.commit], cwd);
        if (isAncestor(client.base_commit, client.commit, cwd)) {
          return;
        }
      } catch {
        // Try the next remote/depth.
      }
    }
  }

  for (const remote of ["origin", "upstream"]) {
    try {
      git(["fetch", "--no-tags", "--unshallow", remote], cwd);
      if (isAncestor(client.base_commit, client.commit, cwd)) {
        return;
      }
    } catch {
      // Try the next remote.
    }
  }

  throw new Error("not an ancestor");
}

let failures = 0;

function librimeCommit(client) {
  const cwd = resolve(root, client.path);
  return git(["rev-parse", `HEAD:${client.librime_path}`], cwd);
}

const sharedLibrimeCommits = new Set();

for (const client of pins.clients) {
  const actualHead = git(["rev-parse", "HEAD"], resolve(root, client.path));
  if (actualHead !== client.commit) {
    console.error(
      `${client.id}: HEAD ${actualHead} does not match pinned commit ${client.commit}`,
    );
    failures += 1;
  } else {
    console.log(
      `${client.id}: HEAD matches pinned ${client.ref} commit (${client.commit.slice(0, 12)})`,
    );
  }

  if (client.base_commit) {
    const cwd = resolve(root, client.path);
    try {
      verifyBaseAncestry(client, cwd);
    } catch (error) {
      console.error(
        `${client.id}: pinned commit ${client.commit} does not descend from base ${client.base_commit}`,
      );
      failures += 1;
    }
  }

  if (client.librime_path && client.librime_commit) {
    const actualLibrime = librimeCommit(client);
    if (actualLibrime !== client.librime_commit) {
      console.error(
        `${client.id}: librime gitlink ${actualLibrime} does not match ${client.librime_commit}`,
      );
      failures += 1;
    } else {
      console.log(
        `${client.id}: librime ${client.librime_version} (${actualLibrime.slice(0, 12)})`,
      );
    }
    sharedLibrimeCommits.add(client.librime_commit);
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

if (sharedLibrimeCommits.size > 1) {
  console.error(
    `clients pin different librime commits: ${[...sharedLibrimeCommits].join(", ")}`,
  );
  failures += 1;
}

if (failures > 0) {
  process.exitCode = 1;
} else {
  console.log("All Phase 0 submodule pins are consistent.");
}
