# VeridianOS - CI Boot-Determinism Harness (Lane 06 / boot-platform)
#
# Runs the existing ci-boot-smoke.ps1 gate N times in a row on the DEFAULT
# profile (default feature set, -smp 4, scripted-shell 13-marker chain by
# default), captures each run's transcript + serial log into a per-run
# directory, then measures per-marker determinism:
#
#   * presence    - marker found in the serial log (all runs?)
#   * timing      - gate-observed marker time (@Ts since QEMU launch):
#                   min/mean/max/stddev across runs
#   * position    - byte offset + serial-line index of first occurrence:
#                   min/max/spread across runs
#   * ordering    - per-run byte-offset rank of every marker vs expected
#                   chain order; any inversion is reported as a reorder
#   * context     - the serial line containing each marker; a marker that
#                   lands on DIFFERENT lines across runs (e.g. interleaved
#                   with another agent's print) is flagged CONTEXT-VARIANT
#
# Plus run-level flake signatures: gate exit code, shell-step count,
# registry-storm volume ('[registry] Returning error status! Words:
# UNKNOWN' count - milestone Finding-2 signature), fault/fatal lines,
# serial size variance.
#
# QEMU serialisation is inherited: every child run is a normal gate
# invocation, so .lck-build/.lck-qemu discipline is untouched - this script
# just calls the gate sequentially. The FIRST run builds the ESP (bounded
# by -BuildTimeoutSec); later runs pass -SkipBuild so only guest-boot
# behaviour is measured (use -SkipBuild here to skip even the first build).
#
# Expected-marker table below MIRRORS the gate contract
# (ci-boot-smoke.ps1 $OrderedMarkers + the -ScriptedShell additions).
# Authority check: the child transcript enumerates 'marker k/N' - if N
# differs from this table the report warns and transcripts remain
# authoritative for presence, this table for absence classification.
#
# Outputs (default $RunDir = kernel\logs\lane06\determinism\<tag>):
#   runNN\                 per-run gate -LogDir (serial log, transcript,
#                          commands log, qemu out/err, exitcode sentinel)
#   determinism-report.md  human-readable verdict + tables
#   determinism-summary.json  machine-readable raw data
#
# Exit codes:
#   0  DETERMINISTIC - every run passed, all markers present in all runs,
#      no ordering inversions
#   1  FLAKY         - at least one run failed, a marker was absent in some
#                      run, or an ordering inversion was observed
#   2  INFRA         - harness itself could not complete N child runs
#
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-boot-determinism.ps1
#   powershell -File tools\ci-boot-determinism.ps1 -Runs 5 -RunTag baseline
#   powershell -File tools\ci-boot-determinism.ps1 -Runs 3 -NoShell   # 11-marker chain, no shell steps
#   powershell -File tools\ci-boot-determinism.ps1 -ParseOnly -RunDir kernel\logs\lane06\determinism\<tag>

[CmdletBinding()]
param(
    [int]$Runs = 5,
    [int]$QemuTimeoutSec = 120,    # forwarded per run (gate default)
    [int]$BuildTimeoutSec = 600,   # run-1 build cap (cold-cache safe)
    [int]$LockTimeoutSec = 600,    # forwarded per run (gate default)
    [int]$LockStaleSec = 600,
    [string]$RunDir = "",          # default: kernel\logs\lane06\determinism\<tag>
    [string]$RunTag = "",          # default: yyyyMMdd-HHmmss
    [ValidateRange(1,4)] [int]$Smp = 4,
    [switch]$SkipBuild,            # reuse existing target\esp for ALL runs
    [switch]$NoShell,              # plain file-serial mode: 11 markers, no shell steps
    [string]$GateProfile = "",     # run each child via gate -Profile mode (e.g. 'default');
                                   # serial/transcript then live under runNN\profile-<name>
    [switch]$ParseOnly             # skip QEMU; re-analyze existing runNN dirs in -RunDir
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)

