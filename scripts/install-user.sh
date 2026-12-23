#!/usr/bin/env bash
set -euo pipefail
[[ $EUID != 0 ]] || { echo "L’installation utilisateur ne doit pas être lancée sous sudo." >&2; exit 1; }
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
input="${1:-$root/src-tauri/target/release/origamishell}"
if [[ ! -f "$input" ]]; then
  echo "Usage : $0 /chemin/OrigamiShell.AppImage (ou binaire compilé)" >&2; exit 1
fi
bash "$root/scripts/install-dependencies.sh"
bin="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/128x128/apps"
mkdir -p "$bin" "$apps" "$icons"
tmp="$(mktemp "$bin/.origamishell.XXXXXX")"
trap 'rm -f -- "$tmp"' EXIT
install -m 755 -- "$input" "$tmp"
mv -f -- "$tmp" "$bin/origamishell"
install -m 644 "$root/src-tauri/icons/128x128.png" "$icons/origamishell.png"
# Desktop Entry encodes special characters in paths; use a quoted executable.
execpath="${bin}/origamishell"
execpath="${execpath//\\/\\\\}"
execpath="${execpath//\"/\\\"}"
execpath="${execpath//\$/\\\$}"
execpath="${execpath//\%/%%}"
printf '[Desktop Entry]\nType=Application\nName=OrigamiShell\nComment=Gestionnaire SSH et SFTP\nExec="%s"\nIcon=origamishell\nStartupWMClass=origamishell\nTerminal=false\nCategories=System;TerminalEmulator;\n' "$execpath" > "$apps/fr.origamishell.desktop"
echo "Installé sans root : $bin/origamishell"
echo "Lancez OrigamiShell depuis le menu des applications."
