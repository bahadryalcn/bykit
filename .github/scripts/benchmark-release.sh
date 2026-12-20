#!/usr/bin/env bash
# Invoked in the publish job, after packaging and before any public upload.
set -euo pipefail
stable=$(gh api "repos/$GH_REPO/releases/latest" --jq .tag_name)
[[ "$stable" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
echo "BENCH_STABLE=$stable" >> "$GITHUB_ENV"
previous=$stable
out="release-assets/bykit-$TAG-benchmarks.json"
work=$(mktemp -d)
args=()

download() {
  local name=$1
  gh release download "$previous" --pattern "$name" --dir "$work"
  if [[ ! -f "$work/SHA256SUMS" ]]; then
    gh release download "$previous" --pattern SHA256SUMS --dir "$work"
  fi
  (cd "$work" && awk -v file="$name" '$2 == file || $2 == "*" file { print }' SHA256SUMS | sha256sum --check)
}

if [[ "$GITHUB_REF" == refs/heads/preview ]]; then
  # Start each series from stable. Only previously measured previews can carry debt.
  series=${TAG%-preview.*}-preview.
  last=$(gh api --paginate "repos/$GH_REPO/releases?per_page=100" \
    --jq '.[] | select(.prerelease and (.draft | not)) |
      .tag_name as $t | select(any(.assets[]; .name == ("bykit-" + $t + "-benchmarks.json"))) | $t' |
    awk -v prefix="$series" 'index($0, prefix)==1 && substr($0, length(prefix)+1) ~ /^[0-9]+$/' |
    sort -V | tail -1)
  if [[ -n "$last" ]]; then previous=$last; fi
  suffix=x86_64-unknown-linux-gnu.tar.gz
  download "bykit-$previous-$suffix"
  mkdir "$work/old" "$work/new"
  tar -xzf "$work/bykit-$previous-$suffix" -C "$work/old" bykit
  tar -xzf "release-assets/bykit-$TAG-$suffix" -C "$work/new" bykit
  args+=(--preview-binaries "$work/old/bykit" "$work/new/bykit")
fi
if [[ "$previous" != v0.4.32 ]]; then
  name="bykit-$previous-benchmarks.json"
  download "$name"
  args+=(--previous "$work/$name")
fi

unset GH_TOKEN
python3 bench/release_guard.py --tag "$TAG" --previous-tag "$previous" "${args[@]}" --output "$out"
