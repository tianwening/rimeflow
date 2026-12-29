#!/usr/bin/env node
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const PKCS8_PREFIX_LEN = 16; // 302e020100300506032b657004220420 + 32-byte seed
const SPKI_PREFIX_LEN = 12; // 302a300506032b6570032100 + 32-byte pubkey

function parseArgs(argv) {
  let outPath = path.join(
    os.homedir(),
    '.config',
    'rimeflow',
    'signing',
    'windows',
    'winsparkle_ed25519_private.key',
  );
  let printPubkeyOnly = false;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--out') {
      outPath = argv[++i];
      if (!outPath) {
        throw new Error('--out requires a file path');
      }
    } else if (arg === '--help' || arg === '-h') {
      console.log('Usage: generate-winsparkle-key.mjs [--out <private-key-path>] [--print-pubkey-only]');
      process.exit(0);
    } else if (arg === '--print-pubkey-only') {
      printPubkeyOnly = true;
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }
  return { outPath, printPubkeyOnly };
}

const { outPath, printPubkeyOnly } = parseArgs(process.argv.slice(2));
if (fs.existsSync(outPath)) {
  throw new Error(`Refusing to overwrite existing key file: ${outPath}`);
}

fs.mkdirSync(path.dirname(outPath), { recursive: true, mode: 0o700 });

const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519');
const pkcs8 = privateKey.export({ format: 'der', type: 'pkcs8' });
const spki = publicKey.export({ format: 'der', type: 'spki' });
if (pkcs8.length !== PKCS8_PREFIX_LEN + 32 || spki.length !== SPKI_PREFIX_LEN + 32) {
  throw new Error('Unexpected Ed25519 DER key length');
}

const seedBase64 = pkcs8.subarray(PKCS8_PREFIX_LEN).toString('base64');
const pubkeyBase64 = spki.subarray(SPKI_PREFIX_LEN).toString('base64');

fs.writeFileSync(outPath, `${seedBase64}\n`, { encoding: 'utf8', mode: 0o600, flag: 'wx' });
fs.chmodSync(outPath, 0o600);

if (printPubkeyOnly) {
  console.log(pubkeyBase64);
} else {
  console.log(`Generated WinSparkle Ed25519 private key at: ${outPath}`);
  console.log(`EdDSA public key (Base64, 32 bytes): ${pubkeyBase64}`);
}
