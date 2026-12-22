#!/usr/bin/env bash
# Prints the GitHub release notes: download buttons and a table of every file in the dist
# folder, then the version's changelog section. Only files that were built get a link.
#
#   ci/release-notes.sh <dist folder> <version> <owner/repo>   > notes.md
set -euo pipefail

dist=$1
version=$2
repo=$3
base="https://github.com/$repo/releases/download/v$version"

# The name of the one file in dist matching a pattern, or nothing.
find_file() {
  local f
  for f in "$dist"/$1; do
    if [ -f "$f" ]; then basename "$f"; return; fi
  done
  return 0
}

# A markdown link to a file, or nothing when it wasn't built.
link() {
  local f
  f=$(find_file "$1")
  [ -z "$f" ] || printf '[%s](%s/%s)' "$2" "$base" "$f"
}

# Shields.io escaping: "-" becomes "--", "_" becomes "__", a space becomes "_".
shield_text() {
  printf '%s' "$1" | sed -e 's/-/--/g' -e 's/_/__/g' -e 's/ /_/g'
}

# A coloured download button, or nothing when the file wasn't built.
button() {
  local f
  f=$(find_file "$1")
  [ -n "$f" ] || return 0
  printf '[![%s %s](https://img.shields.io/badge/%s-%s-%s?style=for-the-badge)](%s/%s) ' \
    "$2" "$3" "$(shield_text "$2")" "$(shield_text "$3")" "$4" "$base" "$f"
}

# Joins its non-empty arguments with " · ".
join() {
  local out="" a
  for a in "$@"; do
    [ -n "$a" ] || continue
    out="${out:+$out · }$a"
  done
  printf '%s' "$out"
}

button '*-windows-x86_64.msi' 'Windows x64' 'Download MSI' 0078d4
button '*-windows-aarch64.msi' 'Windows ARM64' 'Download MSI' 5c2d91
button '*.AppImage' 'Linux' 'AppImage' e95420
button '*.pkg.tar.zst' 'Arch' 'pkg.tar.zst' 1793d1
echo
echo
echo '<details><summary>All downloads (deb, rpm, zip, tar.gz…)</summary>'
echo
echo '| Platform | x86-64 | ARM64 |'
echo '|---|---|---|'
echo "| Windows | $(join "$(link '*-windows-x86_64.msi' MSI)" "$(link '*-windows-x86_64.exe' EXE)" "$(link '*-windows-x86_64.zip' ZIP)") | $(join "$(link '*-windows-aarch64.msi' MSI)" "$(link '*-windows-aarch64.exe' EXE)" "$(link '*-windows-aarch64.zip' ZIP)") |"
echo "| Ubuntu / Debian | $(link '*_amd64.deb' .deb) | |"
echo "| Fedora / openSUSE | $(link '*.x86_64.rpm' .rpm) | |"
echo "| Arch Linux | $(link '*.pkg.tar.zst' .pkg.tar.zst) | |"
echo "| Any Linux | $(join "$(link '*.AppImage' AppImage)" "$(link '*-linux-x86_64.tar.gz' tar.gz)") | |"
echo
echo 'Every file has a matching `.sha256` checksum under Assets.'
echo
echo '</details>'
echo
echo '## Changelog'
echo
bash "$(dirname "$0")/version.sh" notes "$version"
