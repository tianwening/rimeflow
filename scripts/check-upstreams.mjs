#!/usr/bin/env node

import { appendFileSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pins = JSON.parse(
  readFileSync(resolve(root, ".github/upstream-pins.json"), "utf8"),
);
const rimeIcePin = JSON.parse(
  readFileSync(resolve(root, "resources/rime-ice/pin.json"), "utf8"),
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

// rime-ice keeps a legacy rolling "nightly" release next to its dated stable
// releases, and /releases/latest can return that nightly tag. Pick the newest
// dated, non-prerelease release explicitly instead.
const rimeIceReleases = await api(`/repos/iDvel/rime-ice/releases?per_page=100`);
const latestRimeIce = rimeIceReleases
  .filter(
    (release) =>
      !release.draft &&
      !release.prerelease &&
      /^\d{4}\.\d{2}\.\d{2}$/.test(release.tag_name),
  )
  .sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at))[0];
if (!latestRimeIce) {
  throw new Error("No dated stable release found for iDvel/rime-ice");
}
const rimeIceUpToDate = latestRimeIce.tag_name === rimeIcePin.version;
const tagRef = await api(`/repos/iDvel/rime-ice/git/ref/tags/${rimeIcePin.version}`);
let tagCommit = tagRef.object?.sha;
if (tagRef.object?.type === "tag") {
  const annotated = await api(`/repos/iDvel/rime-ice/git/tags/${tagRef.object.sha}`);
  tagCommit = annotated.object?.sha;
}
if (tagCommit && tagCommit !== rimeIcePin.upstream.commit) {
  console.error(
    `rime-ice: pinned commit ${rimeIcePin.upstream.commit} does not match tag ${rimeIcePin.version} (${tagCommit})`,
  );
  process.exitCode = 1;
}

lines.push(
  "",
  "| 输入方案资源 | 当前固定版本 | 上游最新发布 | 状态 |",
  "| --- | --- | --- | --- |",
  `| 雾凇拼音 (iDvel/rime-ice) | \`${rimeIcePin.version}\` | [\`${latestRimeIce.tag_name}\`](${latestRimeIce.html_url}) | ${
    rimeIceUpToDate ? "已是最新" : "发现新发布"
  } |`,
);
console.log(
  `rime-ice: pinned=${rimeIcePin.version} latest=${latestRimeIce.tag_name} ` +
    `commit=${rimeIcePin.upstream.commit.slice(0, 12)}`,
);

const summary = `${lines.join("\n")}\n`;
if (process.env.GITHUB_STEP_SUMMARY) {
  appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary);
}
console.log(summary);
