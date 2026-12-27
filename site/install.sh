#!/bin/sh
# Installs bykit from its GitHub release on macOS and Linux.
#
#   curl -fsSL https://bykit.bycoda.codes/install.sh | sh
#
# BYKIT_VERSION      optional release version (defaults to the latest release)
# BYKIT_INSTALL_DIR  where to put the binary (default: the folder of the bykit already on PATH,
#                    otherwise ~/.local/bin)
# BYKIT_NO_SETUP     set to 1 to skip automatic global agent setup (`bykit setup --global`)
# BYKIT_AUTO_UPDATE  1 turns the daily update check on, 0 leaves it off; without it a terminal is
#                    asked once
#
# The archive is checked against the SHA256SUMS file of the same release before anything is
# installed. No shell profile or PATH is changed.

set -eu

REPO="bahadryalcn/bykit"

fail() {
    echo "bykit install: $*" >&2
    exit 1
}

need() {
    command -v "$1" >/dev/null 2>&1 || fail "$1 is needed and was not found"
}

target() {
    os=$(uname -s)
    arch=$(uname -m)
    case "$os" in
        Darwin)
            case "$arch" in
                arm64 | aarch64) echo "aarch64-apple-darwin" ;;
                x86_64) echo "x86_64-apple-darwin" ;;
                *) fail "no macOS build for $arch" ;;
            esac
            ;;
        Linux)
            if ldd --version 2>&1 | grep -qi musl; then
                fail "the Linux build needs glibc and this system uses musl; use: cargo install --git https://github.com/$REPO --locked"
            fi
            # The builds are linked against glibc 2.28.
            libc=$(getconf GNU_LIBC_VERSION 2>/dev/null | cut -d ' ' -f 2)
            case "$libc" in
                2.[0-9] | 2.1[0-9] | 2.2[0-7])
                    fail "the Linux build needs glibc 2.28 or newer and this system has $libc; use: cargo install --git https://github.com/$REPO --locked"
                    ;;
            esac
            case "$arch" in
                x86_64 | amd64) echo "x86_64-unknown-linux-gnu" ;;
                aarch64 | arm64) echo "aarch64-unknown-linux-gnu" ;;
                *) fail "no Linux build for $arch; use: cargo install --git https://github.com/$REPO --locked" ;;
            esac
            ;;
        *) fail "no build for $os; on Windows use install.ps1" ;;
    esac
}

latest_tag() {
    # The address the latest release redirects to ends in its tag. This needs no API token and
    # has no rate limit.
    url=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest") ||
        fail "could not reach github.com"
    tag=${url##*/}
    case "$tag" in
        v[0-9]*) echo "$tag" ;;
        *) fail "could not read the latest version from $url" ;;
    esac
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | cut -d ' ' -f 1
    else
        fail "sha256sum or shasum is needed to check the download"
    fi
}

install_dir() {
    if [ -n "${BYKIT_INSTALL_DIR:-}" ]; then
        echo "$BYKIT_INSTALL_DIR"
        return
    fi
    # Replace the non-Bycoda bykit already on PATH so there are never two user copies.
    bycoda_bin="$HOME/.bycoda-host/bin"
    current=$(command -v bykit 2>/dev/null || true)
    if [ -n "$current" ] && [ "$(dirname "$current")" != "$bycoda_bin" ] && [ -f "$current" ] && [ ! -L "$current" ] && [ -w "$(dirname "$current")" ]; then
        dirname "$current"
        return
    fi
    echo "$HOME/.local/bin"
}

auto_update() {
    answer=${BYKIT_AUTO_UPDATE:-}
    # The script itself may be on stdin, so the question goes to the terminal.
    if [ -z "$answer" ] && [ "$asked" -eq 0 ] && [ -z "${CI:-}" ] && [ -t 1 ] && (: </dev/tty) 2>/dev/null; then
        printf 'Check for a new bykit once a day and install it? This contacts github.com. [y/N] '
        read -r answer </dev/tty || answer=
    fi
    case "$answer" in
        1 | y | Y | yes | YES | Yes)
            "$dir/bykit" update --auto on || echo "Automatic updates stay off. Turn them on with: bykit update --auto on"
            ;;
        *) [ "$asked" -eq 1 ] || echo "Update later with: bykit update" ;;
    esac
}

