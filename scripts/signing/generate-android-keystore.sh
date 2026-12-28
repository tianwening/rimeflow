#!/usr/bin/env bash

set -euo pipefail

out_dir="${1:-${HOME}/.config/rimeflow/signing/android}"
alias_name="${RIMEFLOW_ANDROID_KEY_ALIAS:-rimeflow}"
days="${RIMEFLOW_SIGNING_CERT_DAYS:-10000}"
keystore="${out_dir}/rimeflow-release.jks"

if [[ -f "${keystore}" ]]; then
  echo "Refusing to overwrite existing keystore: ${keystore}" >&2
  exit 1
fi

passphrase="${RIMEFLOW_SIGNING_PASSPHRASE:-}"
if [[ -z "${passphrase}" ]]; then
  read -r -s -p "Keystore passphrase: " passphrase
  printf '\n'
fi

if [[ -z "${passphrase}" ]]; then
  echo "Refusing to create an unencrypted signing key." >&2
  exit 1
fi

umask 077
mkdir -p "${out_dir}"

keytool -genkeypair -v \
  -keystore "${keystore}" \
  -storetype PKCS12 \
  -alias "${alias_name}" \
  -keyalg RSA \
  -keysize 4096 \
  -validity "${days}" \
  -dname "CN=RimeFlow, O=RimeFlow" \
  -storepass "${passphrase}" \
  -keypass "${passphrase}"

chmod 600 "${keystore}"

cat <<EOF
Created stable Android release keystore.

Alias:    ${alias_name}
Keystore: ${keystore}

Keep this file and its passphrase offline-safe. Losing it prevents future APKs
from upgrading installs signed with this key. Never commit it to Git.
