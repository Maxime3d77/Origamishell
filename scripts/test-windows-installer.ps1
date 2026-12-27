[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Setup,
    [Parameter(Mandatory)][string]$Version
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows' -or
    $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Only run this lifecycle test on a disposable GitHub-hosted Windows runner.'
}
$root = Split-Path -Parent $PSScriptRoot
$setupPath = (Resolve-Path -LiteralPath $Setup).Path
$dir = Join-Path $env:RUNNER_TEMP 'OrigamiShell installer lifecycle'
$exe = Join-Path $dir 'origamishell.exe'
$uninstall = Join-Path $dir 'uninstall.exe'
$data = Join-Path $env:APPDATA 'fr.origamishell.desktop'
# Keep the original 0.7.5 baseline for the published 0.7.6 regression.
# New candidates upgrade from the previous complete installer.
if ($Version -eq '0.7.6') {
    $legacyVersion = '0.7.5'
    $legacySha = 'acb3ebc5f9aa330e51ee3df66260d551ea510eaf948e43acfc361914c7b4fd12'
    $legacyBundled = $false
} else {
    $legacyVersion = '0.7.6'
    $legacySha = '2b3cfb212dd74f18e4ced4121ec7a6f99e2c8bebdce8ffe3ae6e4b2db0e540e2'
    $legacyBundled = $true
}
$legacyName = "OrigamiShell_${legacyVersion}_x64-setup.exe"
$legacy = Join-Path $env:RUNNER_TEMP $legacyName
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$desktop = [Environment]::GetFolderPath('DesktopDirectory')
$programs = [Environment]::GetFolderPath('Programs')
$desktopLink = Join-Path $desktop 'OrigamiShell.lnk'
$shell = New-Object -ComObject WScript.Shell

function Get-Registration {
    @(Get-ChildItem -LiteralPath $uninstallKey -ErrorAction SilentlyContinue |
        ForEach-Object { Get-ItemProperty -LiteralPath $_.PSPath } |
        Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq 'OrigamiShell' })
}
function Get-StartLinks {
    @(Get-ChildItem -LiteralPath $programs -Filter 'OrigamiShell.lnk' -File -Recurse -ErrorAction SilentlyContinue)
}
function Assert-Installed([string]$expectedVersion, [bool]$bundled, [bool]$vncBundled = $false) {
    if (!(Test-Path -LiteralPath $exe -PathType Leaf) -or !(Test-Path -LiteralPath $uninstall -PathType Leaf)) {
        throw 'Application or uninstaller missing'
    }
    $registration = @(Get-Registration)
    if ($registration.Count -ne 1 -or $registration[0].DisplayVersion -ne $expectedVersion) {
        throw "Expected one per-user uninstall registration at version $expectedVersion"
    }
    if ($registration[0].UninstallString.Trim('"') -ne $uninstall) {
        throw 'Uninstall registration points to the wrong file'
    }
    $links = @(Get-StartLinks)
    if ($links.Count -ne 1 -or !(Test-Path -LiteralPath $desktopLink -PathType Leaf)) {
        throw 'Start menu or desktop shortcut missing'
    }
    foreach ($link in @($links[0].FullName, $desktopLink)) {
        if ($shell.CreateShortcut($link).TargetPath -ne $exe) {
            throw "Incorrect shortcut target: $link"
        }
    }
    if ($vncBundled) {
        if (!(Test-Path -LiteralPath (Join-Path $dir 'tigervnc/vncviewer.exe') -PathType Leaf)) { throw 'Private TigerVNC viewer missing' }
        if (Test-Path -LiteralPath (Join-Path $dir 'tigervnc/winvnc4.exe')) { throw 'Unexpected bundled VNC server' }
    }
    if ($bundled) {
        foreach ($name in @('ssh.exe','sftp.exe','ssh-keygen.exe')) {
            if (!(Test-Path -LiteralPath (Join-Path $dir "openssh/$name") -PathType Leaf)) {
                throw "Private OpenSSH client missing: $name"
            }
        }
        $groups = & (Join-Path $dir 'openssh/ssh.exe') -Q kex
        if ($LASTEXITCODE -ne 0 -or !($groups -contains 'mlkem768x25519-sha256')) {
            throw 'Private OpenSSH client failed hybrid KEX check'
        }
        if (Test-Path -LiteralPath (Join-Path $dir 'openssh/sshd.exe')) { throw 'Unexpected bundled SSH server' }
        if (!(Test-Path -LiteralPath (Join-Path $env:SystemRoot 'System32/mstsc.exe'))) { throw 'Windows RDP client missing' }
    }
}
function Install-Setup([string]$path) {
    # NSIS /D must be the final argument; it is deliberately not quoted, even with spaces.
    $process = Start-Process -FilePath $path -ArgumentList "/S /D=$dir" -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "Setup failed: $($process.ExitCode)" }
}
function Assert-Gui {
    $app = Start-Process -FilePath $exe -WorkingDirectory $dir -PassThru
    try {
        $deadline = (Get-Date).AddSeconds(90)
        $ready = $false
        do {
            Start-Sleep -Seconds 1
            $app.Refresh()
            if ($app.HasExited) { throw "Application exited early: $($app.ExitCode)" }
            $children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($app.Id)")
            if ($app.MainWindowHandle -ne 0 -and $app.MainWindowTitle -like 'OrigamiShell*' -and
                @($children | Where-Object Name -eq 'msedgewebview2.exe').Count -gt 0) {
                $ready = $true
                break
            }
        } while ((Get-Date) -lt $deadline)
        if (!$ready) { throw 'Main window or WebView2 process did not appear' }
        Start-Sleep -Seconds 3
        $app.Refresh()
        if ($app.HasExited) { throw 'Application crashed after opening' }
        $children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($app.Id)")
        if (@($children | Where-Object Name -eq 'cmd.exe').Count -gt 0) { throw 'Unexpected CMD child at startup' }
        if (!$app.CloseMainWindow() -or !$app.WaitForExit(30000)) { throw 'Application did not close normally' }
        if ($app.ExitCode -ne 0) { throw "Application exit code: $($app.ExitCode)" }
    } finally {
        if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() }
        $app.Dispose()
    }
}
function Remove-Installation {
    $process = Start-Process -FilePath $uninstall -ArgumentList '/S' -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "Uninstaller failed: $($process.ExitCode)" }
    # NSIS may remove its own executable after the child has exited.
    $deadline = (Get-Date).AddSeconds(30)
    do {
        if (!(Test-Path -LiteralPath $exe) -and !(Test-Path -LiteralPath $uninstall)) { break }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    if ((Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $uninstall) -or
        (Test-Path -LiteralPath (Join-Path $dir 'openssh/ssh.exe')) -or
        (Test-Path -LiteralPath (Join-Path $dir 'tigervnc/vncviewer.exe')) -or
        @(Get-Registration).Count -ne 0 -or @(Get-StartLinks).Count -ne 0 -or
        (Test-Path -LiteralPath $desktopLink)) {
        throw 'Uninstaller left binaries, registration or shortcuts'
    }
}
function Invoke-Fixture([string]$mode) {
    & cargo run --quiet --locked --manifest-path (Join-Path $root 'core/Cargo.toml') --example installer_fixture -- $mode
    if ($LASTEXITCODE -ne 0) { throw "Fixture $mode failed" }
}
function Get-DataHashes {
    foreach ($name in @('config.json','vault.json')) {
        (Get-FileHash -LiteralPath (Join-Path $data $name) -Algorithm SHA256).Hash
    }
}
function Assert-DataUnchanged {
    $after = @(Get-DataHashes)
    if (($before -join ',') -ne ($after -join ',')) { throw 'Installer changed profile or vault bytes' }
    Invoke-Fixture 'verify'
}

