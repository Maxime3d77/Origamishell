#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
export PATH="$HOME/.cargo/bin:$PATH"
mode="${1:-appimage}"
for tool in cargo rustc npm node pkg-config ssh sftp; do
  command -v "$tool" >/dev/null || { echo "Dépendance manquante : $tool. Voir README.md." >&2; exit 1; }
done
if ! pkg-config --exists gtk+-3.0 webkit2gtk-4.1; then
  echo "Bibliothèques de développement GTK/WebKit manquantes. Installez les paquets de votre distribution (README.md)." >&2; exit 1
fi
npm ci
npm test
cargo test --locked --manifest-path core/Cargo.toml
if [[ "$mode" == "binary" ]]; then
  npm run tauri build -- --no-bundle
  echo "Binaire : src-tauri/target/release/origamishell"
elif [[ "$mode" == "all" ]]; then
  npm run tauri build
else
  case "$mode" in appimage|deb|rpm) npm run tauri build -- --bundles "$mode" ;; *) echo "Usage : $0 [appimage|deb|rpm|all|binary]" >&2; exit 1 ;; esac
fi