if (-not $RunTag) { $RunTag = Get-Date -Format "yyyyMMdd-HHmmss" }
if (-not $RunDir) {
    $RunDir = Join-Path $ProjectRoot ("kernel\logs\lane06\determinism\" + $RunTag)
}
New-Item -ItemType Directory -Path $RunDir -Force | Out-Null

# -- Expected marker contract (mirror of ci-boot-smoke.ps1) ---------------
$ExpectedMarkers = @(
    '[BOOT] VeridianOS Bootloader',
    '[KERN] VeridianOS boot',
    '[KERN] BootInfo validated',
    '[KERN] Memory management initialized',
    'VeridianOS Phase V: Userland Transition',
    '[KERN] Found initramfs',
    '[LOADER] Process spawned and scheduled',
    '[SCHED] Scheduler started',
    '[init] Initramfs loaded successfully at ring 3!',
    "[init] Found and spawning 'registry.elf'",
    "[init] Found and spawning 'llm_agent.elf'"
)
if (-not $NoShell) {
    $ExpectedMarkers += @(
        '[llm_agent] Heap initialized',
        '[vision_agent] Booting'
    )
}
# -GateProfile: the child's marker chain comes from the gate's own profile
# table (rows are self-contained), and the scripted-shell banner append does
# NOT apply (profile children replace $OrderedMarkers via -Markers). Mirror
# the resolved chain here for per-marker stats only.
if ($GateProfile) {
    switch ($GateProfile) {
        'default' {
            # The 'default' profile row IS the standard chain (row Notes:
            # 'plain gate; identical to a no-flag invocation') - the base
            # table (+ scripted bonus pair) already matches it; keep as-is.
        }
        'storage' {
            $ExpectedMarkers = @(
                '[BOOT] VeridianOS Bootloader',
                '[KERN] VeridianOS boot',
                '[KERN] BootInfo validated',
                '[KERN] Memory management initialized',
                '[PCI] device bdf=',
                '[D1] blk device found',
                '[PHASE4] virtio-pci transport initialized',
                '[PHASE4] broker provisioned virtio-blk',
                '[D1] broker grant complete',
                'VeridianOS Phase V: Userland Transition',
                '[KERN] Found initramfs',
                '[LOADER] Process spawned and scheduled',
                '[SCHED] Scheduler started',
                '[init] Initramfs loaded successfully at ring 3!',
                "[init] Found and spawning 'registry.elf'",
                "[init] Found and spawning 'llm_agent.elf'"
            )
        }
        default {
            Write-Det "INFRA: -GateProfile '$GateProfile' has no marker table in this harness" "Red"
            exit 2
        }
    }
}
# Aux serial signatures counted per run (flake forensics, not gate markers).
$AuxPatterns = [ordered]@{
    'registry-UNKNOWN-reply' = '[registry] Returning error status! Words: UNKNOWN'
    'registry-IPC-recv'      = '[registry] Received IPC!'
    'agent-skip-line'        = ' skipped: '
    'kernel-fault-line'      = '[FAULT]'
    'llm-interleave'         = '[INIT] agent llm_agent['
}

function Write-Det([string]$Msg, [string]$Color = "Cyan") {
    Write-Host "[CI-BOOT-DETERMINISM] $Msg" -ForegroundColor $Color
}

function Read-SharedText {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return "" }
    $fs = $null
    try {
        $fs = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open,
            [System.IO.FileAccess]::Read,
            [System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete)
        $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8)
        return $sr.ReadToEnd()
    } catch {
        return ""
    } finally {
        if ($fs) { $fs.Dispose() }
    }
}

function Get-Stats([double[]]$Values) {
    # Population stats over whatever runs observed the marker.
    if (-not $Values -or $Values.Count -eq 0) {
        return @{ n = 0; min = $null; mean = $null; max = $null; sd = $null; spread = $null }
    }
    $min = ($Values | Measure-Object -Minimum).Minimum
    $max = ($Values | Measure-Object -Maximum).Maximum
    $mean = ($Values | Measure-Object -Average).Average
    $sd = 0.0
    if ($Values.Count -gt 1) {
        $ss = 0.0
        foreach ($v in $Values) { $ss += ($v - $mean) * ($v - $mean) }
        $sd = [Math]::Sqrt($ss / $Values.Count)
    }
    return @{ n = $Values.Count; min = $min; mean = $mean; max = $max; sd = $sd; spread = ($max - $min) }
}

