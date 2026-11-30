#!/usr/bin/env bash
# Runs inside the image of bench/Dockerfile.linux (steps in bench/README.md). Writes to $BENCH_OUT.
#   linux.sh all [OLD.tar]          compare, then rivals, then ab when a source archive is given
#   linux.sh compare|rivals [OPTIONS]
#   linux.sh ab OLD.tar [OPTIONS]   OLD.tar: `git archive` of the old version; it is built here with
#                                   the same toolchain, then compared with the image's bykit
#   linux.sh test                   bykit's own tests, with the browser tests required
set -euo pipefail
cd /work
out=${BENCH_OUT:-$HOME/out}
mkdir -p "$out"

label() {
    if [ -n "${BENCH_LABEL:-}" ]; then
        echo "$BENCH_LABEL"
    elif grep -q 'microsoft.*WSL2' /proc/version; then
        echo "Linux $(uname -m) in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows."
    else
        echo "this kernel is not WSL2 ($(uname -r)), so the standard label would be wrong: set BENCH_LABEL" >&2
        exit 1
    fi
}

compare() {
    python bench/compare.py --label "$text" --browser "$BYKIT_BROWSER" \
        --out "$out/compare-linux-docker.md" --json "$out/compare-linux-docker.json" "$@"
}

rivals() {
    python bench/compare_rivals.py --label "$text" --browser "$BYKIT_BROWSER" \
        --rtk "$(command -v rtk || true)" --agent-browser "$(command -v agent-browser || true)" \
        --out "$out/compare-rivals-linux-docker.md" --json "$out/compare-rivals-linux-docker.json" "$@"
}

ab() {
    local src=$HOME/old archive=$1
    shift
    if [ ! -x "$src/target/release/bykit" ]; then
        mkdir -p "$src"
        tar -xf "$archive" -C "$src"
        (cd "$src" && cargo build --release --locked)
    fi
    python bench/ab.py "$src/target/release/bykit" "$BYKIT" --label "$text" --browser "$BYKIT_BROWSER" \
        --out "$out/ab-linux-docker.md" --json "$out/ab-linux-docker.json" "$@"
}

task=${1:?usage: linux.sh all|compare|rivals|ab|test}
shift
case $task in
    test)
        export BYKIT_REQUIRE_BROWSER=1
        exec cargo test --locked --no-fail-fast "$@"
        ;;
    all|compare|rivals|ab) text=$(label) ;;
    *) echo "unknown task: $task" >&2; exit 2 ;;
esac
case $task in
    all)
        compare
        rivals
        if [ $# -gt 0 ]; then ab "$1"; else echo "ab.py: skipped, no source archive of the old version was given"; fi
        ;;
    *) "$task" "$@" ;;
esac