# Refuse even a previously installed copy on a reused runner.
if ((Test-Path -LiteralPath $dir) -or @(Get-Registration).Count -ne 0 -or
    (Test-Path -LiteralPath $desktopLink) -or @(Get-StartLinks).Count -ne 0 -or
    (Test-Path -LiteralPath (Join-Path $data 'config.json')) -or
    (Test-Path -LiteralPath (Join-Path $data 'vault.json')) -or
    (Test-Path -LiteralPath (Join-Path $data 'vault-keyring.enabled')) -or
    ($null -ne (Get-ItemProperty -LiteralPath $runKey -Name 'OrigamiShell' -ErrorAction SilentlyContinue))) {
    throw 'Runner already contains OrigamiShell or user data'
}
$oldPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$hadSshd = $null -ne (Get-Service sshd -ErrorAction SilentlyContinue)

Write-Host '=== Fresh installation / real GUI ==='
Install-Setup $setupPath
Assert-Installed $Version $true $true
Assert-Gui
Remove-Installation

Write-Host "=== Upgrade from the immutable $legacyVersion alpha ==="
Invoke-WebRequest -Uri "https://github.com/Maxime3d77/Origamishell/releases/download/v${legacyVersion}-alpha/$legacyName" -OutFile $legacy
if ((Get-FileHash -LiteralPath $legacy -Algorithm SHA256).Hash -ne $legacySha) { throw 'Previous installer digest mismatch' }
Install-Setup $legacy
Assert-Installed $legacyVersion $legacyBundled $false
Invoke-Fixture 'seed'
$before = @(Get-DataHashes)
Install-Setup $setupPath
Assert-Installed $Version $true $true
Assert-DataUnchanged
Assert-Gui
Assert-DataUnchanged

Write-Host '=== Repair / repeat installation ==='
Install-Setup $setupPath
Assert-Installed $Version $true $true
Assert-DataUnchanged

Write-Host '=== Uninstall without data deletion ==='
# Mimic the opt-in application startup registry entry on the disposable runner.
if (!(Test-Path -LiteralPath $runKey)) { New-Item -Path $runKey | Out-Null }
New-ItemProperty -LiteralPath $runKey -Name 'OrigamiShell' -PropertyType String -Value ('"' + $exe + '"') -Force | Out-Null
Remove-Installation
Assert-DataUnchanged
if ($null -ne (Get-ItemProperty -LiteralPath $runKey -Name 'OrigamiShell' -ErrorAction SilentlyContinue)) {
    throw 'Startup entry left by uninstaller'
}
if ($oldPath -ne [Environment]::GetEnvironmentVariable('Path', 'User')) { throw 'Installer modified user PATH' }
if ($hadSshd -ne ($null -ne (Get-Service sshd -ErrorAction SilentlyContinue))) { throw 'Installer changed SSH server service presence' }
Write-Host 'Windows installer lifecycle passed.'