# -- Banner ----------------------------------------------------------------
$gitSha = ""
try { $gitSha = (& git -C $ProjectRoot rev-parse --short HEAD 2>$null).Trim() } catch { }
Write-Det "====================================================" "Magenta"
Write-Det " VeridianOS boot-determinism harness" "Magenta"
Write-Det " worktree: $ProjectRoot  (git $gitSha)"
Write-Det " runs: $Runs  smp: $Smp  scripted: $(-not $NoShell)  expected markers: $($ExpectedMarkers.Count)"
Write-Det " evidence: $RunDir"
Write-Det "====================================================" "Magenta"

$gateScript = Join-Path $ProjectRoot "tools\ci-boot-smoke.ps1"
if (-not (Test-Path -LiteralPath $gateScript -PathType Leaf)) {
    Write-Det "INFRA: gate script missing at $gateScript" "Red"
    exit 2
}

# -- Run loop ---------------------------------------------------------------
$runRecs = New-Object System.Collections.Generic.List[object]
$childBoundSec = $BuildTimeoutSec + $QemuTimeoutSec + (2 * $LockTimeoutSec) + 180

if ($ParseOnly) {
    # Rebuild $runRecs from whatever runNN directories already exist under
    # $RunDir (post-hoc re-analysis; verdict/exitcode from the sentinels).
    $dirs = Get-ChildItem -LiteralPath $RunDir -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^run\d+$' } | Sort-Object Name
    if (-not $dirs -or $dirs.Count -eq 0) {
        Write-Det "INFRA: -ParseOnly but no runNN dirs under $RunDir" "Red"
        exit 2
    }
    foreach ($d in $dirs) {
        $exitFile  = Join-Path $d.FullName "run.exitcode"
        $runOut    = Join-Path $d.FullName "run.stdout.txt"
        $serialLog = Join-Path $d.FullName "boot-smoke.serial.log"
        if ($GateProfile) {
            $rowSubDir = Join-Path $d.FullName ("profile-" + $GateProfile)
            $serialLog = Join-Path $rowSubDir "boot-smoke.serial.log"
            $runOut    = Join-Path $rowSubDir "row.stdout.txt"
        }
        $exitCode = $null
        if (Test-Path -LiteralPath $exitFile -PathType Leaf) {
            try { $exitCode = [int](Get-Content -LiteralPath $exitFile -Raw).Trim() } catch { $exitCode = $null }
        }
        $transcript = Read-SharedText $runOut
        $detail = "(parse-only: no detail line)"
        if ($transcript -match '(?m)^\[CI-BOOT-SMOKE\] detail: (.+)$') { $detail = $Matches[1].Trim() }
        $wall = 0.0
        if ($transcript -match 'total incl\. lock waits ([0-9.,]+)s') {
            $wall = [double]($Matches[1] -replace ',', '.')
        }
        $runRecs.Add([pscustomobject]@{
            Run        = [int]($d.Name -replace 'run', '')
            Name       = $d.Name
            Dir        = $d.FullName
            ExitCode   = $exitCode
            Verdict    = $(if ($exitCode -eq 0) { "PASS" } elseif ($null -eq $exitCode) { "INFRA" } else { "FAIL" })
            Detail     = $detail
            WallSec    = $wall
            Transcript = $runOut
            SerialLog  = $serialLog
        })
    }
    $Runs = $runRecs.Count
    Write-Det "parse-only: re-analyzing $Runs existing run dir(s) under $RunDir" "Yellow"
}

