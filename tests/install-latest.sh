#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/fixtures" "$tmp/bin"
export FIXTURES="$tmp/fixtures" RESULT="$tmp/result"
cat > "$FIXTURES/releases.json" <<'JSON'
[{"tag_name":"v9.0.0-alpha","draft":true,"published_at":"2026","assets":[]},{"tag_name":"v0.8.0-alpha","draft":false,"published_at":"2026","assets":[{"name":"SHA256SUMS.txt"},{"name":"OrigamiShell_0.8.0_amd64.AppImage"},{"name":"install-origamishell-linux.sh"},{"name":"origamishell.png"}]}]
JSON
printf 'test appimage' > "$FIXTURES/OrigamiShell_0.8.0_amd64.AppImage"
printf 'test logo' > "$FIXTURES/origamishell.png"
cat > "$FIXTURES/install-origamishell-linux.sh" <<'MOCK'
#!/bin/bash
[[ "$(basename "$1")" == OrigamiShell_0.8.0_amd64.AppImage ]]
printf 'installed\n' > "$RESULT"
MOCK
(cd "$FIXTURES" && sha256sum OrigamiShell_0.8.0_amd64.AppImage origamishell.png install-origamishell-linux.sh > SHA256SUMS.txt)
cat > "$tmp/bin/wget" <<'MOCK'
#!/bin/bash
set -eu
while [[ $# -gt 0 ]]; do
  case "$1" in
    -O) out="$2";shift 2;;
    --https-only|-q) shift;;
    https://*) url="$1";shift;;
    *) exit 1;;
  esac
done
if [[ "$url" == *'api.github.com/'* ]]; then cp "$FIXTURES/releases.json" "$out";else cp "$FIXTURES/${url##*/}" "$out";fi
MOCK
chmod +x "$tmp/bin/wget"
export PATH="$tmp/bin:$PATH"
# AppImage is intentionally per-user; skip only if invoked as root.
if [[ $EUID == 0 ]]; then echo "Run the fixture as non-root"; exit 0; fi
bash "$root/scripts/install-latest.sh" --appimage
[[ "$(cat "$RESULT")" == installed ]]
rm "$RESULT";printf 'tampered' >> "$FIXTURES/OrigamiShell_0.8.0_amd64.AppImage"
if bash "$root/scripts/install-latest.sh" --appimage;then echo "Tampered file accepted" >&2;exit 1;fi
[[ ! -e "$RESULT" ]]
echo "Release selection and SHA-256 rejection: OK"
