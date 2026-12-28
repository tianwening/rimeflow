#!/usr/bin/env node

import { existsSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const checks = [
  ["clients/windows/LICENSE.txt", /GNU GENERAL PUBLIC LICENSE/i],
  ["clients/windows/librime/LICENSE", /Redistribution and use in source and binary forms/i],
  ["clients/macos/LICENSE.txt", /GNU GENERAL PUBLIC LICENSE/i],
  ["clients/macos/librime/LICENSE", /Redistribution and use in source and binary forms/i],
  ["clients/android/LICENSE", /GNU GENERAL PUBLIC LICENSE/i],
  [
    "clients/android/app/src/main/jni/librime/LICENSE",
    /Redistribution and use in source and binary forms/i,
  ],
  ["server/LICENSE", /GNU AFFERO GENERAL PUBLIC LICENSE/i],
  ["LICENSE", /Apache License/i],
];

let failures = 0;
for (const [relativePath, pattern] of checks) {
  const absolutePath = resolve(root, relativePath);
  if (!existsSync(absolutePath)) {
    console.error(`missing license file: ${relativePath}`);
    failures += 1;
    continue;
  }

  const text = readFileSync(absolutePath, "utf8");
  if (!pattern.test(text)) {
    console.error(`unexpected license text: ${relativePath}`);
    failures += 1;
  } else {
    console.log(`ok: ${relativePath}`);
  }
}

if (failures > 0) {
  process.exitCode = 1;
}