for ($i = 1; $i -le $Runs -and -not $ParseOnly; $i++) {
    $name = "run{0:d2}" -f $i
    $runLogDir = Join-Path $RunDir $name
    New-Item -ItemType Directory -Path $runLogDir -Force | Out-Null
    $exitFile  = Join-Path $runLogDir "run.exitcode"
    $runOut    = Join-Path $runLogDir "run.stdout.txt"
    $runErr    = Join-Path $runLogDir "run.stderr.txt"
    # In -GateProfile mode the row's own logs land one level deeper under
    # profile-<name>\ (serial + the child gate transcript row.stdout.txt).
    $serialLog = Join-Path $runLogDir "boot-smoke.serial.log"
    $transcriptPath = $runOut
    if ($GateProfile) {
        $rowSubDir = Join-Path $runLogDir ("profile-" + $GateProfile)
        $serialLog = Join-Path $rowSubDir "boot-smoke.serial.log"
        $transcriptPath = Join-Path $rowSubDir "row.stdout.txt"
    }
    Remove-Item -LiteralPath $exitFile, $runOut, $runErr -Force -ErrorAction SilentlyContinue

    $skipThis = $SkipBuild -or ($i -gt 1)
    $cmd = "& '" + ($gateScript -replace "'", "''") + "'" +
        " -BuildMode 'debug' -BuildTimeoutSec $BuildTimeoutSec" +
        " -QemuTimeoutSec $QemuTimeoutSec -LockTimeoutSec $LockTimeoutSec" +
        " -LockStaleSec $LockStaleSec -LogDir '" + ($runLogDir -replace "'", "''") + "'" +
        " -Smp $Smp"
    if ($GateProfile)    { $cmd += " -Profile '$GateProfile'" }
    if (-not $NoShell) { $cmd += " -ScriptedShell" }
    if ($skipThis)     { $cmd += " -SkipBuild" }
    $cmd += "; Set-Content -LiteralPath '" + ($exitFile -replace "'", "''") + "' -Value `$LASTEXITCODE"

    Write-Det "----------------------------------------------------" "Magenta"
    Write-Det ("RUN {0}/{1}  logdir={2}  build={3}" -f $i, $Runs, $runLogDir,
        $(if ($skipThis) { 'skip' } else { 'yes' })) "Magenta"
    Write-Det ("  child bound: {0}s" -f $childBoundSec) "DarkGray"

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

    # Lift the child's verdict detail out of its transcript (profile mode:
    # read the row's own gate transcript for the detail line).
    $transcript = Read-SharedText $runOut
    if ($GateProfile) { $transcript = Read-SharedText $transcriptPath }
    if ($transcript -match '(?m)^\[CI-BOOT-SMOKE\] detail: (.+)$') {
        $detail = $Matches[1].Trim()
    }
    if ($null -ne $exitCode) {
        $verdict = $(if ($exitCode -eq 0) { "PASS" } else { "FAIL" })
    }
    Write-Det ("RUN {0} verdict: {1} exit={2}  wall={3:N1}s  {4}" -f
        $i, $verdict, $(if ($null -eq $exitCode) { '?' } else { $exitCode }),
        $sw.Elapsed.TotalSeconds, $detail) $(if ($exitCode -eq 0) { "Green" } else { "Red" })

    $runRecs.Add([pscustomobject]@{
        Run        = $i
        Name       = $name
        Dir        = $runLogDir
        ExitCode   = $exitCode
        Verdict    = $verdict
        Detail     = $detail
        WallSec    = [Math]::Round($sw.Elapsed.TotalSeconds, 1)
        Transcript = $transcriptPath
        SerialLog  = $serialLog
    })
}

# -- Per-run parsing ---------------------------------------------------------
# Transcript gives gate-observed marker times ("marker k/N @T.Ts: <text>")
# and shell-step times; the serial log gives byte offset / line index /
# containing-line context per expected marker.

$markerData = @{}   # marker text -> @{ times=@(); offsets=@(); lines=@(); contexts=@(); runs=@() }
foreach ($m in $ExpectedMarkers) {
    $markerData[$m] = @{ times = @(); offsets = @(); lines = @(); contexts = @(); runs = @() }
}
$shellStepsSeenMax = 0
$gateMarkerCount = 0   # authoritative N from transcripts (drift check)
$inversions = New-Object System.Collections.Generic.List[string]
$runMetrics = New-Object System.Collections.Generic.List[object]

