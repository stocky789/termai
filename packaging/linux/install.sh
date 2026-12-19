#!/usr/bin/env bash
# Installs TermAI from an unpacked release tarball (or removes it again).
#
#   ./install.sh                 install into ~/.local
#   PREFIX=/usr/local ./install.sh
#   ./install.sh --uninstall     remove exactly the files the install put there
set -euo pipefail

PREFIX="${PREFIX:-$HOME/.local}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Sizes package.sh renders; used by --uninstall when the icons folder isn't next to this script.
ICON_SIZES="16 24 32 48 64 128 256 512"

die() {
    echo "install.sh: $*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
Usage: install.sh [--uninstall]

Installs TermAI into $PREFIX (default: ~/.local):
  $PREFIX/bin/termai
  $PREFIX/share/applications/termai.desktop
  $PREFIX/share/icons/hicolor/<size>/apps/termai.{png,svg}

  --uninstall   remove those files
EOF
}

ACTION=install
case "${1:-}" in
    "") ;;
    --uninstall) ACTION=uninstall ;;
    -h | --help)
        usage
        exit 0
        ;;
    *)
        usage >&2
        exit 2
        ;;
esac
[ "$#" -le 1 ] || {
    usage >&2
    exit 2
}

# The desktop file needs an absolute path to the program.
case "$PREFIX" in
    /*) ;;
    *) PREFIX="$PWD/$PREFIX" ;;
esac
PREFIX="${PREFIX%/}"
[ -n "$PREFIX" ] || die "PREFIX can't be the root folder"
# These characters would need escaping in the desktop file's Exec line.
case "$PREFIX" in
    *[\"\`\$\\]* | *$'\n'*) die "PREFIX contains a character that can't be used here: $PREFIX" ;;
esac

BIN="$PREFIX/bin/termai"
DESKTOP="$PREFIX/share/applications/termai.desktop"
ICONS="$PREFIX/share/icons/hicolor"

# Icon files, as paths below hicolor/ (e.g. 48x48/apps/termai.png), one per line.
icon_files() {
    if [ -d "$HERE/icons/hicolor" ]; then
        (cd "$HERE/icons/hicolor" && find . -type f | sed 's|^\./||' | sort)
    else
        local s
        for s in $ICON_SIZES; do
            echo "${s}x${s}/apps/termai.png"
        done
        echo "scalable/apps/termai.svg"
    fi
}

refresh_caches() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$PREFIX/share/applications" || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "$ICONS" || true
    fi
}

do_install() {
    [ -f "$HERE/termai" ] || die "termai isn't next to this script; run it from the unpacked tarball"
    [ -f "$HERE/termai.desktop" ] || die "termai.desktop isn't next to this script"
    [ -d "$HERE/icons/hicolor" ] || die "icons/hicolor isn't next to this script"

    install -D -m 755 "$HERE/termai" "$BIN"

    # Exec= gets the absolute path, so the launcher works when $PREFIX/bin isn't on PATH.
    # A path with spaces is quoted, as the Desktop Entry spec asks; % is doubled.
    local exec_value sed_value
    exec_value="${BIN//%/%%}"
    case "$exec_value" in
        *[!A-Za-z0-9_./%+@:,=-]*) exec_value="\"$exec_value\"" ;;
    esac
    sed_value="$(printf '%s' "$exec_value" | sed 's/[&|]/\\&/g')"
    mkdir -p "$(dirname "$DESKTOP")"
    sed "s|^Exec=.*|Exec=$sed_value|" "$HERE/termai.desktop" >"$DESKTOP"
    chmod 644 "$DESKTOP"

    local f
    while IFS= read -r f; do
        [ -n "$f" ] || continue
        install -D -m 644 "$HERE/icons/hicolor/$f" "$ICONS/$f"
    done < <(icon_files)

    refresh_caches
    echo "TermAI is installed in $PREFIX."
    case ":${PATH:-}:" in
        *":$PREFIX/bin:"*) ;;
        *) echo "$PREFIX/bin isn't on your PATH; start TermAI from the applications menu or run $BIN" ;;
    esac
}

do_uninstall() {
    rm -f "$BIN" "$DESKTOP"
    local f
    while IFS= read -r f; do
        [ -n "$f" ] || continue
        rm -f "$ICONS/$f"
    done < <(icon_files)

    refresh_caches
    echo "TermAI is removed from $PREFIX."
}

if [ "$ACTION" = uninstall ]; then
    do_uninstall
else
    do_install
fi