main() {
    need curl
    need tar
    need uname

    target=$(target)
    if [ -n "${BYKIT_VERSION:-}" ]; then
        tag="v${BYKIT_VERSION#v}"
    else
        tag=$(latest_tag)
    fi
    archive="bykit-$tag-$target.tar.gz"
    base="https://github.com/$REPO/releases/download/$tag"

    work=$(mktemp -d "${TMPDIR:-/tmp}/bykit-install.XXXXXX")
    trap 'rm -rf "$work"' EXIT
    trap 'exit 130' INT TERM HUP

    echo "Downloading bykit $tag for $target"
    curl -fsSL -o "$work/$archive" "$base/$archive" || fail "could not download $base/$archive"
    curl -fsSL -o "$work/SHA256SUMS" "$base/SHA256SUMS" || fail "could not download $base/SHA256SUMS"

    wanted=$(awk -v name="$archive" '$2 == name || $2 == "*" name { print $1 }' "$work/SHA256SUMS")
    [ -n "$wanted" ] || fail "SHA256SUMS of $tag does not list $archive"
    got=$(sha256_of "$work/$archive")
    [ "$wanted" = "$got" ] || fail "checksum of $archive is $got, the release says $wanted; nothing was installed"

    tar -xzf "$work/$archive" -C "$work" bykit || fail "could not unpack $archive"

    dir=$(install_dir)
    mkdir -p "$dir" || fail "could not create $dir"
    # A copy that knows `update` was installed after the question about automatic updates.
    asked=0
    if "$dir/bykit" update --help >/dev/null 2>&1; then asked=1; fi
    # Written beside the old binary and renamed over it, so a running bykit is never half
    # replaced.
    cp "$work/bykit" "$dir/.bykit.new.$$" || fail "could not write to $dir (set BYKIT_INSTALL_DIR)"
    chmod 755 "$dir/.bykit.new.$$"
    # A download through curl carries no quarantine mark; this covers a copy that got one.
    if [ "$(uname -s)" = Darwin ]; then
        xattr -d com.apple.quarantine "$dir/.bykit.new.$$" 2>/dev/null || true
    fi
    mv -f "$dir/.bykit.new.$$" "$dir/bykit" || {
        rm -f "$dir/.bykit.new.$$"
        fail "could not replace $dir/bykit"
    }

    installed=$("$dir/bykit" --version) || fail "$dir/bykit does not run"
    echo "Installed $installed in $dir"

    case ":$PATH:" in
        *":$dir:"*) ;;
        *) echo "$dir is not on your PATH. Add it, for example: export PATH=\"$dir:\$PATH\"" ;;
    esac
    found=$(command -v bykit 2>/dev/null || true)
    if [ -n "$found" ] && [ "$found" != "$dir/bykit" ]; then
        echo "Note: another bykit comes first on PATH: $found"
    fi

    if [ "${BYKIT_NO_SETUP:-}" != "1" ]; then
        setup_ok=0
        # Desktop agents may not inherit the terminal's PATH.
        bin_dir=$(CDPATH='' cd "$dir" && pwd)
        if setup_out=$("$dir/bykit" setup --global --binary "$bin_dir/bykit" 2>&1); then setup_ok=1; fi
        if [ "$setup_ok" -eq 1 ]; then
            if [ -n "$setup_out" ]; then
                printf 'Configured detected coding agents globally (MCP, hooks, and marked bykit instruction block):\n%s\n' "$setup_out"
            else
                echo "Configured detected coding agents globally (MCP, hooks, and marked bykit instruction block)."
            fi
            echo "Tip: run 'bykit setup --global --uninstall' to undo, or 'bykit setup' inside a repo for project-only setup."
        else
            case "$setup_out" in
                *"no installed coding agents detected"*)
                    echo "Skipped global agent setup (no supported agents detected). Run 'bykit setup --global --all' to configure all agents."
                    ;;
                *)
                    printf 'Skipped global agent setup: %s\n' "$setup_out"
                    ;;
            esac
        fi
        auto_update
    fi
}

# Everything runs from main, so a download that stops halfway runs nothing.
main "$@"
