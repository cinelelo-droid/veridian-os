# VeridianOS - Lane-06 determinism batch driver for the 'storage' gate row
#
# Companion to ci-boot-determinism.ps1: replicates its per-run discipline
# (runNN\ dir, run.exitcode sentinel, run.stdout/stderr redirects, parent
# bound) but drives the gate FLAT against the lane17 'storage' row recipe
# (KernelFeatures storage-d1 + q35/VT-d + virtio-blk scratch image + Smp 1
# + -Markers storage), because the stock harness is bound to the default
# marker table. Produces a standard runNN layout that the stock harness's
# -ParseOnly can re-analyze (its marker table stays the default chain —
# treat the aux/per-run metrics as authoritative, not marker presence).
#
# NOTE: this is the lane06-tree analogue of the integration 'storage-d2'
# batch request — lane06 has no storage-d2 feature/row (its kernel Cargo
# exposes storage-d1 only; the d2/d3 vfs_server chain is integration-side).
#
# Usage:
#   powershell -File tools\ci-boot-determinism-storage.ps1 -Runs 10 -RunTag residual-storage-N10
#
[CmdletBinding()]
param(
    [int]$Runs = 10,
    [int]$QemuTimeoutSec = 120,
    [int]$BuildTimeoutSec = 600,
    [int]$LockTimeoutSec = 600,
    [int]$LockStaleSec = 600,
    [string]$RunDir = "",
    [string]$RunTag = "",
    [switch]$NoShell
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
if (-not $RunTag) { $RunTag = Get-Date -Format "yyyyMMdd-HHmmss" }
if (-not $RunDir) {
    $RunDir = Join-Path $ProjectRoot ("kernel\logs\lane06\determinism\" + $RunTag)
}
New-Item -ItemType Directory -Path $RunDir -Force | Out-Null

$gateScript = Join-Path $ProjectRoot "tools\ci-boot-smoke.ps1"
if (-not (Test-Path -LiteralPath $gateScript -PathType Leaf)) {
    Write-Host "[CI-BOOT-DET-STORAGE] INFRA: gate script missing at $gateScript" -ForegroundColor Red
    exit 2
}

# -- Scratch virtio-blk image (storage row recipe: build_d1_disk.py, else
#    zeroed 8 MiB fallback) ---------------------------------------------
$blkImg = Join-Path $RunDir "storage-d1.scratch.img"
Remove-Item -LiteralPath $blkImg -Force -ErrorAction SilentlyContinue
$builder = Join-Path $ProjectRoot "tools\build_d1_disk.py"
$py = (Get-Command python -ErrorAction SilentlyContinue).Source
if (-not $py) { $py = (Get-Command python3 -ErrorAction SilentlyContinue).Source }
$made = $false
if ($py -and (Test-Path -LiteralPath $builder -PathType Leaf)) {
    Write-Host "[CI-BOOT-DET-STORAGE] scratch blk img: build_d1_disk.py -> $blkImg" -ForegroundColor DarkGray
    & $py $builder $blkImg | ForEach-Object { Write-Host "  $_" -ForegroundColor DarkGray }
    $made = ($LASTEXITCODE -eq 0) -and (Test-Path -LiteralPath $blkImg -PathType Leaf)
}
if (-not $made) {
    Write-Host "[CI-BOOT-DET-STORAGE] scratch blk img: builder unavailable; writing zeroed 8 MiB fallback" -ForegroundColor Yellow
    [System.IO.File]::WriteAllBytes($blkImg, (New-Object byte[] (8 * 1024 * 1024)))
    $made = Test-Path -LiteralPath $blkImg -PathType Leaf
}
if (-not $made) {
    Write-Host "[CI-BOOT-DET-STORAGE] INFRA: scratch virtio-blk image creation failed" -ForegroundColor Red
    exit 2
}
$blkImgQemu = ($blkImg -replace '\\', '/')

# Storage row QEMU recipe, mirrored verbatim from ci-boot-smoke.ps1
# $GateProfiles['storage'].QemuExtraArgs with {BLKIMG} substituted.
$qemuExtra = @(
    '-machine', 'q35',
    '-cpu', 'max',
    '-device', 'intel-iommu,dma-translation=on',
    '-drive', "file=$blkImgQemu,if=none,id=testdrv,format=raw",
    '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on'
)
$qemuExtraArg = ($qemuExtra | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ','

$gitSha = ""
try { $gitSha = (& git -C $ProjectRoot rev-parse --short HEAD 2>$null).Trim() } catch { }
Write-Host "[CI-BOOT-DET-STORAGE] ====================================================" -ForegroundColor Magenta
Write-Host "[CI-BOOT-DET-STORAGE]  storage-row determinism batch (lane06 'storage' = d1; d2 absent on this branch)" -ForegroundColor Magenta
Write-Host "[CI-BOOT-DET-STORAGE]  worktree: $ProjectRoot  (git $gitSha)" -ForegroundColor Magenta
Write-Host "[CI-BOOT-DET-STORAGE]  runs: $Runs  smp: 1 (row-forced)  scripted: $(-not $NoShell)  markers: 16 (storage chain)" -ForegroundColor Magenta
Write-Host "[CI-BOOT-DET-STORAGE]  evidence: $RunDir" -ForegroundColor Magenta
Write-Host "[CI-BOOT-DET-STORAGE] ====================================================" -ForegroundColor Magenta

$childBoundSec = $BuildTimeoutSec + $QemuTimeoutSec + (2 * $LockTimeoutSec) + 180
$runRecs = New-Object System.Collections.Generic.List[object]

for ($i = 1; $i -le $Runs; $i++) {
    $name = "run{0:d2}" -f $i
    $runLogDir = Join-Path $RunDir $name
    New-Item -ItemType Directory -Path $runLogDir -Force | Out-Null
    $exitFile  = Join-Path $runLogDir "run.exitcode"
    $runOut    = Join-Path $runLogDir "run.stdout.txt"
    $runErr    = Join-Path $runLogDir "run.stderr.txt"
    Remove-Item -LiteralPath $exitFile, $runOut, $runErr -Force -ErrorAction SilentlyContinue

    $skipThis = ($i -gt 1)
    $cmd = "& '" + ($gateScript -replace "'", "''") + "'" +
        " -BuildMode 'debug' -BuildTimeoutSec $BuildTimeoutSec" +
        " -QemuTimeoutSec $QemuTimeoutSec -LockTimeoutSec $LockTimeoutSec" +
        " -LockStaleSec $LockStaleSec -LogDir '" + ($runLogDir -replace "'", "''") + "'" +
        " -Smp 1 -KernelFeatures 'storage-d1' -Markers storage -QemuExtraArgs $qemuExtraArg"
    if (-not $NoShell) { $cmd += " -ScriptedShell" }
    if ($skipThis)     { $cmd += " -SkipBuild" }
    $cmd += "; Set-Content -LiteralPath '" + ($exitFile -replace "'", "''") + "' -Value `$LASTEXITCODE"

    Write-Host "[CI-BOOT-DET-STORAGE] ----------------------------------------------------" -ForegroundColor Magenta
    Write-Host ("[CI-BOOT-DET-STORAGE] RUN {0}/{1}  logdir={2}  build={3}" -f $i, $Runs, $runLogDir,
        $(if ($skipThis) { 'skip' } else { 'yes' })) -ForegroundColor Magenta

    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $exitCode = $null
    $verdict = "INFRA"
    $detail = "child did not start"
    try {
        $proc = Start-Process -FilePath "powershell.exe" `
            -ArgumentList @("-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", $cmd) `
            -WorkingDirectory $ProjectRoot `
            -RedirectStandardOutput $runOut `
            -RedirectStandardError $runErr `
            -PassThru -NoNewWindow
        $finished = $proc.WaitForExit($childBoundSec * 1000)
        if (-not $finished) {
            & taskkill.exe /F /T /PID $proc.Id 2>&1 | Out-Null
            $detail = "INFRA: run exceeded parent bound ${childBoundSec}s"
        } elseif (Test-Path -LiteralPath $exitFile -PathType Leaf) {
            try { $exitCode = [int](Get-Content -LiteralPath $exitFile -Raw).Trim() } catch { $exitCode = $null }
        }
        if ($null -eq $exitCode -and $finished) {
            $detail = "INFRA: exit-code sentinel missing; child died abnormally"
        }
    } catch {
        $detail = "INFRA: runner exception: " + $_.Exception.Message
    }
    $sw.Stop()

    # Lift the child's verdict detail out of its transcript.
    $transcript = ""
    if (Test-Path -LiteralPath $runOut -PathType Leaf) {
        $fs = $null
        try {
            $fs = [System.IO.File]::Open($runOut, [System.IO.FileMode]::Open,
                [System.IO.FileAccess]::Read,
                [System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete)
            $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8)
            $transcript = $sr.ReadToEnd()
        } catch { } finally { if ($fs) { $fs.Dispose() } }
    }
    if ($transcript -match '(?m)^\[CI-BOOT-SMOKE\] detail: (.+)$') {
        $detail = $Matches[1].Trim()
    }
    if ($null -ne $exitCode) {
        $verdict = $(if ($exitCode -eq 0) { "PASS" } else { "FAIL" })
    }
    Write-Host ("[CI-BOOT-DET-STORAGE] RUN {0} verdict: {1} exit={2}  wall={3:N1}s  {4}" -f
        $i, $verdict, $(if ($null -eq $exitCode) { '?' } else { $exitCode }),
        $sw.Elapsed.TotalSeconds, $detail) -ForegroundColor $(if ($exitCode -eq 0) { "Green" } else { "Red" })

    $runRecs.Add([pscustomobject]@{ Run = $i; ExitCode = $exitCode; Verdict = $verdict; Detail = $detail; WallSec = [Math]::Round($sw.Elapsed.TotalSeconds,1) })
}

$passRuns = @($runRecs | Where-Object { $_.ExitCode -eq 0 }).Count
$overall = if ($passRuns -eq $Runs) { "DETERMINISTIC" } else { "FLAKY" }
Write-Host "[CI-BOOT-DET-STORAGE] ====================================================" -ForegroundColor Magenta
Write-Host ("[CI-BOOT-DET-STORAGE] RESULT: {0}  (pass {1}/{2})" -f $overall, $passRuns, $Runs) -ForegroundColor $(if ($passRuns -eq $Runs) { "Green" } else { "Red" })
foreach ($r in $runRecs) {
    Write-Host ("[CI-BOOT-DET-STORAGE]   run{0}: {1} exit={2} wall={3:N1}s  {4}" -f $r.Run, $r.Verdict, $r.ExitCode, $r.WallSec, $r.Detail) -ForegroundColor $(if ($r.ExitCode -eq 0) { "Green" } else { "Red" })
}
Write-Host "[CI-BOOT-DET-STORAGE] ====================================================" -ForegroundColor Magenta
if ($passRuns -eq $Runs) { exit 0 } else { exit 1 }
