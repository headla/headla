#!/bin/sh
# Installs OWASP ZAP, the scanner of the attack scan (.github/scripts/attack-scan.sh), at its exact pinned version, and prints the
# folder it is in. It takes the official Linux package (no container), checks its published SHA-256 and does nothing when that
# version is there already. ZAP needs Java 17 or newer from the system's package manager (Ubuntu: openjdk-21-jre-headless).
#
# HEADLA_ZAP_DIR names the folder that holds the versions (default ~/.cache/headla-zap). To raise the version, change both lines
# below: the checksum of the "Linux" package stands in https://raw.githubusercontent.com/zaproxy/zap-admin/master/ZapVersions.xml.
# check-pins.sh checks that both stay exact.
set -eu
ZAP_VERSION="=2.17.1"
ZAP_SHA256="422ef5424c291a6ed7154894e83df3f4e6fbad511465c0ceaf0fc47b0eb24a58"

version="${ZAP_VERSION#=}"
home="${HEADLA_ZAP_DIR:-$HOME/.cache/headla-zap}"
folder="$home/ZAP_$version"
if ! java -version >/dev/null 2>&1; then
  echo "zap-tools.sh: ZAP needs Java 17 or newer (Ubuntu: sudo apt-get install openjdk-21-jre-headless)" >&2
  exit 2
fi
if [ ! -f "$folder/zap-$version.jar" ]; then
  mkdir -p "$home"
  fresh=$(mktemp -d "$home/fresh.XXXXXX")
  trap 'rm -rf "$fresh"' EXIT INT TERM
  curl -fsSL -o "$fresh/zap.tar.gz" \
    "https://github.com/zaproxy/zaproxy/releases/download/v$version/ZAP_${version}_Linux.tar.gz"
  echo "$ZAP_SHA256  $fresh/zap.tar.gz" | sha256sum -c - >&2
  tar -xzf "$fresh/zap.tar.gz" -C "$fresh"
  rm -rf "$folder"
  mv "$fresh/ZAP_$version" "$folder"
fi
echo "$folder"