foreach ($r in $runRecs) {
    $transcript = Read-SharedText $r.Transcript
    $serial = Read-SharedText $r.SerialLog

    # transcript markers: "[CI-BOOT-SMOKE] marker k/N @T.Ts: <marker>"
    # NOTE: the gate prints {0:N1} under the host locale - on this machine
    # decimals come out as '8,0s', so accept ',' and normalise to '.'.
    $tMarkers = @{}
    foreach ($mm in [regex]::Matches($transcript, '(?m)marker (\d+)/(\d+) @([0-9.,]+)s: (.+?)\s*$')) {
        $gateMarkerCount = [Math]::Max($gateMarkerCount, [int]$mm.Groups[2].Value)
        $tMarkers[$mm.Groups[4].Value] = [double]($mm.Groups[3].Value -replace ',', '.')
    }
    $tShell = 0
    foreach ($mm in [regex]::Matches($transcript, '(?m)shell (\d+)/(\d+) @([0-9.,]+)s:')) {
        $tShell = [Math]::Max($tShell, [int]$mm.Groups[1].Value)
    }
    $shellStepsSeenMax = [Math]::Max($shellStepsSeenMax, $tShell)

    # serial-side positions for each expected marker
    $serialLines = $null
    $posList = New-Object System.Collections.Generic.List[object]
    foreach ($m in $ExpectedMarkers) {
        $off = -1
        if ($serial.Length -gt 0) {
            $off = $serial.IndexOf($m, [System.StringComparison]::Ordinal)
        }
        $lineIdx = -1; $ctx = ""
        if ($off -ge 0) {
            if ($null -eq $serialLines) { $serialLines = $serial -split "`r?`n" }
            # line index via cumulative scan (serial logs are ~10^3 lines)
            for ($li = 0; $li -lt $serialLines.Count; $li++) {
                if ($serialLines[$li].Contains($m)) { $lineIdx = $li + 1; $ctx = $serialLines[$li].Trim(); break }
            }
            if ($ctx.Length -gt 160) { $ctx = $ctx.Substring(0, 160) }
            $markerData[$m].offsets += $off
            $markerData[$m].lines += $lineIdx
            $markerData[$m].contexts += $ctx
            $markerData[$m].runs += $r.Run
            if ($tMarkers.ContainsKey($m)) { $markerData[$m].times += $tMarkers[$m] }
        }
        $posList.Add([pscustomobject]@{ Marker = $m; Offset = $off })
    }

    # ordering: sort found markers by byte offset; compare to expected order
    $ordered = $posList | Where-Object { $_.Offset -ge 0 } | Sort-Object -Property Offset
    $prevIdx = -1
    foreach ($p in $ordered) {
        $expIdx = [array]::IndexOf($ExpectedMarkers, $p.Marker)
        if ($expIdx -lt $prevIdx) {
            $prevExp = $ExpectedMarkers[$prevIdx]
            $inversions.Add(("run{0}: '{1}' (expected #{2}) appears before '{3}' (expected #{4})" -f
                $r.Run, $p.Marker, ($expIdx + 1), $prevExp, ($prevIdx + 1)))
        }
        if ($expIdx -gt $prevIdx) { $prevIdx = $expIdx }
    }

    # aux counts
    $aux = [ordered]@{}
    foreach ($k in $AuxPatterns.Keys) {
        $aux[$k] = ([regex]::Matches($serial, [regex]::Escape($AuxPatterns[$k]))).Count
    }
    $aux['serial-bytes'] = $serial.Length
    $aux['serial-lines'] = ([regex]::Matches($serial, "`n")).Count

    $runMetrics.Add([pscustomobject]@{
        Run            = $r.Run
        Verdict        = $r.Verdict
        ExitCode       = $r.ExitCode
        MarkersFound   = @($posList | Where-Object { $_.Offset -ge 0 }).Count
        ShellSteps     = $tShell
        WallSec        = $r.WallSec
        Detail         = $r.Detail
        Aux            = $aux
    })
}

if ($gateMarkerCount -gt 0 -and $gateMarkerCount -ne $ExpectedMarkers.Count) {
    Write-Det ("DRIFT: transcript enumerated {0} gate markers vs embedded table {1} - " +
        "update this script's `$ExpectedMarkers to match ci-boot-smoke.ps1" -f
        $gateMarkerCount, $ExpectedMarkers.Count) "Yellow"
}

