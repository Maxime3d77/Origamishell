#!/usr/bin/env bash
set -euo pipefail
usage() { echo "Usage : bash $0 /chemin/OrigamiShell.AppImage|.deb [SHA256SUMS.txt]" >&2; exit 2; }
[[ $# -ge 1 && $# -le 2 && -f "$1" ]] || usage
input="$(realpath -- "$1")"
[[ "$input" == *.AppImage || "$input" == *.deb ]] || usage
if [[ $# == 2 ]]; then
  checksum="$(realpath -- "$2")"
  filename="$(basename -- "$input")"
  expected="$(awk -v file="$filename" '$2==file && length($1)==64 {print $1}' "$checksum")"
  [[ "$expected" =~ ^[[:xdigit:]]{64}$ ]] || { echo "Somme SHA256 absente ou ambiguë." >&2; exit 1; }
  actual="$(sha256sum -- "$input" | cut -d' ' -f1)"
  [[ "${actual,,}" == "${expected,,}" ]] || { echo "Somme SHA256 incorrecte." >&2; exit 1; }
fi
if [[ "$input" == *.deb ]]; then
  [[ -x /usr/bin/apt ]] || { echo "Le DEB nécessite Debian, Ubuntu ou Mint. Utilisez l’AppImage." >&2; exit 1; }
  if [[ $EUID == 0 ]]; then elevate=(); else elevate=(sudo); fi
  "${elevate[@]}" /usr/bin/apt-get update
  exec "${elevate[@]}" /usr/bin/apt install "$input"
fi
[[ $EUID != 0 ]] || { echo "L’AppImage s’installe dans le compte courant. Ne lancez pas cet installateur avec sudo." >&2; exit 1; }
# The release build substitutes this marker with the dependency function.
# In a source checkout, use the adjacent script.
# BEGIN_DEPENDENCIES
bash "$(dirname "${BASH_SOURCE[0]}")/install-dependencies.sh"
# END_DEPENDENCIES
bin="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/128x128/apps"
mkdir -p "$bin" "$apps" "$icons"
tmp="$(mktemp "$bin/.origamishell.XXXXXX")"
trap 'rm -f -- "$tmp"' EXIT
install -m 755 -- "$input" "$tmp"
mv -f -- "$tmp" "$bin/origamishell"
# Logo is an optional release asset. Existing icons are preserved during updates.
logo="$(dirname "$input")/origamishell.png"
if [[ -f "$logo" ]]; then install -m 644 -- "$logo" "$icons/origamishell.png"; fi
execpath="$bin/origamishell"
execpath="${execpath//\\/\\\\}"
execpath="${execpath//\"/\\\"}"
execpath="${execpath//\$/\\\$}"
execpath="${execpath//%/%%}"
printf '[Desktop Entry]\nType=Application\nName=OrigamiShell\nComment=Gestionnaire SSH, SFTP et RDP\nExec="%s"\nIcon=origamishell\nStartupWMClass=origamishell\nTerminal=false\nCategories=System;TerminalEmulator;\n' "$execpath" > "$apps/fr.origamishell.desktop"
echo "OrigamiShell installé dans $bin/origamishell. Lancez-le depuis le menu des applications."
