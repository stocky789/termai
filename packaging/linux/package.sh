#!/usr/bin/env bash
# Builds the Linux release packages into target/dist/.
#
#   packaging/linux/package.sh [tar|deb|rpm|arch|appimage|all]   (default: all)
#
#   tar       termai-<version>-linux-x86_64.tar.gz   (unpack, then ./install.sh)
#   deb       termai_<version>-1_amd64.deb           (needs cargo-deb)
#   rpm       termai-<version>-1.x86_64.rpm          (uses $NFPM, nfpm on PATH, or downloads nfpm)
#   arch      termai-<version>-1-x86_64.pkg.tar.zst  (uses $NFPM, nfpm on PATH, or downloads nfpm)
#   appimage  TermAI-<version>-x86_64.AppImage       (uses $APPIMAGETOOL, or downloads appimagetool)
#
# Needs: cargo, rsvg-convert (librsvg2-bin). Each target can be run on its own.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

ICON_SIZES="16 24 32 48 64 128 256 512"
# At or below this size the bolder small artwork is used, as in build.rs (SMALL_MAX).
SMALL_MAX=32
ICONS="target/linux-icons/hicolor"
DIST="target/dist"
APPIMAGETOOL_VERSION="1.9.1"
APPIMAGETOOL_URL="https://github.com/AppImage/appimagetool/releases/download/${APPIMAGETOOL_VERSION}/appimagetool-x86_64.AppImage"
APPIMAGETOOL_SHA256="ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0"
NFPM_VERSION="2.49.2"
NFPM_URL="https://github.com/goreleaser/nfpm/releases/download/v${NFPM_VERSION}/nfpm_${NFPM_VERSION}_Linux_x86_64.tar.gz"
NFPM_SHA256="494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15"

die() {
    echo "package.sh: $*" >&2
    exit 1
}

usage() {
    echo "Usage: package.sh [tar|deb|rpm|arch|appimage|all]" >&2
    exit 2
}

# need <command> <how to get it>
need() {
    command -v "$1" >/dev/null 2>&1 || die "$1 is missing. $2"
}

[ "$#" -le 1 ] || usage
TARGET="${1:-all}"
case "$TARGET" in
    tar | deb | rpm | arch | appimage | all) ;;
    *) usage ;;
esac

[ "$(uname -s)" = "Linux" ] || die "this script builds the Linux packages and must run on Linux"
[ "$(uname -m)" = "x86_64" ] || die "only x86_64 is packaged; this machine is $(uname -m)"
[ -f Cargo.toml ] || die "Cargo.toml not found in $PWD"

VERSION="$(tr -d '\r' < Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)"
[ -n "$VERSION" ] || die "couldn't read the version from Cargo.toml"

BUILT=0
build() {
    [ "$BUILT" = 0 ] || return 0
    need cargo "Install Rust: https://rustup.rs"
    cargo build --release
    [ -f target/release/termai ] || die "target/release/termai wasn't built"
    BUILT=1
}

ICONS_DONE=0
icons() {
    [ "$ICONS_DONE" = 0 ] || return 0
    need rsvg-convert "Install it with: sudo apt install librsvg2-bin"
    [ -f assets/icon/termai.svg ] || die "assets/icon/termai.svg is missing"
    [ -f assets/icon/termai-small.svg ] || die "assets/icon/termai-small.svg is missing"

    rm -rf "$ICONS"
    local s src
    for s in $ICON_SIZES; do
        if [ "$s" -le "$SMALL_MAX" ]; then
            src="assets/icon/termai-small.svg"
        else
            src="assets/icon/termai.svg"
        fi
        mkdir -p "$ICONS/${s}x${s}/apps"
        rsvg-convert -w "$s" -h "$s" "$src" -o "$ICONS/${s}x${s}/apps/termai.png"
    done
    mkdir -p "$ICONS/scalable/apps"
    cp "assets/icon/termai.svg" "$ICONS/scalable/apps/termai.svg"
    ICONS_DONE=1
}

package_tar() {
    build
    icons
    need tar "Install it with: sudo apt install tar"
    [ -f LICENSE ] || die "LICENSE is missing"

    local name="termai-$VERSION"
    local stage="target/linux-stage"
    local out="$DIST/termai-$VERSION-linux-x86_64.tar.gz"
    rm -rf "$stage"
    mkdir -p "$stage/$name/icons" "$stage/$name/licenses" "$DIST"
    install -m 755 "target/release/termai" "$stage/$name/termai"
    install -m 644 "packaging/linux/termai.desktop" "$stage/$name/termai.desktop"
    install -m 755 "packaging/linux/install.sh" "$stage/$name/install.sh"
    install -m 644 "LICENSE" "$stage/$name/LICENSE"
    install -m 644 "assets/fonts/Inter-OFL.txt" "$stage/$name/licenses/Inter-OFL.txt"
    install -m 644 "assets/fonts/JetBrainsMono-OFL.txt" "$stage/$name/licenses/JetBrainsMono-OFL.txt"
    install -m 644 "assets/agent_icons/LICENSE.txt" "$stage/$name/licenses/agent-icons-LICENSE.txt"
    cp -R "$ICONS" "$stage/$name/icons/hicolor"
    # The sources may come from a Windows checkout: make the modes right whatever they were.
    find "$stage/$name/icons" -type d -exec chmod 755 {} +
    find "$stage/$name/icons" -type f -exec chmod 644 {} +

    tar -C "$stage" --owner=0 --group=0 -czf "$out" "$name"
    echo "Wrote $out"
}

