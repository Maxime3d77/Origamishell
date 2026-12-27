# Stage the pinned TigerVNC viewer privately; never install a VNC server.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root 'src-tauri\vendor\tigervnc'
$version = '1.16.2'
$expected = '96A0117C8D0D55EA2E2C20E3D9D9A798011DA8C5A813A35CD0B9E006D58BB7F4'
$work = Join-Path ([IO.Path]::GetTempPath()) ('origami-vnc-' + [Guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $setup = Join-Path $work 'tigervnc.exe'
    $urls = @(
        "https://downloads.sourceforge.net/project/tigervnc/stable/$version/tigervnc64-$version.exe",
        "https://master.dl.sourceforge.net/project/tigervnc/stable/$version/tigervnc64-$version.exe",
        "https://sourceforge.net/projects/tigervnc/files/stable/$version/tigervnc64-$version.exe/download"
    )
    $verified = $false
    foreach ($url in $urls) {
        try {
            if (Test-Path $setup) { Remove-Item -LiteralPath $setup -Force }
            & curl.exe --fail --location --retry 2 --connect-timeout 20 --max-time 180 --output $setup $url
            if ($LASTEXITCODE -ne 0) { throw "Download failed: $LASTEXITCODE" }
            $actual = (Get-FileHash -Algorithm SHA256 $setup).Hash
            if ($actual -ne $expected) { throw "SHA256 mismatch: $actual; bytes: $((Get-Item $setup).Length)" }
            $verified = $true
            break
        } catch { Write-Warning "TigerVNC mirror $url : $_" }
    }
    if (!$verified) { throw "No TigerVNC mirror returned the pinned SHA256 $expected" }
    # TigerVNC uses Inno Setup, not an NSIS archive.
    $extract = Join-Path $work 'installed'
    $log = Join-Path $work 'install.log'
    $process = Start-Process -FilePath $setup -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-','/NOICONS',('/DIR="' + $extract + '"'),('/LOG="' + $log + '"')) -Wait -PassThru
    if ($process.ExitCode -ne 0) {
        if (Test-Path $log) { Get-Content $log -Tail 80 }
        throw "TigerVNC setup failed: $($process.ExitCode)"
    }
    Get-ChildItem $extract -Recurse -File | Select-Object -ExpandProperty FullName | Write-Output
    $viewer = @(Get-ChildItem $extract -Recurse -File -Filter 'vncviewer.exe')
    if ($viewer.Count -ne 1) { throw 'Unexpected TigerVNC installer layout' }
    if (Test-Path $target) { Remove-Item -LiteralPath $target -Recurse -Force }
    New-Item -ItemType Directory -Path $target -Force | Out-Null
    Copy-Item -LiteralPath $viewer[0].FullName -Destination $target
    Get-ChildItem $viewer[0].Directory.FullName -File -Filter '*.dll' | Copy-Item -Destination $target
    $notices = @(Get-ChildItem $extract -Recurse -File | Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE)(\.|$)' })
    foreach ($notice in $notices) { Copy-Item -LiteralPath $notice.FullName -Destination $target -Force }
    if (!$notices.Count) {
        # The viewer installer may name its GPL text differently.
        $license = @(Get-ChildItem $extract -Recurse -File | Where-Object { $_.Extension -in '.txt','.rtf' -and $_.Name -match 'license|licence|copying|gpl' })
        foreach ($notice in $license) { Copy-Item -LiteralPath $notice.FullName -Destination $target -Force }
        if (!$license.Count) { throw 'TigerVNC license missing; inspect installed file listing' }
    }
    Set-Content (Join-Path $target 'ORIGAMISHELL-VENDOR.txt') "TigerVNC $version; SHA256 $expected; https://github.com/TigerVNC/tigervnc ; GPL source: https://github.com/TigerVNC/tigervnc/tree/v$version"
} finally { Remove-Item -LiteralPath $work -Recurse -Force }
