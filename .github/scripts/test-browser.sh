#!/bin/sh
# Fetch the test browser of the self-test on a GitHub runner and name it for the steps that follow (issue #2050). The self-test never
# drives a person's own Google Chrome, and the one of the runner looks like that. This is the version the checks are made with.
#   sh .github/scripts/test-browser.sh <folder>
set -eu
version=130.0.6723.31
sum=15fcf5d0b2f1ea85a6e1575dd0e48d5bc39421b01bbf3fa167dbd71e679a439f
mkdir -p "$1"
folder=$(cd "$1" && pwd)
curl -sSf --retry 5 --proto '=https' -o "$folder/browser.zip" \
  "https://storage.googleapis.com/chrome-for-testing-public/$version/linux64/chrome-linux64.zip"
echo "$sum  $folder/browser.zip" | sha256sum -c -
unzip -q "$folder/browser.zip" -d "$folder"
{
  echo "HEADLA_CHROMIUM=$folder/chrome-linux64/chrome"
  # The kernel of the runner blocks the sandbox of the browser; the job is on a machine of its own.
  echo "HEADLA_CHROMIUM_ARGS=--no-sandbox"
} >> "$GITHUB_ENV"
