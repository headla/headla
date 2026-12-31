#!/bin/sh
# Makes the reference pictures of the look review of issue #403 (shots/review-403/mantine-<name>-<width>.png), which the
# `ui-review-403` self-test step puts beside its own pictures. Outside CI that step runs this script itself when the kept
# pictures were not made from the page kept here (issue #517). By hand, from the repository root:
#
#   crates/check/look/review-403/make.sh
#
# The sources here are copied to shots/review-403/reference/ (git-ignored), the pinned packages of package-lock.json are
# installed there, the reference page is bundled and run.mjs takes one picture of each control at 1440 and 390 px with the
# headless test browser named by HEADLA_CHROMIUM (started with the flags of HEADLA_CHROMIUM_ARGS). Without the pinned Node.js
# on the PATH, the script fetches it once from nodejs.org, checks its SHA-256 and keeps it in ~/.cache/headla (outside the
# worktree, so it never travels with shots/). The pictures are then kept beside this script in pictures/ (committed), which
# the step copies next to its own pictures (issue #520). The checksums of the page's sources are written there last, in
# made-from.txt: the step makes the pictures again only when a source no longer matches them.
set -eu
NODE_VERSION=24.22.3
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
work="$root/shots/review-403/reference"
sources="app.jsx index.html run.mjs package.json package-lock.json"
mkdir -p "$work" "$here/pictures"
rm -f "$here/pictures/made-from.txt"

if [ "$(node --version 2>/dev/null || true)" != "v$NODE_VERSION" ]; then
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) arch=linux-x64 sum=4f2b175a6d53a5c617a80dba2676238a0688cef28c6da4eba35c7d844e66fcfb ;;
    Linux-aarch64) arch=linux-arm64 sum=6e51a2ada00f0011cc266f65d98922b403d7ad88f809ca2aa615a5fe1ce6e86c ;;
    *) echo "no pinned Node.js v$NODE_VERSION for $(uname -s)-$(uname -m): install it and run this again" >&2; exit 1 ;;
  esac
  cache="$HOME/.cache/headla"
  dir="$cache/node-v$NODE_VERSION-$arch"
  # Several self-tests on one server may fetch it at once: each run downloads and unpacks in a folder of its own and puts the
  # complete copy in place with one rename, so a stopped run never leaves a copy half unpacked. A copy without npm (left by an
  # older version of this script) is moved aside and fetched again.
  whole() { [ -x "$dir/bin/node" ] && [ -f "$dir/lib/node_modules/npm/package.json" ]; }
  if ! whole; then
    mkdir -p "$cache"
    find "$cache" -maxdepth 1 -name '.node-*' -mmin +120 -exec rm -rf {} + 2>/dev/null || true
    tmp="$(mktemp -d "$cache/.node-XXXXXX")"
    trap 'rm -rf "$tmp"' EXIT
    file="$tmp/node.tar.xz"
    curl -fsSL -o "$file" "https://nodejs.org/dist/v$NODE_VERSION/node-v$NODE_VERSION-$arch.tar.xz"
    echo "$sum  $file" | sha256sum -c --quiet
    tar -xJf "$file" -C "$tmp"
    whole || mv -T "$dir" "$tmp/broken" 2>/dev/null || true
    # Another run may have put its whole copy in place meanwhile; then this one is not needed.
    mv -T "$tmp/node-v$NODE_VERSION-$arch" "$dir" 2>/dev/null || whole
    rm -rf "$tmp"
    trap - EXIT
  fi
  PATH="$dir/bin:$PATH"
  export PATH
fi

for f in $sources; do cp "$here/$f" "$work/"; done
cd "$work"
npm ci --no-audit --no-fund
npx esbuild app.jsx --bundle --outfile=bundle.js --jsx=automatic --define:process.env.NODE_ENV='"production"' --log-level=warning
node run.mjs
cp "$root"/shots/review-403/mantine-*.png "$here/pictures/"
# The POSIX checksum (`cksum`) of each source the pictures were made from, last, once every picture is in place.
(cd "$here" && cksum $sources) > "$here/pictures/made-from.txt"
