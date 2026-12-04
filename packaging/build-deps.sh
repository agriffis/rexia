#!/bin/sh
# Prepare a Debian or Ubuntu host (run as root) to build rexia's Linux packages:
# system libraries, Rust, Zig 0.17, nfpm, linuxdeploy and appimagetool.
# Packages built on the oldest supported glibc run on every newer distribution,
# so release builds use Ubuntu 22.04.
set -eu

ZIG_VERSION=0.17.0
NFPM_VERSION=2.49.0
LINUXDEPLOY_VERSION=1-alpha-20251107-1
APPIMAGETOOL_VERSION=1.9.1

arch=$(uname -m)
case "$arch" in
  x86_64)
    zig_sha256=1cbe9df9f27e6b78d14ccbca43b6703a404ef79ef1c463de901d7f088d4e2026
    nfpm_arch=x86_64
    nfpm_sha256=2afaa5ffb5e3493402e31e7c67a5a1fb42133e3f66fc315ca0051934125561c7
    linuxdeploy_sha256=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
    appimagetool_sha256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    ;;
  aarch64)
    zig_sha256=9e8d11661d4ae3bd57702a3832781e23ad151dde5798e16a5ccd503f65234ff8
    nfpm_arch=arm64
    nfpm_sha256=d4eee71839e92c68cbd3b101640bad32d2856fc551acae0635be9118e48c9d9c
    linuxdeploy_sha256=620095110d693282b8ebeb244a95b5e911cf8f65f76c88b4b47d16ae6346fcff
    appimagetool_sha256=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    ;;
  *)
    echo "Unsupported architecture: $arch" >&2
    exit 1
    ;;
esac

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends \
  build-essential \
  ca-certificates \
  curl \
  desktop-file-utils \
  file \
  git \
  libegl-dev \
  libfontconfig-dev \
  libfreetype-dev \
  libvulkan-dev \
  libwayland-dev \
  libxcb1-dev \
  libxkbcommon-dev \
  libxkbcommon-x11-dev \
  pkg-config \
  xz-utils \
  zstd

download() {
  url=$1
  sha256=$2
  output=$3
  curl --fail --silent --show-error --location --retry 3 --output "$output" "$url"
  echo "$sha256  $output" | sha256sum --check --strict -
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

download "https://ziglang.org/download/$ZIG_VERSION/zig-$arch-linux-$ZIG_VERSION.tar.xz" \
  "$zig_sha256" "$work/zig.tar.xz"
rm -rf /opt/zig
mkdir -p /opt/zig
tar -xJf "$work/zig.tar.xz" -C /opt/zig --strip-components=1
ln -sf /opt/zig/zig /usr/local/bin/zig

download "https://github.com/goreleaser/nfpm/releases/download/v$NFPM_VERSION/nfpm_${NFPM_VERSION}_Linux_$nfpm_arch.tar.gz" \
  "$nfpm_sha256" "$work/nfpm.tar.gz"
tar -xzf "$work/nfpm.tar.gz" -C /usr/local/bin nfpm

download "https://github.com/linuxdeploy/linuxdeploy/releases/download/$LINUXDEPLOY_VERSION/linuxdeploy-$arch.AppImage" \
  "$linuxdeploy_sha256" /usr/local/bin/linuxdeploy
download "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_VERSION/appimagetool-$arch.AppImage" \
  "$appimagetool_sha256" /usr/local/bin/appimagetool
chmod +x /usr/local/bin/linuxdeploy /usr/local/bin/appimagetool

if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 --fail --silent --show-error https://sh.rustup.rs |
    sh -s -- -y --profile minimal --default-toolchain stable
fi
