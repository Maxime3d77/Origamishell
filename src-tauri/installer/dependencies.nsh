!include "x64.nsh"
; Native SSH vault sessions do not need OpenSSH. Manual sessions do.
; Never elevate the application itself; never add the SSH server capability.
!macro NSIS_HOOK_POSTINSTALL
  IfSilent origami_dependencies_done
  ${DisableX64FSRedirection}
  IfFileExists "$SYSDIR\OpenSSH\ssh.exe" 0 origami_dependencies_ask
  IfFileExists "$SYSDIR\OpenSSH\sftp.exe" origami_dependencies_restore origami_dependencies_ask
origami_dependencies_ask:
  MessageBox MB_YESNO|MB_ICONQUESTION "OrigamiShell : le client OpenSSH Windows est manquant. Installer le composant officiel Microsoft pour les connexions SSH/SFTP manuelles ? Windows demandera une autorisation administrateur. Les connexions avec le coffre restent disponibles sans ce composant." IDNO origami_dependencies_restore
  ClearErrors
  ExecShell "runas" "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" '-NoProfile -NonInteractive -Command "Add-WindowsCapability -Online -Name OpenSSH.Client~~~~0.0.1.0 -ErrorAction Stop"' SW_SHOWNORMAL
  IfErrors 0 origami_dependencies_restore
  MessageBox MB_OK|MB_ICONINFORMATION "Installation OpenSSH non lancée. Vous pourrez la relancer depuis les préférences d’OrigamiShell."
origami_dependencies_restore:
  ${EnableX64FSRedirection}
origami_dependencies_done:
!macroend
