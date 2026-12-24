# The pinned Microsoft Win32-OpenSSH client distribution is bundled privately.
# No Windows capability, service, PATH entry or firewall rule is installed.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root 'src-tauri\vendor\openssh'
$version = '10.4.0.0p1-Preview'
$expected = 'b67ff8becd203502190ec42ac7787c24c2cd3325ed7700485fe7a1c83d2a7957'
$work = Join-Path ([System.IO.Path]::GetTempPath()) ('origamishell-openssh-' + [Guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $archive = Join-Path $work 'OpenSSH-Win64.zip'
    Invoke-WebRequest -Uri "https://github.com/PowerShell/Win32-OpenSSH/releases/download/$version/OpenSSH-Win64.zip" -OutFile $archive
    if ((Get-FileHash -Algorithm SHA256 $archive).Hash.ToLowerInvariant() -ne $expected) {
        throw 'Win32-OpenSSH: empreinte incorrecte'
    }
    Expand-Archive -LiteralPath $archive -DestinationPath (Join-Path $work 'extracted')
    $ssh = @(Get-ChildItem (Join-Path $work 'extracted') -Recurse -File -Filter 'ssh.exe')
    if ($ssh.Count -ne 1) { throw 'Win32-OpenSSH: structure ZIP inattendue' }
    $source = $ssh[0].Directory.FullName
    # Stage only client binaries, their libraries and notices (never sshd/sftp-server).
    if (Test-Path $target) { Remove-Item -LiteralPath $target -Recurse -Force }
    New-Item -ItemType Directory -Path $target -Force | Out-Null
    $client = @('ssh.exe','sftp.exe','ssh-keygen.exe','ssh-add.exe','ssh-keyscan.exe','scp.exe','ssh-sk-helper.exe','ssh-pkcs11-helper.exe')
    Get-ChildItem -LiteralPath $source -File | Where-Object {
        $_.Name -in $client -or $_.Extension -eq '.dll' -or
        $_.Name -match '^(LICENSE|LICENCE|NOTICE|COPYING|THIRD.PARTY|README)' -or $_.Extension -eq '.txt'
    } | Copy-Item -Destination $target
    foreach ($name in @('ssh.exe','sftp.exe','ssh-keygen.exe')) {
        if (!(Test-Path (Join-Path $target $name) -PathType Leaf)) { throw "Client manquant : $name" }
    }
    if (!(Get-ChildItem $target -File | Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING)' })) {
        throw 'Licence du fournisseur absente'
    }
    Set-Content -LiteralPath (Join-Path $target 'ORIGAMISHELL-VENDOR.txt') -Value "Microsoft Win32-OpenSSH $version; archive SHA256 $expected; https://github.com/PowerShell/Win32-OpenSSH"
    & (Join-Path $target 'ssh.exe') -V
    if ($LASTEXITCODE -ne 0) { throw 'Le client OpenSSH ne démarre pas' }
    $groups = & (Join-Path $target 'ssh.exe') -Q kex
    if ($LASTEXITCODE -ne 0 -or !($groups -contains 'mlkem768x25519-sha256')) {
        throw 'ML-KEM absent du client OpenSSH intégré'
    }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
