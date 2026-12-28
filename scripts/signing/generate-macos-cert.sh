#!/usr/bin/env bash

set -euo pipefail

name="${RIMEFLOW_MACOS_SIGNING_NAME:-RimeFlow Development Signing}"
out_dir="${1:-${HOME}/.config/rimeflow/signing/macos}"
days="${RIMEFLOW_SIGNING_CERT_DAYS:-3650}"
passphrase="${RIMEFLOW_SIGNING_PASSPHRASE:-}"

if [[ -z "${passphrase}" ]]; then
  read -r -s -p "Signing key passphrase: " passphrase
  printf '\n'
fi

if [[ -z "${passphrase}" ]]; then
  echo "Refusing to create an unencrypted signing key." >&2
  exit 1
fi

umask 077
mkdir -p "${out_dir}"

key="${out_dir}/rimeflow-macos-signing.key"
cert="${out_dir}/rimeflow-macos-signing.crt"
p12="${out_dir}/rimeflow-macos-signing.p12"
conf="${out_dir}/rimeflow-macos-signing.cnf"

cat > "${conf}" <<EOF
[req]
prompt = no
distinguished_name = dn
x509_extensions = code_signing

[dn]
CN = ${name}
O = RimeFlow

[code_signing]
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature
extendedKeyUsage = codeSigning
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid:always
EOF

openssl req -x509 -newkey rsa:3072 -sha256 -days "${days}" \
  -keyout "${key}" -out "${cert}" -config "${conf}" \
  -passout "pass:${passphrase}"

if openssl pkcs12 -help 2>&1 | grep -q -- "-legacy"; then
  openssl pkcs12 -export -legacy \
    -inkey "${key}" -in "${cert}" -out "${p12}" \
    -name "${name}" -passin "pass:${passphrase}" -passout "pass:${passphrase}"
else
  openssl pkcs12 -export \
    -inkey "${key}" -in "${cert}" -out "${p12}" \
    -name "${name}" -passin "pass:${passphrase}" -passout "pass:${passphrase}"
fi

chmod 600 "${key}" "${cert}" "${p12}" "${conf}"

cat <<EOF
Created stable self-signed macOS code signing identity.

Identity name: ${name}
Certificate:   ${cert}
PKCS#12:       ${p12}

The identity is stable across rebuilds as long as the certificate and private key
are reused. It is not a substitute for an Apple Developer ID: Gatekeeper will
require users to explicitly trust this certificate, and notarization is unavailable.

To use locally, import the PKCS#12 into your login keychain with the Keychain
Access app (or 'security import') and allow codesign to use the key. Never commit
the private key or PKCS#12 file.
EOF
