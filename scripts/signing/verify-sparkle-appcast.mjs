#!/usr/bin/env node
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const ED25519_SPKI_PREFIX = Buffer.from('302a300506032b6570032100', 'hex');

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const token = argv[index];
    if (!token.startsWith('--')) {
      throw new Error(`Unexpected positional argument: ${token}`);
    }
    const key = token.slice(2);
    const value = argv[index + 1];
    if (value === undefined) {
      throw new Error(`Option --${key} requires a value`);
    }
    args[key] = value;
    index += 1;
  }
  return args;
}

function requireOption(args, name) {
  if (!args[name]) {
    throw new Error(`Missing required option: --${name}`);
  }
  return args[name];
}

function decodeXml(value) {
  return value
    .replaceAll('&quot;', '"')
    .replaceAll('&apos;', "'")
    .replaceAll('&lt;', '<')
    .replaceAll('&gt;', '>')
    .replaceAll('&amp;', '&');
}

function attribute(tag, name) {
  const escapedName = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const match = tag.match(new RegExp(`(?:^|\\s)${escapedName}="([^"]*)"`));
  return match ? decodeXml(match[1]) : null;
}

function loadPublicKey(args) {
  let rawBase64;
  if (args['public-key']) {
    rawBase64 = args['public-key'];
  } else if (args['info-plist']) {
    const plist = fs.readFileSync(args['info-plist'], 'utf8');
    const match = plist.match(/<key>SUPublicEDKey<\/key>\s*<string>([^<]+)<\/string>/);
    if (!match) {
      throw new Error(`SUPublicEDKey was not found in ${args['info-plist']}`);
    }
    rawBase64 = match[1].trim();
  } else {
    throw new Error('Provide --public-key or --info-plist');
  }

  if (rawBase64.includes('{{')) {
    throw new Error('SUPublicEDKey is an unresolved placeholder');
  }
  const raw = Buffer.from(rawBase64.trim(), 'base64');
  if (raw.length !== 32) {
    throw new Error(`Expected a 32-byte Ed25519 public key, got ${raw.length} bytes`);
  }
  return crypto.createPublicKey({
    key: Buffer.concat([ED25519_SPKI_PREFIX, raw]),
    format: 'der',
    type: 'spki',
  });
}

function verifySha256Sidecar(packagePath, sidecarPath) {
  const line = fs.readFileSync(sidecarPath, 'utf8').trim().split(/\r?\n/)[0].trim();
  const match = line.match(/^([0-9a-fA-F]{64})\s+\*?(.+)$/);
  if (!match) {
    throw new Error(`Invalid checksum file: ${sidecarPath}`);
  }
  const expectedName = path.basename(packagePath);
  if (path.basename(match[2].trim()) !== expectedName) {
    throw new Error(`Checksum file names ${match[2].trim()}, expected ${expectedName}`);
  }
  const expected = match[1].toLowerCase();
  const actual = crypto.createHash('sha256').update(fs.readFileSync(packagePath)).digest('hex');
  if (actual !== expected) {
    throw new Error(`SHA-256 mismatch for ${expectedName}`);
  }
  return actual;
}

function verifyAppcast(args) {
  const appcastPath = requireOption(args, 'appcast');
  const packagePath = requireOption(args, 'package');
  const xml = fs.readFileSync(appcastPath, 'utf8');
  const items = [...xml.matchAll(/<item\b[\s\S]*?<\/item>/g)];
  if (items.length !== 1) {
    throw new Error(`Expected exactly one appcast item, found ${items.length}`);
  }
  const item = items[0][0];
  const enclosureMatch = item.match(/<enclosure\b[^>]*>/);
  if (!enclosureMatch) {
    throw new Error('Appcast enclosure is missing');
  }
  const enclosure = enclosureMatch[0];
  const version = attribute(enclosure, 'sparkle:version');
  const shortVersion = attribute(enclosure, 'sparkle:shortVersionString');
  const downloadUrl = attribute(enclosure, 'url');
  const signatureBase64 = attribute(enclosure, 'sparkle:edSignature');
  const lengthRaw = attribute(enclosure, 'length');
  if (!version || !shortVersion || !downloadUrl || !signatureBase64 || !lengthRaw) {
    throw new Error('Appcast enclosure is missing required Sparkle attributes');
  }

  const expectedVersion = args['expected-version'];
  const expectedArch = args['expected-arch'];
  const repository = args.repository || 'tianwening/rimeflow';
  if (expectedVersion) {
    if (version !== expectedVersion || shortVersion !== expectedVersion) {
      throw new Error(`Appcast version ${version}/${shortVersion} does not match ${expectedVersion}`);
    }
  }
  if (expectedArch) {
    const expectedPackageName = expectedVersion
      ? `RimeFlow-${expectedVersion}-${expectedArch}.pkg`
      : path.basename(packagePath);
    if (path.basename(packagePath) !== expectedPackageName) {
      throw new Error(`Package name ${path.basename(packagePath)} does not match ${expectedPackageName}`);
    }
    const linkMatch = xml.match(/<link>([^<]+)<\/link>/);
    const expectedFeed = `https://github.com/${repository}/releases/latest/download/appcast-${expectedArch}.xml`;
    if (!linkMatch || decodeXml(linkMatch[1].trim()) !== expectedFeed) {
      throw new Error(`Appcast feed URL does not match ${expectedFeed}`);
    }
    if (args.tag) {
      const expectedDownload =
        `https://github.com/${repository}/releases/download/${args.tag}/${expectedPackageName}`;
      if (downloadUrl !== expectedDownload) {
        throw new Error(`Appcast download URL mismatch: ${downloadUrl}`);
      }
    }
  }

  const payload = fs.readFileSync(packagePath);
  const declaredLength = Number(lengthRaw);
  if (!Number.isSafeInteger(declaredLength) || declaredLength !== payload.length) {
    throw new Error(`Appcast length mismatch: declared ${lengthRaw}, actual ${payload.length}`);
  }

  const signature = Buffer.from(signatureBase64, 'base64');
  if (signature.length !== 64) {
    throw new Error(`Expected a 64-byte Ed25519 signature, got ${signature.length} bytes`);
  }
  const publicKey = loadPublicKey(args);
  if (!crypto.verify(null, payload, publicKey, signature)) {
    throw new Error('Sparkle Ed25519 signature verification failed');
  }

  const sha256 = args['sha256-file']
    ? verifySha256Sidecar(packagePath, args['sha256-file'])
    : crypto.createHash('sha256').update(payload).digest('hex');
  const archSuffix = expectedArch ? ` ${expectedArch}` : '';
  console.log(
    `Verified Sparkle appcast: version=${version}${archSuffix} bytes=${payload.length} sha256=${sha256}`,
  );
}

try {
  verifyAppcast(parseArgs(process.argv.slice(2)));
} catch (error) {
  console.error(`error: ${error instanceof Error ? error.message : String(error)}`);
  process.exit(1);
}
