# VeridianOS - Pre-Merge Gate (Lane 18 / ci-repro)
#
# ONE bar that every integration/native-alpha merge must clear BEFORE the
# merge commit lands (see kernel/docs/phase7/GATE-DEFINITIONS.md). Composes
# the two existing lane gates, in order:
#
#   1. repro-check.ps1 -FailOnDiff          build reproducibility (hard gate)
#      -RemapPathPrefix <canonical>         canonical-roots build so ELFs are
#                                          bit-identical across checkout paths
#                                          AND machine-local sysroot/cargo
#                                          prefixes (create-disk.ps1)
#   2. ci-boot-smoke.ps1 -Profile <rows>    headless QEMU boot smoke (default
#                                          rows: default,storage) - only when
#                                          qemu-system-x86_64 is discoverable
#                                          on this host; otherwise boot=skipped
#                                          and the gate stands on repro alone.
#
# Both legs run as bounded child powershell processes; the children acquire
# the shared lane mutexes themselves (veridian-wt\.lck-build / .lck-qemu,
# mkdir-lock discipline per LANES.md). This script takes no lock of its own.
#
# Machine-readable verdict: exactly one line of the form
#   MERGE-GATE <PASS|FAIL> repro=<status> boot=<status|skipped>
# is printed on stdout for every invocation outcome and appended to the
# summary under -LogDir. The child REPRO-VERDICT line is re-emitted verbatim
# so existing consumers keep their parse target.
#
#   repro=<REPRODUCIBLE|NONDETERMINISTIC|ERROR|INFRA>
#       status lifted verbatim from the child's REPRO-VERDICT line;
#       INFRA = the repro child died without producing a verdict.
#   boot=<pass|fail|skipped>
#       pass = ci-boot-smoke exit 0; fail = nonzero exit (reason recorded);
#       skipped = no QEMU on this host or -SkipBoot given.
#
# Exit codes (distinct classes, mirroring the child-gate convention):
#   0  PASS         repro=REPRODUCIBLE and boot in {pass, skipped}
#   1  GATE FAIL    repro=NONDETERMINISTIC, or boot=fail (BOOT_FAIL /
#                   FATAL_MARKER), or repro ran to a verdict but lost
#   2  INFRA        repro=ERROR (pipeline/tool failure, child exit 2),
#                   repro child INFRA, or boot leg LOCK_TIMEOUT (exit 2)
#
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-merge-gate.ps1
#   powershell -File tools\ci-merge-gate.ps1 -SkipBoot
#   powershell -File tools\ci-merge-gate.ps1 -BootProfile default
#   powershell -File tools\ci-merge-gate.ps1 -RemapPathPrefix ""   # native paths
#
param(
    [string]$BuildMode = "debug",
    [string]$RemapPathPrefix = "veridian",   # canonical release-mode roots
    [string]$BootProfile = "default,storage",# ci-boot-smoke -Profile rows
    [switch]$SkipBoot,                       # force boot=skipped
    [string]$BuildMutexDir = "",             # default: <LaneRoot>\.lck-build
    [int]$ReproTimeoutSec = 3600,            # parent-side cap on the repro leg
    [int]$BootTimeoutSec = 3600,             # parent-side cap on the boot leg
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
$bootStatus = "skipped"
$bootDetail = ""
$exitCode = 2   # INFRA until a full verdict exists

# -- Child runner -----------------------------------------------------------
# powershell.exe -Command + exitcode-sentinel pattern (PS5.1 Start-Process
# -PassThru reports an empty .ExitCode on this host; the child writes
# $LASTEXITCODE itself). Returns @{ Exit=<int?>; TimedOut=<bool> }.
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
            Write-Gate "MERGE-GATE FAIL repro=$reproStatus boot=$bootStatus" "Red"
            exit 2
        }
    }

    # -- Leg 1: build reproducibility (hard gate) --------------------------
    Write-Gate "---- leg 1/2: repro-check -FailOnDiff -----------------------" "Magenta"
    $reproCmd = "& '" + ($reproScript -replace "'", "''") + "'" +
        " -BuildMode '" + ($BuildMode -replace "'", "''") + "'" +
        " -FailOnDiff -BuildMutexDir '" + ($BuildMutexDir -replace "'", "''") + "'"
    if ($RemapPathPrefix -ne "") {
        $reproCmd += " -RemapPathPrefix '" + ($RemapPathPrefix -replace "'", "''") + "'"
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
    Write-Gate ("leg 1 result: repro={0} exit={1}" -f $reproStatus, $(if ($null -eq $r.Exit) { 'none' } else { $r.Exit })) `
        $(if ($reproStatus -eq "REPRODUCIBLE") { "Green" } else { "Red" })

    # -- Leg 2: QEMU boot smoke (optional on this host) ---------------------
    $qemuExe = $null
    if ($SkipBoot) {
        $bootDetail = "-SkipBoot"
        Write-Gate "---- leg 2/2: boot smoke SKIPPED (-SkipBoot) -----------------" "DarkYellow"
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
            Write-Gate "---- leg 2/2: boot smoke SKIPPED (no QEMU on this host) ------" "DarkYellow"
        } else {
            Write-Gate "---- leg 2/2: ci-boot-smoke -Profile $BootProfile ---------------" "Magenta"
            Write-Gate "QEMU: $qemuExe"
            $bootCmd = "& '" + ($bootScript -replace "'", "''") + "'" +
                " -BuildMode '" + ($BuildMode -replace "'", "''") + "'" +
                " -Profile '" + ($BootProfile -replace "'", "''") + "'" +
                " -LogDir '" + ((Join-Path $LogDir "boot") -replace "'", "''") + "'"
            $b = Invoke-GateChild -Cmd $bootCmd -Dir $LogDir -BoundSec $BootTimeoutSec -Tag "boot"
            if ($b.TimedOut) {
                $bootStatus = "fail"
                $bootDetail = "exceeded bound ${BootTimeoutSec}s"
            } elseif ($b.Exit -eq 0) {
                $bootStatus = "pass"
                $bootDetail = "exit 0"
            } else {
                $bootStatus = "fail"
                $bootDetail = "exit $(if ($null -eq $b.Exit) { 'none' } else { $b.Exit })"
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

    # -- Verdict -------------------------------------------------------------
    $pass = ($reproStatus -eq "REPRODUCIBLE") -and ($bootStatus -ne "fail")
    $verdict = if ($pass) { "PASS" } else { "FAIL" }
    if ($pass) {
        $exitCode = 0
    } elseif (($reproStatus -in @("ERROR", "INFRA")) -or ($bootStatus -eq "fail" -and $bootDetail -match 'exit 2')) {
        $exitCode = 2   # infra class: repro pipeline failure / boot lock timeout
    } else {
        $exitCode = 1   # gate verdict failed
    }
    $line = "MERGE-GATE $verdict repro=$reproStatus boot=$bootStatus"
    Write-Gate "====================================================" "Magenta"
    Write-Gate $line $(if ($pass) { "Green" } else { "Red" })
    if ($bootDetail) { Write-Gate ("boot detail: " + $bootDetail) "DarkGray" }
    Write-Gate "====================================================" "Magenta"
    Add-Content -LiteralPath (Join-Path $LogDir "merge-gate.summary.txt") `
        -Value ((Get-Date -Format "o") + "  " + $line + "  buildmode=$BuildMode remap='$RemapPathPrefix' profile='$BootProfile'")
    exit $exitCode
} catch {
    # Harness-level failure: still emit the one machine line, exit 2.
    Write-Gate "INFRA: unhandled failure: $_" "Red"
    Write-Gate "MERGE-GATE FAIL repro=$reproStatus boot=$bootStatus" "Red"
    exit 2
}
