#!/usr/bin/env node

import { appendFileSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pins = JSON.parse(
  readFileSync(resolve(root, ".github/upstream-pins.json"), "utf8"),
);

const token = process.env.GITHUB_TOKEN;
const headers = {
  Accept: "application/vnd.github+json",
  "User-Agent": "rimeflow-upstream-check",
  "X-GitHub-Api-Version": "2022-11-28",
  ...(token ? { Authorization: `Bearer ${token}` } : {}),
};

async function api(path) {
  const response = await fetch(`https://api.github.com${path}`, { headers });
  if (!response.ok) {
    throw new Error(`GitHub API ${path} returned ${response.status}`);
  }
  return response.json();
}

const lines = [
  "| 客户端 | 当前固定版本 | 上游最新发布 | 状态 | Fork 关系 |",
  "| --- | --- | --- | --- | --- |",
];

for (const client of pins.clients) {
  const [release, upstreamRepo, forkRepo] = await Promise.all([
    api(`/repos/${client.upstream}/releases/latest`),
    api(`/repos/${client.upstream}`),
    api(`/repos/${client.fork}`),
  ]);

  const latestTag = release.tag_name;
  const upToDate = latestTag === client.ref;
  const forkValid =
    forkRepo.fork === true &&
    forkRepo.parent?.full_name === client.upstream &&
    forkRepo.default_branch === upstreamRepo.default_branch;

  lines.push(
    `| ${client.id} | \`${client.ref}\` | [\`${latestTag}\`](${release.html_url}) | ${
      upToDate ? "已是最新" : "发现新发布"
    } | ${forkValid ? "正常" : "需检查"} |`,
  );

  if (!forkValid) {
    console.error(`${client.id}: fork relationship or default branch is unexpected`);
    process.exitCode = 1;
  }

  console.log(
    `${client.id}: pinned=${client.ref} latest=${latestTag} fork=${client.fork} ` +
      `default_branch=${upstreamRepo.default_branch}`,
  );
}

const summary = `${lines.join("\n")}\n`;
if (process.env.GITHUB_STEP_SUMMARY) {
  appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary);
}
console.log(summary);
