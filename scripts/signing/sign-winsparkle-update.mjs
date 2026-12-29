#!/usr/bin/env node
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const ED25519_PKCS8_PREFIX = Buffer.from('302e020100300506032b657004220420', 'hex');
const ED25519_SPKI_PREFIX = Buffer.from('302a300506032b6570032100', 'hex');

function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (token === '--sign' || token === '--verify' || token === '--print-pubkey') {
      args.mode = token.slice(2);
    } else if (token.startsWith('--')) {
      const key = token.slice(2);
      const value = argv[++i];
      if (value === undefined) {
        throw new Error(`Option --${key} requires a value`);
      }
      args[key] = value;
    } else {
      throw new Error(`Unexpected positional argument: ${token}`);
    }
  }
  return args;
}

function loadPrivateKeyFromSeedFile(keyFilePath) {
  const rawText = fs.readFileSync(keyFilePath, 'utf8').trim();
  const seed = Buffer.from(rawText, 'base64');
  if (seed.length !== 32) {
    throw new Error(`Expected 32-byte base64 Ed25519 private seed, got ${seed.length} bytes`);
  }
  const pkcs8 = Buffer.concat([ED25519_PKCS8_PREFIX, seed]);
  return crypto.createPrivateKey({ key: pkcs8, format: 'der', type: 'pkcs8' });
}

function exportRawPublicKeyBase64(publicKey) {
  const spki = publicKey.export({ format: 'der', type: 'spki' });
  if (spki.length !== ED25519_SPKI_PREFIX.length + 32) {
    throw new Error(`Unexpected Ed25519 SPKI length: ${spki.length}`);
  }
  return spki.subarray(ED25519_SPKI_PREFIX.length).toString('base64');
}

function loadPublicKeyFromRawBase64(pubkeyBase64) {
  const raw = Buffer.from(pubkeyBase64.trim(), 'base64');
  if (raw.length !== 32) {
    throw new Error(`Expected 32-byte base64 Ed25519 public key, got ${raw.length} bytes`);
  }
  const spki = Buffer.concat([ED25519_SPKI_PREFIX, raw]);
  return crypto.createPublicKey({ key: spki, format: 'der', type: 'spki' });
}

function escapeXml(value) {
  return String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&apos;');
}

function requireOption(args, name) {
  if (!args[name]) {
    throw new Error(`Missing required option: --${name}`);
  }
  return args[name];
}

function formatRfc2822Utc(date) {
  return date.toUTCString().replace('GMT', '+0000');
}

function verifyAppcastAndFile(args) {
  const filePath = requireOption(args, 'file');
  const appcastPath = requireOption(args, 'appcast');
  let publicKey;
  if (args.pubkey) {
    publicKey = loadPublicKeyFromRawBase64(args.pubkey);
  } else if (args['key-file']) {
    const privateKey = loadPrivateKeyFromSeedFile(args['key-file']);
    publicKey = crypto.createPublicKey(privateKey);
  } else {
    throw new Error('Provide --pubkey or --key-file for verification');
  }

  const xml = fs.readFileSync(appcastPath, 'utf8');
  const sigMatch = xml.match(/sparkle:edSignature="([^"]+)"/);
  if (!sigMatch) {
    throw new Error(`sparkle:edSignature attribute not found in ${appcastPath}`);
  }
  const lengthMatch = xml.match(/\blength="(\d+)"/);
  if (!lengthMatch) {
    throw new Error(`length attribute not found in ${appcastPath}`);
  }

  const payload = fs.readFileSync(filePath);
  const expectedLength = Number(lengthMatch[1]);
  if (payload.length !== expectedLength) {
    throw new Error(`Length mismatch: appcast=${expectedLength}, file=${payload.length}`);
  }
  const signature = Buffer.from(sigMatch[1], 'base64');
  if (signature.length !== 64) {
    throw new Error(`Expected 64-byte Ed25519 signature, got ${signature.length} bytes`);
  }

  const valid = crypto.verify(null, payload, publicKey, signature);
  if (!valid) {
    throw new Error('Ed25519 signature verification failed');
  }

  const sha256 = crypto.createHash('sha256').update(payload).digest('hex');
  console.log(`Verified EdDSA signature and length (${payload.length} bytes, sha256=${sha256})`);
}