# -- Per-marker stats + flake classification ---------------------------------
$markerRows = New-Object System.Collections.Generic.List[object]
$flaky = New-Object System.Collections.Generic.List[string]
foreach ($m in $ExpectedMarkers) {
    $d = $markerData[$m]
    $ts = Get-Stats ([double[]]$d.times)
    $presentRuns = $d.runs.Count
    $flags = New-Object System.Collections.Generic.List[string]
    if ($presentRuns -lt $Runs) { $flags.Add("MISSING in $($Runs - $presentRuns)/$Runs runs") }
    if ($d.offsets.Count -gt 0) {
        $oMin = ($d.offsets | Measure-Object -Minimum).Minimum
        $oMax = ($d.offsets | Measure-Object -Maximum).Maximum
        $lMin = ($d.lines | Measure-Object -Minimum).Minimum
        $lMax = ($d.lines | Measure-Object -Maximum).Maximum
    } else { $oMin = $oMax = $lMin = $lMax = -1 }
    $distinctCtx = @($d.contexts | Sort-Object -Unique)
    if ($distinctCtx.Count -gt 1) { $flags.Add("CONTEXT-VARIANT x$($distinctCtx.Count)") }
    if ($ts.n -gt 1 -and $ts.min -gt 0 -and ($ts.max / [Math]::Max($ts.min, 0.001)) -gt 3.0) {
        $flags.Add(("TIME-SPIKE x{0:N1}" -f ($ts.max / [Math]::Max($ts.min, 0.001))))
    }
    # reorder participation
    foreach ($inv in $inversions) { if ($inv.Contains($m)) { $flags.Add("REORDERED"); break } }
    if ($flags.Count -gt 0) { $flaky.Add($m) }
    $markerRows.Add([pscustomobject]@{
        Marker   = $m
        Present  = "$presentRuns/$Runs"
        TMin     = $ts.min; TMean = $ts.mean; TMax = $ts.max; TSd = $ts.sd
        OffMin   = $oMin; OffMax = $oMax
        LineMin  = $lMin; LineMax = $lMax
        CtxCount = $distinctCtx.Count
        Flags    = ($flags -join '; ')
    })
}

$passRuns = @($runRecs | Where-Object { $_.ExitCode -eq 0 }).Count
$overall = "DETERMINISTIC"
$exitCodeFinal = 0
if ($passRuns -lt $Runs -or $flaky.Count -gt 0 -or $inversions.Count -gt 0) {
    $overall = "FLAKY"
    $exitCodeFinal = 1
}
if ($passRuns -eq 0) {
    # Every child died on infra - measurement unusable.
    $usable = @($runRecs | Where-Object { $_.SerialLog -and (Test-Path -LiteralPath $_.SerialLog -PathType Leaf) }).Count
    if ($usable -eq 0) { $overall = "INFRA"; $exitCodeFinal = 2 }
}

# -- Report -------------------------------------------------------------------
$reportPath = Join-Path $RunDir "determinism-report.md"
$jsonPath   = Join-Path $RunDir "determinism-summary.json"
$nl = "`r`n"
$rep = New-Object System.Text.StringBuilder
[void]$rep.Append("# Lane-06 boot-determinism report$nl$nl")
[void]$rep.Append("- generated: " + (Get-Date -Format "yyyy-MM-dd HH:mm:ss zzz") + "$nl")
[void]$rep.Append("- worktree: $ProjectRoot  git: $gitSha$nl")
[void]$rep.Append("- runs: $Runs  smp: $Smp  scripted: $(-not $NoShell)  qemu bound/run: ${QemuTimeoutSec}s$nl")
[void]$rep.Append("- verdict: **$overall**  (pass runs $passRuns/$Runs, flaky markers $($flaky.Count), inversions $($inversions.Count))$nl$nl")

[void]$rep.Append("## Runs$nl$nl")
[void]$rep.Append("| Run | Verdict | Exit | Markers | Shell steps | Wall s | registry UNKNOWN | serial KB | Detail |$nl")
[void]$rep.Append("|-----|---------|------|---------|-------------|--------|------------------|-----------|--------|$nl")
foreach ($rm in $runMetrics) {
    [void]$rep.Append(("| {0} | {1} | {2} | {3}/{4} | {5} | {6:N1} | {7} | {8:N0} | {9} |$nl" -f
        $rm.Run, $rm.Verdict, $rm.ExitCode, $rm.MarkersFound, $ExpectedMarkers.Count,
        $rm.ShellSteps, $rm.WallSec, $rm.Aux['registry-UNKNOWN-reply'],
        ($rm.Aux['serial-bytes'] / 1024.0), ($rm.Detail -replace '\|', '/')))
}

[void]$rep.Append("$nl## Per-marker determinism (times = gate-observed seconds since QEMU launch)$nl$nl")
[void]$rep.Append("| # | Marker | Present | t min | t mean | t max | t sd | byte off min-max | line min-max | ctx | Flags |$nl")
[void]$rep.Append("|---|--------|---------|-------|--------|-------|------|------------------|--------------|-----|-------|$nl")
for ($k = 0; $k -lt $ExpectedMarkers.Count; $k++) {
    $row = $markerRows[$k]
    $fmt = { param($v) if ($null -eq $v) { '-' } else { '{0:N1}' -f $v } }
    [void]$rep.Append(("| {0} | ``{1}`` | {2} | {3} | {4} | {5} | {6} | {7}-{8} | {9}-{10} | {11} | {12} |$nl" -f
        ($k + 1), $row.Marker, $row.Present,
        (& $fmt $row.TMin), (& $fmt $row.TMean), (& $fmt $row.TMax), (& $fmt $row.TSd),
        $row.OffMin, $row.OffMax, $row.LineMin, $row.LineMax, $row.CtxCount,
        $(if ($row.Flags) { $row.Flags } else { 'stable' })))
}

