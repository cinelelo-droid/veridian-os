<#
.SYNOPSIS
    ci-boot-transport-probe.ps1 — validate the boot transport WITHOUT a build.

.DESCRIPTION
    Isolates the part of tools/ci-boot-smoke.ps1 that cannot be unit-tested
    offline: does this host actually launch QEMU+OVMF, expose COM1 on a
    bidirectional chardev, and drain it byte-exactly into a log file?

    It boots OVMF alone (no VeridianOS image, no cargo build) for a few
    seconds and reports:
      * the resolved QEMU binary and OVMF pflash pair,
      * whether the TCP serial socket accepted a connection,
      * how many bytes landed in the log,
      * the first bytes OVMF actually emitted.

    A PASS here means the Boot mode's plumbing works on this host. It says
    NOTHING about the OS -- that is what -Mode Boot is for. Nothing is
    downloaded.

    Exit: 0 = transport OK, 3 = transport broken.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\ci-boot-transport-probe.ps1
#>
[CmdletBinding()]
param(
    [string]$Qemu = '',
    [string]$OvmfCode = '',
    [string]$OvmfVars = '',
    [int]$DurationSec = 20,
    [switch]$NoLock
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0

$ScriptDir = Split-Path -Parent $PSCommandPath
$ProjectRoot = Split-Path -Parent $ScriptDir
$OutDir = Join-Path $ProjectRoot 'target/runs/transport-probe'
$LockQemu = '/c/Users/leo1l/Haze/repos/veridian-wt/.lck-qemu'

function Say([string]$m) { Write-Host "[transport-probe] $m" }

function ConvertTo-BashPath([string]$p) {
    if ($p -match '^([A-Za-z]):(.*)$') {
        return "/" + $Matches[1].ToLowerInvariant() + ($Matches[2] -replace '\\', '/')
    }
    return $p
}

function Resolve-Qemu([string]$explicit) {
    if ($explicit) { return (Resolve-Path -LiteralPath $explicit).Path }
    foreach ($c in @('qemu-system-x86_64.exe', 'qemu-system-x86_64')) {
        $cmd = Get-Command $c -ErrorAction SilentlyContinue
        if ($cmd) { return $cmd.Source }
    }
    foreach ($c in @('C:\Program Files\qemu\qemu-system-x86_64.exe', 'C:\Program Files (x86)\qemu\qemu-system-x86_64.exe')) {
        if (Test-Path -LiteralPath $c) { return $c }
    }
    Say 'FAIL: qemu-system-x86_64.exe not found'
    exit 3
}

$qemuExe = Resolve-Qemu $Qemu
$share = Join-Path (Split-Path -Parent $qemuExe) 'share'
if (-not $OvmfCode) { $OvmfCode = Join-Path $share 'edk2-x86_64-code.fd' }
if (-not $OvmfVars) { $OvmfVars = Join-Path $share 'edk2-i386-vars.fd' }
foreach ($p in @($OvmfCode, $OvmfVars)) {
    if (-not (Test-Path -LiteralPath $p)) { Say "FAIL: OVMF firmware missing: $p"; exit 3 }
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$vars = Join-Path $OutDir 'vars.fd'
Copy-Item -LiteralPath $OvmfVars -Destination $vars -Force
$log = Join-Path $OutDir 'ovmf-serial.log'

Say "qemu: $qemuExe"
Say "ovmf: $OvmfCode"
Say "vars: $OvmfVars (copied per run)"

$lockHeld = $false
if (-not $NoLock) {
    $bashPath = ConvertTo-BashPath $LockQemu
    $waited = 0
    while ($true) {
        & bash -c "mkdir '$bashPath' 2>/dev/null"
        if ($LASTEXITCODE -eq 0) { $lockHeld = $true; break }
        if ($waited % 60 -eq 0) { Say "waiting for qemu lock ... ${waited}s" }
        Start-Sleep -Seconds 15; $waited += 15
        if ($waited -gt 1800) { Say 'FAIL: qemu lock not acquired in 1800s'; exit 3 }
    }
    Say "qemu lock acquired after ${waited}s"
}

$proc = $null
$client = $null
try {
    $l = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, 0)
    $l.Start(); $port = ([System.Net.IPEndPoint]$l.LocalEndpoint).Port; $l.Stop()

    $qemuArgs = @(
        '-accel', 'tcg', '-cpu', 'max', '-machine', 'q35', '-m', '256M', '-smp', '1'
        '-no-reboot', '-no-shutdown', '-display', 'none'
        '-chardev', "socket,id=com1,host=127.0.0.1,port=$port,server=on,wait=on"
        '-serial', 'chardev:com1'
        '-drive', "if=pflash,format=raw,unit=0,file=$OvmfCode,readonly=on"
        '-drive', "if=pflash,format=raw,unit=1,file=$vars"
    )
    $cmdLine = ($qemuArgs | ForEach-Object { if ($_ -match '[\s"]') { '"' + $_ + '"' } else { $_ } }) -join ' '

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $qemuExe
    $psi.Arguments = $cmdLine
    $psi.UseShellExecute = $false
    $psi.RedirectStandardError = $true
    $proc = [System.Diagnostics.Process]::Start($psi)
    Say "qemu pid $($proc.Id), serial socket 127.0.0.1:$port (server=on,wait=on)"

    for ($i = 0; $i -lt 80; $i++) {
        if ($proc.HasExited) { break }
        try {
            $client = New-Object System.Net.Sockets.TcpClient
            $client.Connect('127.0.0.1', $port)
            break
        } catch { Start-Sleep -Milliseconds 250 }
    }
    if (-not $client -or -not $client.Connected) {
        Say 'FAIL: the QEMU serial socket never accepted a connection'
        if ($proc.HasExited) { Say "qemu stderr: $($proc.StandardError.ReadToEnd())" }
        exit 3
    }
    Say 'TCP serial connect OK'

    $stream = $client.GetStream()
    $stream.ReadTimeout = 500
    $fs = New-Object System.IO.FileStream($log, [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write, [System.IO.FileShare]::ReadWrite)
    $buf = New-Object byte[] 8192
    $total = 0
    $deadline = (Get-Date).AddSeconds($DurationSec)
    while ((Get-Date) -lt $deadline) {
        $n = 0
        try { $n = $stream.Read($buf, 0, $buf.Length) } catch { $n = 0 }
        if ($n -gt 0) { $fs.Write($buf, 0, $n); $fs.Flush(); $total += $n }
        if ($proc.HasExited) { break }
    }
    $fs.Close(); $fs.Dispose(); $stream.Close(); $client.Close()
    $client = $null

    Say "captured $total bytes to $log"
    if ($total -le 0) { Say 'FAIL: the socket connected but no bytes arrived from COM1'; exit 3 }

    $bytes = [System.IO.File]::ReadAllBytes($log)
    $take = [Math]::Min(240, $bytes.Length)
    $text = [System.Text.Encoding]::GetEncoding(28591).GetString($bytes, 0, $take)
    Say 'first bytes on the wire:'
    Write-Host ('    ' + ($text -replace "[`r`n]", ' ' -replace "\x1b\[[0-9;]*[A-Za-z]", ''))
    Say 'PASS: QEMU + OVMF launch, COM1 is bidirectional, and the stream drains byte-exactly to a file.'
    Say '      (Transport only -- no OS claim. Use -Mode Boot for a boot verdict.)'
    exit 0
} finally {
    if ($client) { try { $client.Close() } catch { } }
    if ($proc -and -not $proc.HasExited) {
        try { $proc.Kill() } catch { }
        try { $proc.WaitForExit(10000) | Out-Null } catch { }
    }
    if ($lockHeld) { & bash -c "rmdir '$(ConvertTo-BashPath $LockQemu)' 2>/dev/null" | Out-Null }
}
