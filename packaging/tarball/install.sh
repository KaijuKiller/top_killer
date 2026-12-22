#!/bin/sh
# Installs top_killer from this folder.
#   ./install.sh                 system-wide, into /usr/local (run with sudo)
#   PREFIX=~/.local ./install.sh just for you
#   ./install.sh --uninstall     removes what it installed (same PREFIX)
set -eu
PREFIX="${PREFIX:-/usr/local}"
here="$(cd "$(dirname "$0")" && pwd)"
docs="LICENSE-MIT LICENSE-APACHE THIRD-PARTY-LICENSES.md RUST-STD-LICENSES.html"
files="bin/top_killer share/applications/top_killer.desktop share/icons/hicolor/scalable/apps/top_killer.svg"
for d in $docs; do files="$files share/doc/top_killer/$d"; done

if [ "${1:-}" = "--uninstall" ]; then
  for f in $files; do rm -f "$PREFIX/$f"; done
  rmdir "$PREFIX/share/doc/top_killer" 2>/dev/null || true
  echo "Removed top_killer from $PREFIX"
  exit 0
fi

install -Dm755 "$here/top_killer" "$PREFIX/bin/top_killer"
install -Dm644 "$here/top_killer.desktop" "$PREFIX/share/applications/top_killer.desktop"
install -Dm644 "$here/top_killer.svg" "$PREFIX/share/icons/hicolor/scalable/apps/top_killer.svg"
for d in $docs; do install -Dm644 "$here/$d" "$PREFIX/share/doc/top_killer/$d"; done
# Refresh the icon cache only where one exists; a new one would hide icons added later.
cache="$PREFIX/share/icons/hicolor/icon-theme.cache"
if [ -f "$cache" ] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" 2>/dev/null || true
fi
echo "Installed top_killer into $PREFIX"
case ":$PATH:" in *":$PREFIX/bin:"*) ;; *) echo "Add $PREFIX/bin to your PATH to run it by name." ;; esac