package_deb() {
    build
    icons
    need cargo "Install Rust: https://rustup.rs"
    cargo deb --version >/dev/null 2>&1 || die "cargo-deb is missing. Install it with: cargo install cargo-deb --locked"
    need dpkg-shlibdeps "Install it with: sudo apt install dpkg-dev"
    [ -f LICENSE ] || die "LICENSE is missing"

    mkdir -p "$DIST"
    # The assets come from a Windows checkout too; cargo-deb sets their modes from Cargo.toml.
    cargo deb --no-build --output "$DIST/"
    echo "Wrote the .deb to $DIST/"
}

download_file() {
    local url="$1" dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fL --retry 3 -o "$dest" "$url" >&2 || die "couldn't download $url"
    elif command -v wget >/dev/null 2>&1; then
        wget -O "$dest" "$url" >&2 || die "couldn't download $url"
    else
        die "curl or wget is needed to download $url"
    fi
}

# Prints the path of nfpm, using $NFPM, nfpm on PATH, or downloading a pinned release.
nfpm_bin() {
    if [ -n "${NFPM:-}" ]; then
        [ -x "$NFPM" ] || die "NFPM=$NFPM isn't an executable file"
        echo "$NFPM"
        return 0
    fi
    if command -v nfpm >/dev/null 2>&1; then
        command -v nfpm
        return 0
    fi
    local tool="target/tools/nfpm-${NFPM_VERSION}"
    if [ ! -x "$tool" ]; then
        need tar "Install it with: sudo apt install tar"
        need sha256sum "Install coreutils"
        mkdir -p "target/tools"
        local archive="target/tools/nfpm-${NFPM_VERSION}.tar.gz.part"
        echo "Downloading nfpm v${NFPM_VERSION}..." >&2
        download_file "$NFPM_URL" "$archive"
        local actual
        actual="$(sha256sum "$archive" | awk '{print $1}')"
        if [ "$actual" != "$NFPM_SHA256" ]; then
            rm -f "$archive"
            die "nfpm checksum mismatch (got $actual, expected $NFPM_SHA256)"
        fi
        tar -xzf "$archive" -C "target/tools" nfpm
        rm -f "$archive"
        mv "target/tools/nfpm" "$tool"
        chmod +x "$tool"
    fi
    echo "$tool"
}

package_nfpm() {
    local format="$1"
    build
    icons
    [ -f LICENSE ] || die "LICENSE is missing"
    [ -f packaging/linux/nfpm.yaml ] || die "packaging/linux/nfpm.yaml is missing"

    mkdir -p "$DIST"
    local tool
    tool="$(nfpm_bin)"
    VERSION="$VERSION" "$tool" package --config packaging/linux/nfpm.yaml --packager "$format" --target "$DIST/"
    echo "Wrote the $format package to $DIST/"
}

package_rpm() {
    package_nfpm rpm
}

package_arch() {
    package_nfpm archlinux
}

# Prints the path of appimagetool, downloading a pinned release when $APPIMAGETOOL isn't set.
appimagetool() {
    if [ -n "${APPIMAGETOOL:-}" ]; then
        [ -x "$APPIMAGETOOL" ] || die "APPIMAGETOOL=$APPIMAGETOOL isn't an executable file"
        echo "$APPIMAGETOOL"
        return 0
    fi
    local tool="target/tools/appimagetool-${APPIMAGETOOL_VERSION}-x86_64.AppImage"
    if [ ! -x "$tool" ]; then
        need sha256sum "Install coreutils"
        mkdir -p "target/tools"
        echo "Downloading appimagetool v${APPIMAGETOOL_VERSION}..." >&2
        download_file "$APPIMAGETOOL_URL" "$tool.part"
        local actual
        actual="$(sha256sum "$tool.part" | awk '{print $1}')"
        if [ "$actual" != "$APPIMAGETOOL_SHA256" ]; then
            rm -f "$tool.part"
            die "appimagetool checksum mismatch (got $actual, expected $APPIMAGETOOL_SHA256)"
        fi
        mv "$tool.part" "$tool"
        chmod +x "$tool"
    fi
    echo "$tool"
}

package_appimage() {
    build
    icons

    local appdir="target/appimage/TermAI.AppDir"
    local out="$DIST/TermAI-$VERSION-x86_64.AppImage"
    rm -rf "$appdir"
    mkdir -p "$appdir/usr/bin" "$appdir/usr/share/icons" "$DIST"
    install -m 755 "target/release/termai" "$appdir/usr/bin/termai"
    cp -R "$ICONS" "$appdir/usr/share/icons/hicolor"
    find "$appdir/usr/share/icons" -type d -exec chmod 755 {} +
    find "$appdir/usr/share/icons" -type f -exec chmod 644 {} +
    install -m 644 "packaging/linux/termai.desktop" "$appdir/termai.desktop"
    install -m 644 "$ICONS/256x256/apps/termai.png" "$appdir/termai.png"
    ln -s "termai.png" "$appdir/.DirIcon"
    ln -s "usr/bin/termai" "$appdir/AppRun"

    local tool
    tool="$(appimagetool)"
    # --appimage-extract-and-run: the tool itself then doesn't need FUSE.
    ARCH=x86_64 "$tool" --appimage-extract-and-run "$appdir" "$out"
    echo "Wrote $out"
}

case "$TARGET" in
    tar) package_tar ;;
    deb) package_deb ;;
    rpm) package_rpm ;;
    arch) package_arch ;;
    appimage) package_appimage ;;
    all)
        package_tar
        package_deb
        package_rpm
        package_arch
        package_appimage
        ;;
esac
