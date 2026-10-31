<<<<<<< HEAD
# VeridianOS - Pre-Merge Gate (Lane 18 / ci-repro)
#
# ONE bar that every integration/native-alpha merge must clear BEFORE the
# merge commit lands (see kernel/docs/phase7/GATE-DEFINITIONS.md). Composes
# the existing lane gates, in order:
#
#   1. repro-check.ps1 -FailOnDiff          build reproducibility (hard gate)
#      -RemapPathPrefix <canonical>         canonical-roots build so ELFs are
#                                          bit-identical across checkout paths
#                                          AND machine-local sysroot/cargo
#                                          prefixes (create-disk.ps1)
#      -CrossPathRoot <sibling>            when a sibling checkout at the same
#                                          HEAD exists (auto-detected: l18x-*
#                                          dirs next to this worktree, or an
#                                          explicit -CrossPathRoot), run 2
#                                          builds THERE => true cross-path
#                                          identity, not just same-path
#                                          determinism. -NoCrossPath forces
#                                          the two-runs-same-tree mode.
#   2. ci-boot-smoke.ps1 -Profile <rows>    headless QEMU boot smoke. Default
#                                          rows: default,storage. Row notes:
#                                          - storage-d2 is DELIBERATELY not in
#                                            the default bar: the ring-3
#                                            vfs_server/virtio_blk_driver chain
#                                            is red on known kernel-side issues
#                                            (verified lane18 @ e80ab12: both
#                                            drivers 'skipped: registry lookup
#                                            timed out' at spawn; deeper still,
#                                            '[D3] client read' = vfs-read-chunk
#                                            per apex E2E-REPORT.md /
#                                            virtio-blk main.rs:950). To run it
#                                            anyway:
#                                            -BootProfile default,storage,storage-d2
#                                            -ExpectedFailRows storage-d2
#                                            -> reports xfail, does not gate.
#                                          - linux-guest-96m needs an SVM
#                                            accelerator (WSL2 KVM); Windows
#                                            TCG fails closed - keep it off
#                                            the merge bar.
#                                          Boot=skipped when qemu-system-x86_64
#                                          is not discoverable on this host.
#   3. cargo check feature matrix (opt-in, -CargoCheck): one
#      'cargo check -p veridian-kernel --features <f>' per -CheckFeatures row
#      ('default' = no --features). Check rows are codegen-free, so they run
#      outside the lane build mutex per LANES.md. Default rows mirror the boot
#      matrix's kernel feature sets: default + storage-d1.
#
# Legs run as bounded child powershell processes; the children acquire the
# shared lane mutexes themselves (veridian-wt\.lck-build / .lck-qemu,
# mkdir-lock discipline per LANES.md). This script takes no lock of its own.
#
# Machine-readable verdict contract (stable for CI):
#   - exactly one line per invocation:
#       MERGE-GATE <PASS|FAIL> repro=<status> boot=<status|skipped> check=<status|skipped> [repro_mode=<samepath|crosspath>]
#   - one line per leg row, before the verdict:
#       MERGE-GATE-ROW leg=<repro|boot|check> row=<name> verdict=<pass|fail|skipped|xfail|xpass> exit=<n> detail="<text>"
#   - the child's REPRO-VERDICT line is re-emitted verbatim so existing
#     consumers keep their parse target.
#   verdict=xfail = row listed in -ExpectedFailRows and failed (known-bug
#   tolerance, still reported); xpass = expected-fail row that PASSED
#   (suspicious: flag it, but it does not fail the gate).
#
#   repro=<REPRODUCIBLE|NONDETERMINISTIC|ERROR|INFRA>
#       status lifted verbatim from the child's REPRO-VERDICT line;
#       INFRA = the repro child died without producing a verdict.
#   boot=<pass|fail|skipped>
#       pass = every requested row passed or is expected-fail; fail otherwise;
#       skipped = no QEMU on this host or -SkipBoot given.
#   check=<pass|fail|skipped>
#
# Exit codes (distinct classes, mirroring the child-gate convention):
#   0  PASS         repro=REPRODUCIBLE, boot in {pass, skipped}, check != fail
#   1  GATE FAIL    repro=NONDETERMINISTIC, or boot=fail (BOOT_FAIL /
#                   FATAL_MARKER / unreached rows), or check=fail
#   2  INFRA        repro=ERROR (pipeline/tool failure, child exit 2),
#                   repro child INFRA, boot leg LOCK_TIMEOUT (exit 2), or
#                   check leg INFRA (cargo missing/child died)
#
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-merge-gate.ps1
#   powershell -File tools\ci-merge-gate.ps1 -SkipBoot
#   powershell -File tools\ci-merge-gate.ps1 -BootProfile default
#   powershell -File tools\ci-merge-gate.ps1 -BootProfile default,storage,storage-d2 -ExpectedFailRows storage-d2
#   powershell -File tools\ci-merge-gate.ps1 -CrossPathRoot C:\...\l18x-verify
#   powershell -File tools\ci-merge-gate.ps1 -CargoCheck -CheckFeatures default,storage-d1
#   powershell -File tools\ci-merge-gate.ps1 -RemapPathPrefix ""   # native paths
#
param(
    [string]$BuildMode = "debug",
    [string]$RemapPathPrefix = "veridian",   # canonical release-mode roots
    [string]$BootProfile = "default,storage",# ci-boot-smoke -Profile rows
    [string[]]$ExpectedFailRows = @(),       # rows whose fail -> xfail (known bugs)
    [switch]$SkipBoot,                       # force boot=skipped
    [string]$CrossPathRoot = "",             # explicit sibling checkout for repro run 2
    [switch]$NoCrossPath,                    # force same-path even if a sibling exists
    [switch]$CargoCheck,                     # enable leg 3: cargo check feature matrix
    [string]$CheckFeatures = "default,storage-d1", # 'default' = no --features
    [string]$BuildMutexDir = "",             # default: <LaneRoot>\.lck-build
    [int]$ReproTimeoutSec = 3600,            # parent-side cap on the repro leg
    [int]$BootTimeoutSec = 3600,             # parent-side cap on the boot leg
    [int]$CheckTimeoutSec = 1800,            # per-row cap on the check leg
    [string]$LogDir = ""                     # default: <repo>\target\ci\merge-gate
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$LaneRoot = Split-Path -Parent $ProjectRoot

if (-not $LogDir) { $LogDir = Join-Path $ProjectRoot "target\ci\merge-gate" }
New-Item -ItemType Directory -Path $LogDir -Force | Out-Null
if (-not $BuildMutexDir) { $BuildMutexDir = Join-Path $LaneRoot ".lck-build" }

function Write-Gate([string]$Msg, [string]$Color = "Cyan") {
    Write-Host "[MERGE-GATE] $Msg" -ForegroundColor $Color
}

$reproStatus = "INFRA"
$reproMode = "samepath"
$bootStatus = "skipped"
$bootDetail = ""
$checkStatus = "skipped"
$exitCode = 2   # INFRA until a full verdict exists
$rowLines = New-Object System.Collections.Generic.List[string]  # MERGE-GATE-ROW lines, emitted before the verdict

function Add-RowLine([string]$Leg, [string]$Row, [string]$Verdict, [string]$ExitText, [string]$Detail) {
    $d = if ($Detail) { ($Detail -replace '"', "'") } else { "" }
    $rowLines.Add(("MERGE-GATE-ROW leg={0} row={1} verdict={2} exit={3} detail=""{4}""" -f `
        $Leg, $Row, $Verdict, $ExitText, $d))
}

# -- Child runner -----------------------------------------------------------
# powershell.exe -Command + exitcode-sentinel pattern (PS5.1 Start-Process
# -PassThru reports an empty .ExitCode on this host; the child writes
# $LASTEXITCODE itself). Returns @{ Exit=<int?>; TimedOut=<bool>; Out=<file> }.
function Invoke-GateChild {
    param([string]$Cmd, [string]$Dir, [int]$BoundSec, [string]$Tag)
    New-Item -ItemType Directory -Path $Dir -Force | Out-Null
    $exitFile = Join-Path $Dir "$Tag.exitcode"
    $outFile  = Join-Path $Dir "$Tag.stdout.txt"
    $errFile  = Join-Path $Dir "$Tag.stderr.txt"
    Remove-Item -LiteralPath $exitFile, $outFile, $errFile -Force -ErrorAction SilentlyContinue
    $fullCmd = $Cmd + "; Set-Content -LiteralPath '" + ($exitFile -replace "'", "''") +
        "' -Value `$LASTEXITCODE"
    Write-Gate ("child[{0}]: {1}" -f $Tag, $fullCmd) "DarkGray"
    $proc = Start-Process -FilePath "powershell.exe" `
        -ArgumentList @("-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", $fullCmd) `
        -WorkingDirectory $ProjectRoot `
        -RedirectStandardOutput $outFile `
        -RedirectStandardError $errFile `
        -PassThru -NoNewWindow
    $finished = $proc.WaitForExit($BoundSec * 1000)
    if (-not $finished) {
        & taskkill.exe /F /T /PID $proc.Id 2>&1 | Out-Null
        return @{ Exit = $null; TimedOut = $true; Out = $outFile }
    }
    $code = $null
    if (Test-Path -LiteralPath $exitFile -PathType Leaf) {
        try { $code = [int](Get-Content -LiteralPath $exitFile -Raw).Trim() } catch { $code = $null }
    }
    return @{ Exit = $code; TimedOut = $false; Out = $outFile }
}

# -- Sibling checkout discovery ----------------------------------------------
# A sibling qualifies when it is a separate worktree dir next to this one
# (never inside it - ancestor .cargo\config.toml concatenation breaks the
# kernel link), contains a VeridianOS checkout, and sits at the same HEAD.
# Only l18x-* names are auto-picked: laneNN dirs are other lanes' live
# worktrees and must never be built into.
function Find-CrossPathSibling {
    $self = (Resolve-Path -LiteralPath $ProjectRoot).Path
    try { $selfHead = (& git -C $ProjectRoot rev-parse HEAD 2>$null) } catch { $selfHead = $null }
    if (-not $selfHead) { return $null }
    $cands = Get-ChildItem -LiteralPath $LaneRoot -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like 'l18x-*' }
    foreach ($d in ($cands | Sort-Object Name)) {
        $root = $d.FullName
        if ($root -eq $self) { continue }
        if (-not (Test-Path -LiteralPath (Join-Path $root "tools\create-disk.ps1") -PathType Leaf)) { continue }
        $head = (& git -C $root rev-parse HEAD 2>$null)
        if ($head -eq $selfHead) { return $root }
        Write-Gate ("cross-path: skipping {0} (HEAD {1} != {2})" -f $root, $head, $selfHead) "DarkGray"
    }
    return $null
}

try {
    Write-Gate "====================================================" "Magenta"
    Write-Gate " VeridianOS pre-merge gate (repro + boot smoke)"
    Write-Gate " worktree: $ProjectRoot"
    Write-Gate " logs:     $LogDir"
    Write-Gate "====================================================" "Magenta"

    $reproScript = Join-Path $ProjectRoot "tools\repro-check.ps1"
    $bootScript  = Join-Path $ProjectRoot "tools\ci-boot-smoke.ps1"
    foreach ($s in @($reproScript, $bootScript)) {
        if (-not (Test-Path -LiteralPath $s -PathType Leaf)) {
            Write-Gate "INFRA: required gate script missing: $s" "Red"
            Write-Gate "MERGE-GATE FAIL repro=$reproStatus boot=$bootStatus check=$checkStatus" "Red"
            exit 2
        }
    }

    # -- Leg 1: build reproducibility (hard gate) --------------------------
    $crossRoot = $null
    if ($CrossPathRoot -ne "") {
        $crossRoot = $CrossPathRoot   # explicit: repro-check validates it
    } elseif (-not $NoCrossPath) {
        $crossRoot = Find-CrossPathSibling
    }
    if ($crossRoot) { $reproMode = "crosspath" }
    Write-Gate "---- leg 1/3: repro-check -FailOnDiff (mode=$reproMode) --------" "Magenta"
    if ($crossRoot) { Write-Gate "cross-path sibling: $crossRoot" "Cyan" }

    $reproCmd = "& '" + ($reproScript -replace "'", "''") + "'" +
        " -BuildMode '" + ($BuildMode -replace "'", "''") + "'" +
        " -FailOnDiff -BuildMutexDir '" + ($BuildMutexDir -replace "'", "''") + "'"
    if ($RemapPathPrefix -ne "") {
        $reproCmd += " -RemapPathPrefix '" + ($RemapPathPrefix -replace "'", "''") + "'"
    }
    if ($crossRoot) {
        $reproCmd += " -CrossPathRoot '" + ($crossRoot -replace "'", "''") + "'"
    }
    $r = Invoke-GateChild -Cmd $reproCmd -Dir $LogDir -BoundSec $ReproTimeoutSec -Tag "repro"
    $transcript = ""
    if ($r.Out -and (Test-Path -LiteralPath $r.Out -PathType Leaf)) {
        $transcript = Get-Content -LiteralPath $r.Out -Raw -ErrorAction SilentlyContinue
    }
    # Lift the single REPRO-VERDICT line verbatim (consumers parse it) and
    # re-emit so a merge pipeline sees both stable lines in one transcript.
    $verdictLine = $null
    if ($transcript) {
        $verdictLine = ($transcript -split "`r?`n" | Where-Object { $_ -match '^REPRO-VERDICT ' } | Select-Object -Last 1)
    }
    if ($verdictLine) {
        Write-Gate ("repro child: " + $verdictLine) "Yellow"
        if ($verdictLine -match 'status=([A-Z]+)') { $reproStatus = $Matches[1] }
    } elseif ($r.TimedOut) {
        Write-Gate "repro child: exceeded bound ${ReproTimeoutSec}s (transcript: $($r.Out))" "Red"
    } else {
        Write-Gate "repro child: no REPRO-VERDICT line (exit=$($r.Exit); transcript: $($r.Out))" "Red"
    }
    $reproRowVerdict = switch ($reproStatus) { "REPRODUCIBLE" { "pass" } "NONDETERMINISTIC" { "fail" } default { "fail" } }
    Add-RowLine -Leg "repro" -Row "build-$reproMode" -Verdict $reproRowVerdict `
        -ExitText $(if ($null -eq $r.Exit) { 'none' } else { "$($r.Exit)" }) `
        -Detail $(if ($verdictLine) { $verdictLine -replace '^REPRO-VERDICT ', '' } elseif ($r.TimedOut) { "timeout ${ReproTimeoutSec}s" } else { "no verdict line" })
    Write-Gate ("leg 1 result: repro={0} mode={1} exit={2}" -f $reproStatus, $reproMode, $(if ($null -eq $r.Exit) { 'none' } else { $r.Exit })) `
        $(if ($reproStatus -eq "REPRODUCIBLE") { "Green" } else { "Red" })

    # -- Leg 2: QEMU boot smoke (optional on this host) ---------------------
    $expectedFail = @{}
    foreach ($n in $ExpectedFailRows) { $expectedFail[$n.Trim().ToLowerInvariant()] = $true }

    $qemuExe = $null
    if ($SkipBoot) {
        $bootDetail = "-SkipBoot"
        Write-Gate "---- leg 2/3: boot smoke SKIPPED (-SkipBoot) -----------------" "DarkYellow"
    } else {
        $qemuExe = (Get-Command qemu-system-x86_64 -ErrorAction SilentlyContinue).Source
        if (-not $qemuExe) {
            foreach ($p in @(
                "C:\Program Files\qemu\qemu-system-x86_64.exe",
                "C:\Program Files (x86)\qemu\qemu-system-x86_64.exe",
                "$env:USERPROFILE\scoop\apps\qemu\current\qemu-system-x86_64.exe")) {
                if (Test-Path -LiteralPath $p) { $qemuExe = $p; break }
            }
        }
        if (-not $qemuExe) {
            $bootDetail = "qemu-system-x86_64 not found on host"
            Write-Gate "---- leg 2/3: boot smoke SKIPPED (no QEMU on this host) ------" "DarkYellow"
        } else {
            Write-Gate "---- leg 2/3: ci-boot-smoke -Profile $BootProfile ---------------" "Magenta"
            Write-Gate "QEMU: $qemuExe"
            if ($ExpectedFailRows.Count -gt 0) {
                Write-Gate ("expected-fail rows: [{0}] (fail -> xfail, pass -> xpass)" -f ($ExpectedFailRows -join ', ')) "DarkYellow"
            }
            $bootCmd = "& '" + ($bootScript -replace "'", "''") + "'" +
                " -BuildMode '" + ($BuildMode -replace "'", "''") + "'" +
                " -Profile '" + ($BootProfile -replace "'", "''") + "'" +
                " -LogDir '" + ((Join-Path $LogDir "boot") -replace "'", "''") + "'"
            $b = Invoke-GateChild -Cmd $bootCmd -Dir $LogDir -BoundSec $BootTimeoutSec -Tag "boot"
            $bootTranscript = ""
            if ($b.Out -and (Test-Path -LiteralPath $b.Out -PathType Leaf)) {
                $bootTranscript = Get-Content -LiteralPath $b.Out -Raw -ErrorAction SilentlyContinue
            }
            # Per-row results out of the child's matrix transcript:
            #   [CI-BOOT-SMOKE] ROW '<name>' verdict: PASS|FAIL exit=<n>  <reason>
            $requested = @($BootProfile -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
            $rowResults = @{}
            if ($bootTranscript) {
                foreach ($l in ($bootTranscript -split "`r?`n")) {
                    if ($l -match "ROW '([^']+)' verdict: (PASS|FAIL) exit=(\d+)\s*(.*)$") {
                        $rowResults[$Matches[1].ToLowerInvariant()] = @{
                            Verdict = $Matches[2]; Exit = [int]$Matches[3]; Reason = ($Matches[4] -replace '^\s+', '') }
                    }
                }
            }
            if ($b.TimedOut) {
                $bootStatus = "fail"
                $bootDetail = "exceeded bound ${BootTimeoutSec}s"
                foreach ($n in $requested) { Add-RowLine -Leg "boot" -Row $n -Verdict "skipped" -ExitText "none" -Detail "child bound exceeded" }
            } elseif ($rowResults.Count -eq 0) {
                $bootStatus = "fail"
                $bootDetail = "no row results in child transcript (exit $(if ($null -eq $b.Exit) { 'none' } else { $b.Exit }))"
                foreach ($n in $requested) { Add-RowLine -Leg "boot" -Row $n -Verdict "skipped" -ExitText "none" -Detail "row not reached" }
            } else {
                # Recompute the row verdict gate-side so expected-fail rows are
                # honestly reported as xfail instead of hiding inside a
                # worst-exit aggregate.
                $bootStatus = "pass"
                $bootDetail = ""
                foreach ($n in $requested) {
                    $key = $n.ToLowerInvariant()
                    if ($rowResults.Contains($key)) {
                        $rr = $rowResults[$key]
                        if ($rr.Exit -eq 0) {
                            if ($expectedFail.Contains($key)) {
                                Add-RowLine -Leg "boot" -Row $n -Verdict "xpass" -ExitText "0" -Detail ("expected-fail row PASSED: " + $rr.Reason)
                            } else {
                                Add-RowLine -Leg "boot" -Row $n -Verdict "pass" -ExitText "0" -Detail $rr.Reason
                            }
                        } elseif ($expectedFail.Contains($key)) {
                            Add-RowLine -Leg "boot" -Row $n -Verdict "xfail" -ExitText "$($rr.Exit)" -Detail ("expected-fail: " + $rr.Reason)
                        } else {
                            Add-RowLine -Leg "boot" -Row $n -Verdict "fail" -ExitText "$($rr.Exit)" -Detail $rr.Reason
                            $bootStatus = "fail"
                            if (-not $bootDetail) { $bootDetail = "row '$n' exit $($rr.Exit): $($rr.Reason)" }
                        }
                    } elseif ($expectedFail.Contains($key)) {
                        Add-RowLine -Leg "boot" -Row $n -Verdict "xfail" -ExitText "none" -Detail "expected-fail: row not reached"
                    } else {
                        Add-RowLine -Leg "boot" -Row $n -Verdict "skipped" -ExitText "none" -Detail "row not reached in child matrix"
                        $bootStatus = "fail"
                        if (-not $bootDetail) { $bootDetail = "row '$n' not reached" }
                    }
                }
                # A nonzero child exit with every requested row accounted-for
                # means a runner-level failure after the rows - surface it.
                if (($b.Exit -ne 0) -and ($bootStatus -eq "pass")) {
                    $bootStatus = "fail"
                    $bootDetail = "matrix child exit $(if ($null -eq $b.Exit) { 'none' } else { $b.Exit }) after all rows reported"
                }
            }
            # Surface the child's own matrix summary for triage.
            if ($b.Out -and (Test-Path -LiteralPath $b.Out -PathType Leaf)) {
                $tail = Get-Content -LiteralPath $b.Out -Tail 14 -ErrorAction SilentlyContinue
                foreach ($l in $tail) { Write-Gate ("boot child| " + $l) "DarkGray" }
            }
            Write-Gate ("leg 2 result: boot={0} ({1})" -f $bootStatus, $bootDetail) `
                $(if ($bootStatus -eq "pass") { "Green" } else { "Red" })
        }
    }
    if ($bootStatus -eq "skipped") {
        foreach ($n in @($BootProfile -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })) {
            Add-RowLine -Leg "boot" -Row $n -Verdict "skipped" -ExitText "none" -Detail $bootDetail
        }
    }

    # -- Leg 3 (opt-in): cargo check feature matrix -------------------------
    # Rows are codegen-free (LANES.md: cargo check runs without the build
    # mutex). 'default' = no --features; every other token is one cargo
    # --features value for -p veridian-kernel.
    if ($CargoCheck) {
        Write-Gate "---- leg 3/3: cargo check feature matrix [$CheckFeatures] -------" "Magenta"
        if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
            $checkStatus = "error"
            Write-Gate "check leg: cargo not on PATH -> INFRA" "Red"
        } else {
            $checkStatus = "pass"
            foreach ($f in @($CheckFeatures -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })) {
                $checkCmd = "cargo check -p veridian-kernel --target x86_64-unknown-none"
                if ($f -ne 'default') { $checkCmd += " --features '" + ($f -replace "'", "''") + "'" }
                $tag = "check-" + ($f -replace '[^A-Za-z0-9_-]', '_')
                $c = Invoke-GateChild -Cmd $checkCmd -Dir (Join-Path $LogDir "check") -BoundSec $CheckTimeoutSec -Tag $tag
                if ($c.TimedOut) {
                    Add-RowLine -Leg "check" -Row $f -Verdict "fail" -ExitText "none" -Detail "exceeded ${CheckTimeoutSec}s"
                    $checkStatus = "fail"
                } elseif ($c.Exit -eq 0) {
                    Add-RowLine -Leg "check" -Row $f -Verdict "pass" -ExitText "0" -Detail ""
                } else {
                    $checkStatus = if ($null -eq $c.Exit) { "error" } else { "fail" }
                    Add-RowLine -Leg "check" -Row $f -Verdict "fail" `
                        -ExitText $(if ($null -eq $c.Exit) { 'none' } else { "$($c.Exit)" }) `
                        -Detail "cargo check exit $(if ($null -eq $c.Exit) { 'none' } else { $c.Exit })"
                }
                Write-Gate ("check row '{0}': exit={1}" -f $f, $(if ($null -eq $c.Exit) { 'none' } else { $c.Exit })) `
                    $(if ($c.Exit -eq 0) { "Green" } else { "Red" })
            }
        }
        Write-Gate ("leg 3 result: check={0}" -f $checkStatus) $(if ($checkStatus -eq "pass") { "Green" } else { "Red" })
    }

    # -- Verdict -------------------------------------------------------------
    foreach ($l in $rowLines) { Write-Gate $l "Yellow" }
    $pass = ($reproStatus -eq "REPRODUCIBLE") -and ($bootStatus -ne "fail") -and ($checkStatus -notin @("fail", "error"))
    $verdict = if ($pass) { "PASS" } else { "FAIL" }
    if ($pass) {
        $exitCode = 0
    } elseif (($reproStatus -in @("ERROR", "INFRA")) -or ($bootStatus -eq "fail" -and $bootDetail -match 'exit 2') `
              -or ($checkStatus -eq "error")) {
        $exitCode = 2   # infra class: repro pipeline failure / lock timeout / check infra
    } else {
        $exitCode = 1   # gate verdict failed
    }
    $line = "MERGE-GATE $verdict repro=$reproStatus boot=$bootStatus check=$checkStatus repro_mode=$reproMode"
    Write-Gate "====================================================" "Magenta"
    Write-Gate $line $(if ($pass) { "Green" } else { "Red" })
    if ($bootDetail) { Write-Gate ("boot detail: " + $bootDetail) "DarkGray" }
    Write-Gate "====================================================" "Magenta"
    $summary = (Join-Path $LogDir "merge-gate.summary.txt")
    Add-Content -LiteralPath $summary `
        -Value ((Get-Date -Format "o") + "  " + $line + "  buildmode=$BuildMode remap='$RemapPathPrefix' profile='$BootProfile' xfail='$($ExpectedFailRows -join ',')'")
    foreach ($l in $rowLines) { Add-Content -LiteralPath $summary -Value ("    " + $l) }
    exit $exitCode
} catch {
    # Harness-level failure: still emit the one machine line, exit 2.
    Write-Gate "INFRA: unhandled failure: $_" "Red"
    foreach ($l in $rowLines) { Write-Gate $l "Yellow" }
    Write-Gate "MERGE-GATE FAIL repro=$reproStatus boot=$bootStatus check=$checkStatus repro_mode=$reproMode" "Red"
    exit 2
}
=======
# VeridianOS - CI Merge Gate (Lane 17 / ci-e2e)
#
# Canonical "gate before integration" preset: a thin wrapper over
# ci-boot-smoke.ps1 composite mode running the FULL sweep (-Profile all).
# Every argument is forwarded verbatim, so the full gate surface remains
# reachable:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-merge-gate.ps1
#   powershell -File tools\ci-merge-gate.ps1 -ScriptedShell
#   powershell -File tools\ci-merge-gate.ps1 -SkipBuild -QemuTimeoutSec 90
#   powershell -File tools\ci-merge-gate.ps1 -TargetRoot C:\path\to\other-worktree
#
# Rows (-Profile all): default, default-shell (scripted-shell variant),
# storage, storage-d2, linux-guest-96m, r01b. Blocking rows = default,
# default-shell — exit code = worst blocking row (0 PASS / 1 BOOT_FAIL
# / 2 LOCK_TIMEOUT / 3 FATAL_MARKER). Rows flagged Advisory in $GateProfiles
# (today: storage, storage-d2, linux-guest-96m, r01b) run and report
# honestly but never drag the exit — the known-fail mechanism for bugs
# owned by other lanes (storage/storage-d2's mid-chain kernel bugs,
# linux-guest-96m's SVM-only reachability on this TCG host, r01b's
# tip regression in the same racy null-RIP/cap-space family). Flip
# r01b back to blocking alongside storage-d2 when lane13/lane02 land.
#
# Output contract (consumed by lane18's merge gate): one
#   PROFILE <name> <PASS|FAIL> markers=<n>/<m> advisory=<0|1>
# line per row, plus 'worst row exit: <n>' / 'worst row exit incl.
# advisory: <n>' rollups, plus a structured result file at
#   <LogDir>\profile-matrix.result.json
# See kernel\docs\phase7\GATE-DEFINITIONS.md "Native Alpha CI gates".
#
# Note: -Profile is owned by this preset; do not pass it here (pick rows by
# invoking ci-boot-smoke.ps1 directly instead).

& (Join-Path $PSScriptRoot "ci-boot-smoke.ps1") -Profile all @args
exit $LASTEXITCODE
>>>>>>> lane/17-ci-e2e
