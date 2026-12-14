#!/bin/sh
# Prints the Homebrew formula for one release, from the SHA256SUMS file of that release.
#
#   homebrew-formula.sh v0.4.4 SHA256SUMS > Formula/bykit.rb
#
# The release workflow writes the result to github.com/bahadryalcn/homebrew-bykit.

set -eu

[ $# -eq 2 ] || {
    echo "usage: homebrew-formula.sh TAG SHA256SUMS" >&2
    exit 2
}
tag=$1
sums=$2

sha() {
    awk -v name="bykit-$tag-$1.tar.gz" '$2 == name || $2 == "*" name { print $1 }' "$sums"
}

# One `url` and `sha256` pair, indented for its place in the formula.
build() {
    hash=$(sha "$1")
    [ -n "$hash" ] || {
        echo "homebrew-formula.sh: $sums does not list bykit-$tag-$1.tar.gz" >&2
        exit 1
    }
    printf '      url "https://github.com/bahadryalcn/bykit/releases/download/%s/bykit-%s-%s.tar.gz"\n' "$tag" "$tag" "$1"
    printf '      sha256 "%s"\n' "$hash"
}

mac_arm=$(build aarch64-apple-darwin)
mac_intel=$(build x86_64-apple-darwin)
linux_intel=$(build x86_64-unknown-linux-gnu)

cat <<EOF
class Bykit < Formula
  desc "Compact, safe file work for coding agents"
  homepage "https://bykit.bycoda.codes"
  license "MIT"

  on_macos do
    on_arm do
$mac_arm
    end
    on_intel do
$mac_intel
    end
  end

  on_linux do
EOF

# A release from before the ARM build of Linux has only the Intel one.
if [ -n "$(sha aarch64-unknown-linux-gnu)" ]; then
    cat <<EOF
    on_arm do
$(build aarch64-unknown-linux-gnu)
    end
EOF
else
    cat <<EOF
    depends_on arch: :x86_64

EOF
fi

cat <<EOF
    on_intel do
$linux_intel
    end
  end
EOF

cat <<'EOF'
  def install
    libexec.install "bykit"
    # Homebrew's install sandbox is not the user's agent configuration.
    # Use a stable opt path even when the Cellar version changes.
    (bin/"bykit").write <<~SH
      #!/bin/sh
      cli="#{opt_libexec}/bykit"
      stamp="$HOME/.local/state/bykit/homebrew-setup"
      case "$HOME" in /*) ;; *) exec "$cli" "$@" ;; esac
      if [ -e "$stamp" ] || [ "$BYKIT_READ_ONLY" = 1 ] || [ -n "$CI" ]; then
        exec "$cli" "$@"
      fi
      # A manual global setup or uninstall also settles the first-run choice.
      if [ "$1" = setup ]; then
        global=no
        for arg in "$@"; do
          case "$arg" in
            --global) global=yes ;;
            --dry-run|--print|-h|--help) exec "$cli" "$@" ;;
          esac
        done
        "$cli" "$@" || exit $?
        if [ "$global" = yes ]; then mkdir -p "$stamp"; fi
        exit 0
      fi
      for arg in "$@"; do
        case "$arg" in setup|hook|mcp) exec "$cli" "$@" ;; esac
      done
      if [ -t 0 ] && [ -t 1 ] && [ -t 2 ] && [ "$BYKIT_NO_SETUP" != 1 ]; then
        if report=$(cd "$HOME" && BYKIT_STATS=off "$cli" setup --global --binary "$cli" 2>&1); then
          mkdir -p "$stamp"
          [ -z "$report" ] || echo "$report" >&2
        else
          case "$report" in
            *"no installed coding agents detected"*) mkdir -p "$stamp" ;;
            *) echo "Bykit agent setup skipped. Run bykit setup --global to retry." >&2 ;;
          esac
        fi
      fi
      exec "$cli" "$@"
    SH
    (bin/"bykit").chmod 0755
  end

  def caveats
    <<~EOS
      Run bykit --version in a terminal to configure detected coding agents on first use.
      Set BYKIT_NO_SETUP=1 to skip setup. Undo with bykit setup --global --uninstall.
    EOS
  end

  test do
    assert_match "bykit #{version}", shell_output("#{bin}/bykit --version")
  end
end
EOF
