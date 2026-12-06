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

  def install
    bin.install "bykit"
  end

  test do
    assert_match "bykit #{version}", shell_output("#{bin}/bykit --version")
  end
end
EOF