[void]$rep.Append("$nl## Ordering$nl$nl")
if ($inversions.Count -eq 0) {
    [void]$rep.Append("No ordering inversions: every observed marker sequence respects the expected chain order in all runs.$nl")
} else {
    foreach ($inv in $inversions) { [void]$rep.Append("- $inv$nl") }
}

[void]$rep.Append("$nl## Aux flake signatures (per run)$nl$nl")
$auxKeys = @($AuxPatterns.Keys) + @('serial-lines')
[void]$rep.Append("| Run | " + ($auxKeys -join ' | ') + " |$nl")
[void]$rep.Append("|-----|" + (('---|' * $auxKeys.Count)) + "$nl")
foreach ($rm in $runMetrics) {
    $cells = foreach ($k in $auxKeys) { "" + $rm.Aux[$k] }
    [void]$rep.Append("| " + $rm.Run + " | " + ($cells -join ' | ') + " |$nl")
}

[void]$rep.Append("$nl## Flaky markers$nl$nl")
if ($flaky.Count -eq 0) {
    [void]$rep.Append("None - all $($ExpectedMarkers.Count) markers present and stably ordered in all $Runs runs.$nl")
} else {
    foreach ($f in $flaky) {
        $row = $markerRows[[array]::IndexOf($ExpectedMarkers, $f)]
        [void]$rep.Append("- ``$f`` - present $($row.Present), flags: $($row.Flags)$nl")
        $d = $markerData[$f]
        $distinctCtx = @($d.contexts | Sort-Object -Unique)
        if ($distinctCtx.Count -gt 1) {
            foreach ($c in $distinctCtx) { [void]$rep.Append("    - ctx: ``$c``$nl") }
        }
    }
}
[void]$rep.Append("$nl## Artifacts$nl$nl")
[void]$rep.Append("- per-run gate logs: ``$RunDir\runNN\`` (boot-smoke.serial.log, run.stdout.txt, boot-smoke.commands.txt)$nl")
[void]$rep.Append("- machine-readable: ``$jsonPath``$nl")

[System.IO.File]::WriteAllText($reportPath, $rep.ToString())

$json = [pscustomobject]@{
    generated  = (Get-Date -Format "o")
    gitSha     = $gitSha
    runs       = $Runs
    smp        = $Smp
    scripted   = (-not $NoShell)
    verdict    = $overall
    runMetrics = $runMetrics
    markers    = $markerRows
    inversions = $inversions
}
$json | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $jsonPath -Encoding UTF8

# -- Console summary ----------------------------------------------------------
Write-Det "====================================================" "Magenta"
Write-Det "RESULT: $overall  (pass $passRuns/$Runs, flaky markers $($flaky.Count), inversions $($inversions.Count))" `
    $(if ($exitCodeFinal -eq 0) { "Green" } else { "Red" })
foreach ($rm in $runMetrics) {
    Write-Det ("  run{0}: {1} exit={2} markers={3}/{4} shell={5} UNKNOWN-storm={6} wall={7:N1}s" -f
        $rm.Run, $rm.Verdict, $rm.ExitCode, $rm.MarkersFound, $ExpectedMarkers.Count,
        $rm.ShellSteps, $rm.Aux['registry-UNKNOWN-reply'], $rm.WallSec) `
        $(if ($rm.ExitCode -eq 0) { "Green" } else { "Red" })
}
foreach ($row in $markerRows) {
    if ($row.Flags) {
        Write-Det ("  FLAKY: {0}  present {1}  {2}" -f $row.Marker, $row.Present, $row.Flags) "Yellow"
    }
}
Write-Det "report: $reportPath"
Write-Det "json:   $jsonPath"
Write-Det "====================================================" "Magenta"
exit $exitCodeFinal
