# Dependency maintenance

Enable the Renovate GitHub App for this repository at https://github.com/apps/renovate and merge renovate.json into main. Configuration alone does not activate the bot.

Renovate monitors npm, Cargo, GitHub Actions and pinned Windows vendor versions. Review all PRs and require Linux and Windows CI before merging. Vendor version changes require updating the SHA-256 pin in the corresponding preparation script using independently verified upstream metadata. Never bypass checksum validation. Check upstream licensing and notices when updating redistributed binaries.

Linux dependencies are maintained by the distribution package manager; run normal OS security updates. `xdotool` is required for RDP toolbar shortcut injection on X11/XWayland. Windows private OpenSSH and TigerVNC are updated by installing a new OrigamiShell release. WebView2 Evergreen is maintained by Microsoft. Do not silently replace private binaries at runtime.

The release workflow publishes immutable versioned alpha packages after successful builds on main; bump the application version consistently before publishing dependency updates. A merge without a version bump does not replace an existing release.
