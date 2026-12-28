#!/usr/bin/env bash
# Generate RimeFlow's long-lived self-signed macOS code signing identity.
#
# macOS TCC records app permissions against the designated requirement.
# Ad-hoc signatures bind that requirement to a cdhash that changes on every
# rebuild; a fixed certificate binds it to the certificate leaf instead, so
# updates signed with the same certificate keep their permissions.

set -euo pipefail

name="${RIMEFLOW_MACOS_SIGNING_NAME:-RimeFlow Stable Signing}"
out_dir="${1:-${HOME}/.config/rimeflow/signing/macos}"
days="${RIMEFLOW_SIGNING_CERT_DAYS:-7300}"
bits="${RIMEFLOW_SIGNING_KEY_BITS:-2048}"

p12="${out_dir}/rimeflow-macos-signing.p12"
pass_file="${p12}.passphrase"
cert="${out_dir}/rimeflow-macos-signing.crt"
conf="${out_dir}/rimeflow-macos-signing.cnf"

if [[ -e "${p12}" || -e "${pass_file}" || -e "${cert}" ]]; then
  echo "Refusing to overwrite existing signing material in ${out_dir}." >&2
  echo "Back up or move the existing files before generating a new certificate." >&2
  exit 1
fi

umask 077
mkdir -p "${out_dir}"

passphrase="$(openssl rand -hex 16)"
key="$(mktemp "${out_dir}/rimeflow-macos-key.XXXXXX")"
cleanup() {
  if [[ -e "${key}" ]]; then
    rm "${key}"
  fi
}
trap cleanup EXIT

cat > "${conf}" <<EOF
[req]
prompt = no
distinguished_name = dn
x509_extensions = code_signing

[dn]
CN = ${name}

[code_signing]
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
subjectKeyIdentifier = hash
EOF

openssl req -x509 -newkey "rsa:${bits}" -nodes -sha256 -days "${days}" \
  -keyout "${key}" -out "${cert}" -config "${conf}"

if openssl pkcs12 -help 2>&1 | grep -q -- "-legacy"; then
  openssl pkcs12 -export -legacy \
    -inkey "${key}" -in "${cert}" -out "${p12}" \
    -name "${name}" -passout "pass:${passphrase}"
else
  openssl pkcs12 -export \
    -inkey "${key}" -in "${cert}" -out "${p12}" \
    -name "${name}" -passout "pass:${passphrase}"
fi

printf '%s\n' "${passphrase}" > "${pass_file}"
chmod 600 "${p12}" "${pass_file}" "${conf}"
chmod 644 "${cert}"

fingerprint="$(openssl x509 -in "${cert}" -noout -fingerprint -sha1 | sed 's/^.*=//')"

cat <<EOF
Created RimeFlow stable self-signed macOS code signing identity.

Identity name: ${name}
SHA-1:         ${fingerprint}
Certificate:   ${cert}
PKCS#12:       ${p12}
Passphrase:    ${pass_file}

Back up the PKCS#12 file and its passphrase offline. Losing or replacing this
certificate makes existing installations look like a new app, so users must
grant permissions again.

Local import and verification:
  scripts/signing/import-mac-cert.sh "${p12}" "${pass_file}"

GitHub Secrets (repo tianwening/rimeflow):
  base64 -i "${p12}" | gh secret set MACOS_CERTIFICATE --repo tianwening/rimeflow
  gh secret set MACOS_CERTIFICATE_PASSWORD --repo tianwening/rimeflow < "${pass_file}"

The certificate is self-signed and not trusted by macOS. Gatekeeper will still
warn; codesign and TCC use the stable certificate-bound identity. Never commit
the PKCS#12 file, private key, or passphrase.
EOF
