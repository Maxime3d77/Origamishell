#!/usr/bin/env bash
# Resolve the newest published OrigamiShell release (including alphas).
# Download only the expected assets and validate their SHA-256 before use.
set -euo pipefail
repo=Maxime3d77/Origamishell
api="https://api.github.com/repos/$repo/releases?per_page=30"
case "${1:---deb}" in
  --deb) kind=deb;;
  --appimage) kind=AppImage;;
  *) echo "Usage: bash install-latest.sh [--deb | --appimage]" >&2; exit 2;;
esac
[[ $# -le 1 && "$(uname -m)" == x86_64 ]] || { echo "Cette installation nécessite Linux x86_64." >&2; exit 1; }
for tool in wget python3 sha256sum awk; do command -v "$tool" >/dev/null || { echo "Commande requise : $tool" >&2; exit 1; }; done
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
wget --https-only -q -O releases.json "$api"
tag="$(python3 - "$kind" <<'PYTHON'
import json,re,sys
kind=sys.argv[1]
with open("releases.json") as f: releases=json.load(f)
candidates=[]
for r in releases:
    if r.get("draft") or not r.get("published_at"): continue
    tag=r.get("tag_name","")
    m=re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)(-alpha)?",tag)
    if not m: continue
    version=".".join(m.groups()[:3])
    name=f"OrigamiShell_{version}_amd64.{kind}"
    needed={"SHA256SUMS.txt",name}
    if kind=="AppImage": needed.update({"install-origamishell-linux.sh","origamishell.png"})
    if not needed.issubset({a["name"] for a in r.get("assets",[])}): continue
    candidates.append((tuple(map(int,m.groups()[:3])),not bool(m.group(4)),tag))
if not candidates: sys.exit("Aucune release OrigamiShell compatible.")
print(max(candidates)[2])
PYTHON
)"
version="${tag#v}"; version="${version%-alpha}"
asset="OrigamiShell_${version}_amd64.${kind}"
base="https://github.com/$repo/releases/download/$tag"
download(){ wget --https-only -O "$1" "$base/$1"; }
verify(){
  local hash
  hash="$(awk -v file="$1" '$2==file&&length($1)==64 {print $1}' SHA256SUMS.txt)"
  [[ "$hash" =~ ^[[:xdigit:]]{64}$ ]] || { echo "SHA-256 absent ou ambigu pour $1" >&2; exit 1; }
  printf '%s  %s\n' "$hash" "$1" | sha256sum --check -
}
echo "OrigamiShell $tag — $kind"
download SHA256SUMS.txt
download "$asset"; verify "$asset"
if [[ "$kind" == deb ]]; then
  [[ -x /usr/bin/apt ]] || { echo "Utilisez --appimage sur cette distribution." >&2; exit 1; }
  # The apt sandbox user must be able to read the package; only the verified DEB
  # and its ephemeral parent become accessible, not credentials or user files.
  chmod 755 "$tmp"; chmod 644 "$asset"
  if [[ $EUID == 0 ]]; then /usr/bin/apt install "$tmp/$asset"; else sudo /usr/bin/apt install "$tmp/$asset"; fi
else
  [[ $EUID != 0 ]] || { echo "Ne lancez pas l’installation AppImage avec sudo." >&2; exit 1; }
  for f in install-origamishell-linux.sh origamishell.png; do download "$f"; verify "$f"; done
  bash install-origamishell-linux.sh "$tmp/$asset" "$tmp/SHA256SUMS.txt"
fi
