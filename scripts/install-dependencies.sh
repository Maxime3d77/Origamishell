#!/usr/bin/env bash
# Install runtime prerequisites, not development tooling.
set -euo pipefail
if [[ $EUID -eq 0 ]]; then elevate=(); elif command -v sudo >/dev/null; then elevate=(sudo); else
  echo "Les dépendances système nécessitent un administrateur (sudo)." >&2; exit 1
fi
# Use only the distribution package manager; no third-party repositories.
if [[ -x /usr/bin/apt-get ]]; then
  candidate() { LC_ALL=C apt-cache policy "$1" | grep -Eq 'Candidate: [^ (]'; }
  choose() { local p; for p in "$@"; do if candidate "$p"; then printf '%s\n' "$p"; return 0; fi; done; echo "Paquet indisponible : $*" >&2; return 1; }
  "${elevate[@]}" /usr/bin/apt-get update
  rdp="$(choose freerdp3-x11 freerdp2-x11)"
  fuse="$(choose libfuse2t64 libfuse2)"
  polkit="$(choose pkexec policykit-1)"
  gtk="$(choose libgtk-3-0t64 libgtk-3-0)"
  "${elevate[@]}" /usr/bin/apt-get install openssh-client xdg-utils libsecret-tools xdotool tigervnc-viewer "$rdp" "$fuse" "$polkit" "$gtk" libwebkit2gtk-4.1-0 libayatana-appindicator3-1
elif [[ -x /usr/bin/pacman ]]; then
  # Do not refresh standalone: Arch does not support partial upgrades.
  "${elevate[@]}" /usr/bin/pacman -S --needed openssh xdg-utils libsecret xdotool freerdp tigervnc fuse2 polkit gtk3 webkit2gtk-4.1
elif [[ -x /usr/bin/dnf ]]; then
  "${elevate[@]}" /usr/bin/dnf install openssh-clients xdg-utils /usr/bin/secret-tool xdotool freerdp tigervnc fuse-libs polkit gtk3 webkit2gtk4.1
else
  echo "Distribution non reconnue. Installez OpenSSH, FreeRDP, Secret Service, FUSE 2, GTK 3 et WebKitGTK 4.1." >&2; exit 1
fi