function signUpdateAndWriteAppcast(args) {
  const keyFile = requireOption(args, 'key-file');
  const filePath = requireOption(args, 'file');
  const outAppcast = requireOption(args, 'out-appcast');
  const version = requireOption(args, 'version');
  const shortVersion = args['short-version'] || version;
  const downloadUrl = requireOption(args, 'download-url');
  const appcastUrl = args['appcast-url'] || 'https://github.com/tianwening/rimeflow/releases/latest/download/windows-appcast.xml';
  const title = args.title || `RimeFlow Windows ${shortVersion}`;
  const minOs = args['min-os'] || '10.0.10240';

  const privateKey = loadPrivateKeyFromSeedFile(keyFile);
  const publicKey = crypto.createPublicKey(privateKey);
  const payload = fs.readFileSync(filePath);
  const signature = crypto.sign(null, payload, privateKey);
  if (signature.length !== 64) {
    throw new Error(`Unexpected Ed25519 signature length: ${signature.length}`);
  }
  if (!crypto.verify(null, payload, publicKey, signature)) {
    throw new Error('Internal error: self-verification of generated Ed25519 signature failed');
  }

  const signatureBase64 = signature.toString('base64');
  const sha256 = crypto.createHash('sha256').update(payload).digest('hex');
  const pubDate = formatRfc2822Utc(new Date());

  const xml = `<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>流韵输入法 Windows 更新频道</title>
    <link>${escapeXml(appcastUrl)}</link>
    <description>流韵输入法（RimeFlow）Windows 官方更新源</description>
    <language>zh</language>
    <item>
      <title>${escapeXml(title)}</title>
      <sparkle:minimumSystemVersion>${escapeXml(minOs)}</sparkle:minimumSystemVersion>
      <pubDate>${escapeXml(pubDate)}</pubDate>
      <enclosure url="${escapeXml(downloadUrl)}"
                 sparkle:os="windows"
                 sparkle:version="${escapeXml(version)}"
                 sparkle:shortVersionString="${escapeXml(shortVersion)}"
                 sparkle:edSignature="${escapeXml(signatureBase64)}"
                 length="${payload.length}"
                 type="application/octet-stream"/>
    </item>
  </channel>
</rss>
`;

  fs.mkdirSync(path.dirname(path.resolve(outAppcast)), { recursive: true });
  fs.writeFileSync(outAppcast, xml, 'utf8');

  if (args['out-sha256']) {
    const fileName = path.basename(filePath);
    fs.writeFileSync(args['out-sha256'], `${sha256}  ${fileName}\n`, 'utf8');
  }

  console.log(`Generated ${outAppcast} (version=${version}, length=${payload.length}, sha256=${sha256})`);
}

const args = parseArgs(process.argv.slice(2));
if (args.mode === 'print-pubkey') {
  const privateKey = loadPrivateKeyFromSeedFile(requireOption(args, 'key-file'));
  console.log(exportRawPublicKeyBase64(crypto.createPublicKey(privateKey)));
} else if (args.mode === 'sign') {
  signUpdateAndWriteAppcast(args);
} else if (args.mode === 'verify') {
  verifyAppcastAndFile(args);
} else {
  console.error(
    'Usage:\n' +
      '  sign-winsparkle-update.mjs --print-pubkey --key-file <path>\n' +
      '  sign-winsparkle-update.mjs --sign --key-file <path> --file <installer> --out-appcast <xml> --version <ver> --download-url <url> [--short-version <ver>] [--out-sha256 <path>]\n' +
      '  sign-winsparkle-update.mjs --verify (--pubkey <base64> | --key-file <path>) --file <installer> --appcast <xml>',
  );
  process.exit(2);
}
