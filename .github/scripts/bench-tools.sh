#!/usr/bin/env bash
# The comparison tools of the benchmark jobs, at fixed versions and digests.
# Expects PLATFORM (linux, macos or windows), RUNNER_TEMP, GITHUB_PATH and OUT from the job.
# Windows gets only what the Bykit rows of its paired runs need: no rival but bgrep and Playwright CLI.
set -euo pipefail
mkdir -p "$OUT" "$RUNNER_TEMP/tools"
cd "$RUNNER_TEMP/tools"
packages=(tiktoken==0.12.0 pytest==9.0.0 PyYAML==6.0.2 tomlkit==0.15.3 tomli-w==1.2.0)
modules=(tsrs@7.1.0 typescript@5.9.2 eslint@9.36.0 vitest@5.1.0 jest@30.5.2)
echo '{"name":"bench-tools","private":true}' > package.json
if [[ "$PLATFORM" == windows ]]; then
  # No venv: its python.exe is a launcher that starts a second process (benchenv.check_python).
  python -m pip install "${packages[@]}"
  # npm 10 of the runner stops at these modules: Cannot read properties of null (reading 'edgesOut').
  npx --yes npm@11.19.1 install --ignore-scripts --no-audit --no-fund --save-exact @playwright/cli@0.1.26 "${modules[@]}"
  get() {
    curl --retry 3 -fsSL "$1" -o pkg.zip
    echo "$2 *pkg.zip" | sha256sum -c -
  }
  get https://github.com/BurntSushi/ripgrep/releases/download/16.0.0/ripgrep-16.0.0-x86_64-pc-windows-msvc.zip f418ae83e63046a94a7b5f3a44bf3a169f66e689164856ecee02547131c73931
  # The Git Bash of the runner has no unzip.
  python -m zipfile -e pkg.zip rg
  cp rg/*/rg.exe .
  url=https://blood-lang.org/releases/bgrep/v0.1.7/bgrep-0.1.7-windows-x86_64.zip
  # The vendor removed 0.1.7. The archived copy holds the same bgrep.exe as the local runs.
  # Without it only the bgrep call of one part fails, not every Windows job.
  if curl -fsSL --retry 5 --retry-all-errors "https://web.archive.org/web/20261211122354id_/$url" -o pkg.zip &&
    echo "3b605dbf4b978b3103d4e05b08bbd99ee5a716c74cdace4392500c1c24a27502 *pkg.zip" | sha256sum -c -; then
    python -m zipfile -e pkg.zip bgrep
    cp bgrep/bgrep.exe .
  else
    echo "::warning::bgrep could not be fetched"
  fi
  cygpath -w "$PWD" >> "$GITHUB_PATH"
  cygpath -w "$PWD/node_modules/.bin" >> "$GITHUB_PATH"
  exit 0
fi
python3 -m venv venv
venv/bin/pip install "${packages[@]}" playwright==1.65.2
npm install --ignore-scripts --no-audit --no-fund --save-exact agent-browser@0.45.0 "${modules[@]}"
fetch() {
  curl --retry 3 -fsSL "$1" -o pkg.tgz
  echo "$2  pkg.tgz" | shasum -a 256 -c -
  tar -xzf pkg.tgz "${@:3}"
}
if [[ "$PLATFORM" == linux ]]; then
  sudo apt-get update -qq
  sudo apt-get install -y sqlite3 jq
  fetch https://github.com/BurntSushi/ripgrep/releases/download/16.0.0/ripgrep-16.0.0-x86_64-unknown-linux-musl.tar.gz 54268ab4643c00a290a29b0086066d64b3f56236dd805ec64629a86f9bd29fd0 --strip-components=1
  fetch https://github.com/rtk-ai/rtk/releases/download/v1.3.0/rtk-x86_64-unknown-linux-musl.tar.gz cdef84131115926a1a9c42aa4ec24cdadfac430d757f90424d3c07876aa83163 rtk
  fetch https://github.com/mpecan/tokf/releases/download/tokf-v0.2.54/tokf-v0.2.54-x86_64-unknown-linux-gnu.tar.gz 50484ad571ef4a7b36386469bb2d07b7f019db1cc22e3895cc9ae8410f8c01f4 tokf
else
  fetch https://github.com/BurntSushi/ripgrep/releases/download/16.0.0/ripgrep-16.0.0-aarch64-apple-darwin.tar.gz 5a145656d5067144001bfce6648767fd3254599aa736f1ffdb7fb907760b8ca1 --strip-components=1
  fetch https://github.com/rtk-ai/rtk/releases/download/v1.3.0/rtk-aarch64-apple-darwin.tar.gz f815ede4d19294150fb4d5cd6be337a2007ac621b8d3f669f5c9dce7996ef134 rtk
fi
echo "$PWD" >> "$GITHUB_PATH"
echo "$PWD/venv/bin" >> "$GITHUB_PATH"
echo "$PWD/node_modules/.bin" >> "$GITHUB_PATH"

# bgrep
if [[ "$PLATFORM" == linux ]]; then
  arch=linux-x86_64
  digest=586cddd2dbc54117ced66a79bc00991a5af8ebf37966ae2d01c52ecd222769fe
else
  arch=macos-arm64
  digest=703ec8375514d3df9766e55b6d1fb4808be2fe4a436f2adfa0be6fab77621880
fi
# The vendor removed 0.1.7 on or before 2026-12-24. The archived copy has the same digest.
url="https://blood-lang.org/releases/bgrep/v0.1.7/bgrep-0.1.7-$arch.tar.gz"
# Without it only the bgrep step fails, after what needs no bgrep was measured.
if { curl -fsSL --retry 3 "$url" -o pkg.tgz ||
    curl -fsSL --retry 5 --retry-all-errors "https://web.archive.org/web/20261211122354id_/$url" -o pkg.tgz; } &&
  echo "$digest  pkg.tgz" | shasum -a 256 -c -; then
  tar -xzf pkg.tgz bgrep
else
  echo "::warning::bgrep could not be fetched"
fi
