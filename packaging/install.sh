#!/bin/sh
# Installs (or updates) TermAI on Linux from the newest GitHub release:
#
#   curl -fsSL https://raw.githubusercontent.com/stocky789/termai/main/packaging/install.sh | sh
#
# It picks the package for this system: .deb (apt), .rpm (dnf, zypper or rpm) or the Arch
# package (pacman), and otherwise the tarball into ~/.local. Choose yourself with
#
#   ... | sh -s -- --deb | --rpm | --arch | --appimage | --user
#
# --user installs into ~/.local without root; --appimage puts the AppImage in ~/.local/bin.
# TermAI keeps itself up to date afterwards, whichever you chose.
set -eu

REPO="stocky789/termai"
BASE="https://github.com/$REPO/releases"

say() { printf '%s\n' "$*"; }
die() {
    printf 'install.sh: %s\n' "$*" >&2
    exit 1
}
has() { command -v "$1" >/dev/null 2>&1; }

METHOD=auto
for a in "$@"; do
    case "$a" in
        --deb) METHOD=deb ;;
        --rpm) METHOD=rpm ;;
        --arch) METHOD=arch ;;
        --appimage) METHOD=appimage ;;
        --user | --tar) METHOD=tar ;;
        -h | --help)
            sed -n '2,13p' "$0" 2>/dev/null | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *) die "unknown option: $a" ;;
    esac
done

[ "$(uname -s)" = Linux ] || die "this script is for Linux. On Windows run: irm https://raw.githubusercontent.com/$REPO/main/packaging/install.ps1 | iex"
[ "$(uname -m)" = x86_64 ] || die "TermAI is only built for x86_64; this is $(uname -m). Build it from source: https://github.com/$REPO"

if has curl; then
    fetch() { curl -fsSL --proto '=https' --tlsv1.2 "$1" -o "$2"; }
elif has wget; then
    fetch() { wget -q --https-only "$1" -O "$2"; }
else
    die "curl or wget is needed"
fi

if has sha256sum; then
    sha() { sha256sum "$1" | cut -d' ' -f1; }
elif has shasum; then
    sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
    die "sha256sum is needed"
fi

root() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
    elif has sudo; then
        sudo "$@"
    elif has doas; then
        doas "$@"
    else
        die "this needs root, and neither sudo nor doas is installed. Try --user instead."
    fi
}

if [ "$METHOD" = auto ]; then
    if has apt-get && has dpkg; then
        METHOD=deb
    elif has dnf || has zypper || has yum; then
        METHOD=rpm
    elif has pacman; then
        METHOD=arch
    elif has rpm; then
        METHOD=rpm
    else
        METHOD=tar
    fi
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT INT TERM
# Package managers may read the file as another user (apt's _apt).
chmod 755 "$TMP"

fetch "$BASE/latest/download/latest.json" "$TMP/latest.json" || die "couldn't reach GitHub"
VERSION="$(sed -n 's/^ *"version": *"\([0-9][0-9.]*\)".*/\1/p' "$TMP/latest.json" | head -n 1)"
[ -n "$VERSION" ] || die "couldn't read the newest version"

case "$METHOD" in
    deb) FILE="termai_${VERSION}-1_amd64.deb" ;;
    rpm) FILE="termai-${VERSION}-1.x86_64.rpm" ;;
    arch) FILE="termai-${VERSION}-1-x86_64.pkg.tar.zst" ;;
    appimage) FILE="TermAI-${VERSION}-x86_64.AppImage" ;;
    tar) FILE="termai-${VERSION}-linux-x86_64.tar.gz" ;;
esac

say "Downloading TermAI $VERSION ($FILE)…"
fetch "$BASE/download/v$VERSION/$FILE" "$TMP/$FILE" || die "the download failed"
fetch "$BASE/download/v$VERSION/$FILE.sha256" "$TMP/$FILE.sha256" || die "the checksum download failed"
WANT="$(cut -d' ' -f1 "$TMP/$FILE.sha256")"
[ "$(sha "$TMP/$FILE")" = "$WANT" ] || die "the download is damaged (SHA-256 mismatch)"
chmod 644 "$TMP/$FILE"

case "$METHOD" in
    deb)
        root apt-get install -y --reinstall --allow-downgrades "$TMP/$FILE"
        ;;
    rpm)
        if has dnf; then
            root dnf install -y "$TMP/$FILE" || root dnf reinstall -y "$TMP/$FILE"
        elif has zypper; then
            root zypper --non-interactive install --allow-unsigned-rpm --force "$TMP/$FILE"
        elif has yum; then
            root yum install -y "$TMP/$FILE"
        else
            root rpm -U --replacepkgs "$TMP/$FILE"
        fi
        ;;
    arch)
        root pacman -U --noconfirm "$TMP/$FILE"
        ;;
    appimage)
        mkdir -p "$HOME/.local/bin"
        install -m 755 "$TMP/$FILE" "$HOME/.local/bin/TermAI.AppImage"
        ln -sf "$HOME/.local/bin/TermAI.AppImage" "$HOME/.local/bin/termai"
        ;;
    tar)
        tar -xzf "$TMP/$FILE" -C "$TMP"
        "$TMP/termai-$VERSION/install.sh"
        ;;
esac

say ""
say "TermAI $VERSION is installed. Start it from your applications menu or run: termai"
case "$METHOD" in
    appimage | tar)
        case ":${PATH:-}:" in
            *":$HOME/.local/bin:"*) ;;
            *) say "(~/.local/bin isn't on your PATH yet; add it to run 'termai' from a shell.)" ;;
        esac
        ;;
esac
