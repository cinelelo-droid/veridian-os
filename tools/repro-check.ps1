# VeridianOS - Build Reproducibility Checker
#
# Runs the full create-disk.ps1 pipeline twice (each from a clean target/
# state, like a fresh CI clone), hashes every produced artifact with
# SHA-256, and reports which artifacts are bit-for-bit reproducible.
#
# Artifacts checked (canonical release manifest):
#   target\x86_64-unknown-uefi\<mode>\veridian-bootloader.efi
#   target\x86_64-unknown-none\<mode>\veridian-kernel        (ELF)
#   target\x86_64-unknown-none\<mode>\veridian-kernel.bin    (flat binary)
#   target\x86_64-unknown-none\<mode>\init                   (ELF)
#   target\x86_64-unknown-none\<mode>\registry               (ELF)
#   target\x86_64-unknown-none\<mode>\llm_agent              (ELF)
#   target\x86_64-unknown-none\<mode>\vision_agent           (ELF)
#   target\llm_agent.elf / registry.elf / vision_agent.elf / hello.elf   (tar staging copies)
#   target\dummy.safetensors
#   target\initramfs.tar
#   target\esp\EFI\BOOT\BOOTX64.EFI                          (ESP tree copy)
#   target\esp\EFI\veridian\kernel.bin                       (ESP tree copy)
#   target\esp\EFI\veridian\init.elf                         (ESP tree copy)
#   target\esp\EFI\veridian\initramfs.tar                    (ESP tree copy)
#   disk.img                                               (64 MiB placeholder)
#
# Exit codes: 0 = verdict REPRODUCIBLE, or advisory run completed (no -FailOnDiff)
#             1 = verdict NONDETERMINISTIC under -FailOnDiff (release-gate mode)
#             2 = pipeline/tool failure (verdict ERROR; no artifact comparison)
#
# Modes:
#   default       advisory/report mode - runs both builds, prints + persists the
#                 report and the machine verdict line, always exits 0 unless the
#                 pipeline itself fails (exit 2). Use for diagnosis.
#   -FailOnDiff   release-gate mode - same work, but a NONDETERMINISTIC verdict
#                 exits 1 so a CI/release pipeline can hard-gate on the result.
#
# Machine-readable verdict: exactly one line of the form
#   REPRO-VERDICT status=<REPRODUCIBLE|NONDETERMINISTIC|ERROR> artifacts=<n> diffs=<n> missing=<n> fail_on_diff=<0|1>
# is printed on stdout for every invocation outcome and is appended to the
# report file on completed comparisons. CI parses that line; the human report
# remains free-form.
#
# Gate usage (release pipeline):
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\repro-check.ps1 -FailOnDiff
#
# Lane usage (shared machine): pass -BuildMutexDir pointing at the shared
# lock directory, e.g. -BuildMutexDir C:\Users\leo1l\Haze\repos\veridian-wt\.lck-build
#
# Cross-path reproducibility: without -RemapPathPrefix the verified guarantee
# is same-path (two builds in the SAME checkout). Pass e.g. -RemapPathPrefix
# veridian to forward --remap-path-prefix=<checkout>=veridian through
# create-disk.ps1 so ELF artifacts are also bit-identical across different
# checkout paths (verified lane18, 2026-10-15, post-apex merge 400c42a:
# 8/8 artifacts identical between lane18 and l18x-repro checkouts; the .efi
# and flat kernel.bin are normalized so they are path-independent either way).
#
# Cross-path mode: pass -CrossPathRoot <sibling checkout dir> and run 2 builds
# in THAT tree (its own tools\create-disk.ps1) instead of a second build here;
# the artifact sets are then compared across the two checkout paths. Guards:
# the sibling must be a VeridianOS checkout at the SAME commit (HEAD equality
# is verified via git), must not be this tree, and must not nest inside or
# contain this tree (an inner checkout inherits the outer .cargo\config.toml
# rustflags and the kernel link breaks - '-Tkernel/linker.ld' twice). Pair it
# with -RemapPathPrefix: the canonical prefix must be identical on both sides
# for ELF comp_dir/panic-path strings to compare equal. Without a sibling,
# the default two-runs-same-tree mode is unchanged.
#
param(
    [string]$BuildMode = "debug",
    [string]$KernelFeatures = "",
    [switch]$EnableMultiProcess,
    [switch]$DisableMultiProcess,
    [switch]$FailOnDiff,                  # release-gate mode: exit 1 on NONDETERMINISTIC
    [string]$RemapPathPrefix = "",        # e.g. "veridian" -> cross-path-identical ELFs
    [string]$CrossPathRoot = "",          # sibling checkout: run2 builds there (same HEAD required)
    [string]$BuildMutexDir = "",          # default: repo-local target\.lck-build
    [switch]$NoClean,                     # keep cargo caches between runs (pack-stage check only)
    [switch]$KeepSnapshots,               # keep target\repro\run1|run2 artifact copies
    [string]$ReportPath = "",             # default: target\repro\repro-report.txt
    [int]$StaleLockMinutes = 10           # remove lock dir older than this (crashed holder)
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)

if ($BuildMutexDir -eq "") {
    $BuildMutexDir = Join-Path $ProjectRoot "target\.lck-build"
}
if ($ReportPath -eq "") {
    $ReportPath = Join-Path $ProjectRoot "target\repro\repro-report.txt"
}

$reproDir = Join-Path $ProjectRoot "target\repro"

Write-Host "==================================================" -ForegroundColor Cyan
Write-Host "=      VeridianOS Build Reproducibility Check     =" -ForegroundColor Cyan
Write-Host "==================================================" -ForegroundColor Cyan
Write-Host ""

# -- Machine-readable verdict line -------------------------------------------
# Single stable-format line, exactly one per invocation outcome:
#   REPRO-VERDICT status=REPRODUCIBLE|NONDETERMINISTIC|ERROR artifacts=<n> diffs=<n> missing=<n> fail_on_diff=<0|1>
# status=ERROR means the pipeline/tooling failed before a comparison verdict
# existed (exit 2). CI/release pipelines match on "^REPRO-VERDICT ".
# Defined before preflight so every exit path can emit it.
function Format-VerdictLine {
    param([string]$Status, [int]$Total = 0, [int]$Diffs = 0, [int]$Missing = 0)
    return ("REPRO-VERDICT status={0} artifacts={1} diffs={2} missing={3} fail_on_diff={4}" -f `
        $Status, $Total, $Diffs, $Missing, ([int][bool]$FailOnDiff))
}

# -- Preflight ------------------------------------------------------------
foreach ($tool in @("cargo", "tar", "python")) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        Write-Host "[ERROR] Required tool not on PATH: $tool" -ForegroundColor Red
        Write-Host (Format-VerdictLine -Status "ERROR") -ForegroundColor Red
        exit 2
    }
}
$rustcVer = (& rustc --version 2>$null)
$tarVer = (& tar --version 2>$null | Select-Object -First 1)
Write-Host "[ENV] rustc: $rustcVer" -ForegroundColor Cyan
Write-Host "[ENV] tar:   $tarVer" -ForegroundColor Cyan
Write-Host "[ENV] build mode: $BuildMode | mutex: $BuildMutexDir | clean: $(-not $NoClean) | gate: $(if ($FailOnDiff) { 'FailOnDiff' } else { 'advisory' })" -ForegroundColor Cyan
Write-Host ""

# -- Cross-path sibling validation -------------------------------------------
# -CrossPathRoot: run 2 builds in the sibling tree. Fail fast (verdict ERROR,
# exit 2) on any guard violation - a cross-path compare against the wrong
# source produces a meaningless NONDETERMINISTIC and burns two builds.
$crossPath = $false
if ($CrossPathRoot -ne "") {
    $cpErr = $null
    try { $CrossPathRoot = (Resolve-Path -LiteralPath $CrossPathRoot).Path }
    catch { $cpErr = "not a directory: $CrossPathRoot" }
    if (-not $cpErr -and -not (Test-Path -LiteralPath (Join-Path $CrossPathRoot "tools\create-disk.ps1") -PathType Leaf)) {
        $cpErr = "not a VeridianOS checkout (tools\create-disk.ps1 missing): $CrossPathRoot"
    }
    $resolvedSelf = (Resolve-Path -LiteralPath $ProjectRoot).Path
    if (-not $cpErr -and ($CrossPathRoot -eq $resolvedSelf)) {
        $cpErr = "sibling is this same tree: $CrossPathRoot"
    }
    if (-not $cpErr -and (($CrossPathRoot + '\') -like ($resolvedSelf + '\*') -or
                          (($resolvedSelf + '\') -like ($CrossPathRoot + '\*')))) {
        # Nested checkouts concatenate ancestor .cargo\config.toml rustflags
        # and the kernel link gets '-Tkernel/linker.ld' twice (lane18 note in
        # GATE-DEFINITIONS.md). Siblings only, never descendants/ancestors.
        $cpErr = "sibling must not nest inside or contain this tree: $CrossPathRoot"
    }
    $headSelf = $null; $headSib = $null
    if (-not $cpErr) {
        $headSelf = (& git -C $ProjectRoot rev-parse HEAD 2>$null)
        $headSib  = (& git -C $CrossPathRoot rev-parse HEAD 2>$null)
        if (-not $headSelf -or -not $headSib) {
            $cpErr = "cannot resolve HEAD via git (self='$headSelf' sibling='$headSib')"
        } elseif ($headSelf -ne $headSib) {
            $cpErr = "HEAD mismatch - cross-path compare requires identical source: self=$headSelf sibling=$headSib"
        }
    }
    if ($cpErr) {
        Write-Host "[ERROR] -CrossPathRoot rejected: $cpErr" -ForegroundColor Red
        Write-Host (Format-VerdictLine -Status "ERROR") -ForegroundColor Red
        exit 2
    }
    $dirty = (& git -C $CrossPathRoot status --porcelain 2>$null)
    if ($dirty) {
        Write-Host "[WARN] sibling worktree has uncommitted changes - compare covers tracked content as built" -ForegroundColor Yellow
    }
    $crossPath = $true
    Write-Host "[ENV] cross-path mode: run2 sibling = $CrossPathRoot (HEAD $headSib)" -ForegroundColor Cyan
}

# -- Build mutex (same mkdir pattern as LANES.md .lck-build) ----------------
$script:lockHeld = $false
function Acquire-BuildMutex {
    while ($true) {
        try {
            New-Item -ItemType Directory -Path $BuildMutexDir -ErrorAction Stop | Out-Null
            $script:lockHeld = $true
            Write-Host "[LOCK] Acquired build mutex: $BuildMutexDir" -ForegroundColor DarkCyan
            return
        } catch {
            # Lock exists - check staleness before waiting
            try {
                $lockItem = Get-Item -LiteralPath $BuildMutexDir -ErrorAction Stop
                $ageMin = ([DateTime]::Now - $lockItem.CreationTime).TotalMinutes
                if ($ageMin -gt $StaleLockMinutes) {
                    $busy = Get-Process -ErrorAction SilentlyContinue |
                        Where-Object { $_.ProcessName -match "^(cargo|rustc|qemu-system)" }
                    if (-not $busy) {
                        Write-Host "[LOCK] Removing stale lock (age $([int]$ageMin) min, no build/qemu processes)" -ForegroundColor Yellow
                        Remove-Item -LiteralPath $BuildMutexDir -Recurse -Force -ErrorAction SilentlyContinue
                        continue
                    }
                }
            } catch {
                continue  # lock vanished between checks - retry acquire
            }
            Write-Host "[LOCK] Waiting for build mutex ($BuildMutexDir)..." -ForegroundColor DarkGray
            Start-Sleep -Seconds 15
        }
    }
}
function Release-BuildMutex {
    if ($script:lockHeld) {
        Remove-Item -LiteralPath $BuildMutexDir -Recurse -Force -ErrorAction SilentlyContinue
        $script:lockHeld = $false
        Write-Host "[LOCK] Released build mutex" -ForegroundColor DarkCyan
    }
}

# -- Clean step: remove build outputs so run N+1 is a from-scratch build ----
# Preserves target\repro (snapshots) and target\ovmf (downloaded firmware cache).
# -Root selects which checkout's outputs are cleaned (cross-path run 2 = the
# sibling tree).
function Invoke-Clean {
    param([string]$Root = $ProjectRoot)
    if ($NoClean) {
        Write-Host "[CLEAN] -NoClean: keeping cargo caches (pack-stage-only check)" -ForegroundColor Yellow
        foreach ($f in @("llm_agent.elf", "registry.elf", "vision_agent.elf",
                         "hello.elf", "initramfs.tar", "dummy.safetensors")) {
            Remove-Item -LiteralPath (Join-Path $Root "target\$f") -Force -ErrorAction SilentlyContinue
        }
        Remove-Item -LiteralPath (Join-Path $Root "target\esp") -Recurse -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath (Join-Path $Root "disk.img") -Force -ErrorAction SilentlyContinue
        return
    }
    Write-Host "[CLEAN] Removing build outputs under $Root\target\ (keeping repro + ovmf)..." -ForegroundColor Yellow
    $targetDir = Join-Path $Root "target"
    if (Test-Path $targetDir) {
        Get-ChildItem -LiteralPath $targetDir -Force | Where-Object {
            $_.Name -ne "repro" -and $_.Name -ne "ovmf"
        } | ForEach-Object {
            Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    Remove-Item -LiteralPath (Join-Path $Root "disk.img") -Force -ErrorAction SilentlyContinue
}

# -- Artifact inventory -----------------------------------------------------
# Relative to $ProjectRoot. Entries that do not exist in either run are SKIP.
function Get-ArtifactList {
    param([string]$Root = $ProjectRoot)
    $list = New-Object System.Collections.Generic.List[string]
    $core = @(
        "target\x86_64-unknown-uefi\$BuildMode\veridian-bootloader.efi",
        "target\x86_64-unknown-none\$BuildMode\veridian-kernel",
        "target\x86_64-unknown-none\$BuildMode\veridian-kernel.bin",
        "target\x86_64-unknown-none\$BuildMode\init",
        "target\x86_64-unknown-none\$BuildMode\registry",
        "target\x86_64-unknown-none\$BuildMode\llm_agent",
        "target\x86_64-unknown-none\$BuildMode\vision_agent",
        "target\llm_agent.elf",
        "target\registry.elf",
        "target\vision_agent.elf",
        "target\hello.elf",
        "target\dummy.safetensors",
        "target\initramfs.tar",
        "disk.img"
    )
    foreach ($a in $core) { $list.Add($a) }
    # ESP tree: enumerate dynamically so new staged files are picked up
    $espDir = Join-Path $Root "target\esp"
    if (Test-Path $espDir) {
        Get-ChildItem -LiteralPath $espDir -Recurse -File | ForEach-Object {
            $rel = $_.FullName.Substring($Root.Length + 1)
            if (-not $list.Contains($rel)) { $list.Add($rel) }
        }
    }
    return $list
}

# -- Snapshot + hash one run's artifacts ------------------------------------
function Save-RunArtifacts {
    param([int]$Run, [string]$Root = $ProjectRoot)
    $snapDir = Join-Path $reproDir "run$Run"
    if (Test-Path $snapDir) { Remove-Item -LiteralPath $snapDir -Recurse -Force }
    New-Item -ItemType Directory -Path $snapDir -Force | Out-Null

    $hashes = @{}
    foreach ($rel in (Get-ArtifactList -Root $Root)) {
        $src = Join-Path $Root $rel
        if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { continue }
        $dst = Join-Path $snapDir ($rel -replace '[\\/]', '__')
        Copy-Item -LiteralPath $src -Destination $dst -Force
        $hashes[$rel] = (Get-FileHash -LiteralPath $src -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    # Human-readable tar listing aids mtime-vs-content diagnosis.
    # --force-local keeps GNU tar from parsing "C:" as a remote host.
    $tarFile = Join-Path $Root "target\initramfs.tar"
    if (Test-Path -LiteralPath $tarFile -PathType Leaf) {
        try {
            $listing = & tar --force-local -tvf $tarFile 2>$null
            $listing | Out-File -Encoding ascii (Join-Path $snapDir "initramfs.listing.txt")
        } catch {
            Write-Host "[REPRO] WARNING: tar listing failed: $_" -ForegroundColor Yellow
        }
    }
    return $hashes
}

# -- Byte-level diff summary for differing artifacts -------------------------
function Get-DiffSummary {
    param([string]$A, [string]$B)
    $fsA = [System.IO.File]::OpenRead($A)
    $fsB = [System.IO.File]::OpenRead($B)
    try {
        $bufA = New-Object byte[] 65536
        $bufB = New-Object byte[] 65536
        $offset = 0L
        $diffBytes = 0L
        $firstDiff = -1L
        while ($true) {
            $nA = $fsA.Read($bufA, 0, $bufA.Length)
            $nB = $fsB.Read($bufB, 0, $bufB.Length)
            $n = [Math]::Min($nA, $nB)
            for ($i = 0; $i -lt $n; $i++) {
                if ($bufA[$i] -ne $bufB[$i]) {
                    if ($firstDiff -lt 0) { $firstDiff = $offset + $i }
                    $diffBytes++
                }
            }
            if ($nA -ne $nB) {
                $diffBytes += [Math]::Abs($nA - $nB)
                if ($firstDiff -lt 0) { $firstDiff = $offset + $n }
            }
            if ($nA -eq 0 -and $nB -eq 0) { break }
            $offset += $n
        }
        if ($firstDiff -lt 0) { return "identical content" }
        return "first diff at offset 0x{0:X} ({0}), {1} byte(s) differ" -f $firstDiff, $diffBytes
    } finally {
        $fsA.Close(); $fsB.Close()
    }
}

# -- Report writer ------------------------------------------------------------
$script:reportLines = New-Object System.Collections.Generic.List[string]
function Write-Report {
    param([string]$Line = "", [string]$Color = "")
    if ($Color -ne "") { Write-Host $Line -ForegroundColor $Color } else { Write-Host $Line }
    $script:reportLines.Add($Line)
}

# -- Safety net --------------------------------------------------------------
# Any terminating error after this point (clean failure, hashing failure,
# report-write failure, ...) still emits exactly one machine verdict line and
# exits 2 so CI distinguishes infra failure (2) from a real diff (1) and never
# sees a silent exit-1. $ErrorActionPreference=Stop routes cmdlet errors here;
# explicit `exit` statements above/below do not trigger the trap.
trap {
    Write-Host "[ERROR] Unhandled failure: $_" -ForegroundColor Red
    Write-Host (Format-VerdictLine -Status "ERROR") -ForegroundColor Red
    Release-BuildMutex
    exit 2
}

# == Main ===================================================================
New-Item -ItemType Directory -Path $reproDir -Force | Out-Null
$createDisk = Join-Path $ProjectRoot "tools\create-disk.ps1"
$runHashes = @{}
$runOk = @{}
$runSeconds = @{}

for ($run = 1; $run -le 2; $run++) {
    $runRoot = if ($crossPath -and $run -eq 2) { $CrossPathRoot } else { $ProjectRoot }
    $runCreateDisk = Join-Path $runRoot "tools\create-disk.ps1"
    $runLabel = if ($crossPath) { "RUN $run of 2  ($runRoot)" } else { "RUN $run of 2" }
    Write-Host ""
    Write-Host "----------------------------------------------------" -ForegroundColor Cyan
    Write-Host "-               PIPELINE $runLabel" -ForegroundColor Cyan
    Write-Host "----------------------------------------------------" -ForegroundColor Cyan

    Acquire-BuildMutex
    try {
        Invoke-Clean -Root $runRoot
        Push-Location $runRoot
        try {
            # Run create-disk in a child powershell process: it calls `exit` on
            # failure, which would otherwise kill this host mid-mutex and leave
            # a stale lock for other lanes. Omit empty/false params because
            # powershell.exe -File parsing drops empty-string arguments.
            # In cross-path mode run 2 invokes the SIBLING's own copy - both
            # sides build with the same flags and the same canonical
            # -RemapPathPrefix, so any residual path coupling surfaces as a diff.
            $cdArgs = @("-NoProfile", "-ExecutionPolicy", "Bypass",
                        "-File", $runCreateDisk, "-BuildMode", $BuildMode)
            if ($KernelFeatures -ne "") { $cdArgs += @("-KernelFeatures", $KernelFeatures) }
            if ($EnableMultiProcess) { $cdArgs += "-EnableMultiProcess" }
            if ($DisableMultiProcess) { $cdArgs += "-DisableMultiProcess" }
            if ($RemapPathPrefix -ne "") { $cdArgs += @("-RemapPathPrefix", $RemapPathPrefix) }
            $sw = [System.Diagnostics.Stopwatch]::StartNew()
            & powershell $cdArgs
            $sw.Stop()
            $runSeconds[$run] = $sw.Elapsed
            $runOk[$run] = ($LASTEXITCODE -eq 0)
        } finally {
            Pop-Location
        }
    } finally {
        Release-BuildMutex
    }

    if (-not $runOk[$run]) {
        Write-Host "[ERROR] Pipeline run $run failed (exit $LASTEXITCODE)" -ForegroundColor Red
        Write-Host (Format-VerdictLine -Status "ERROR") -ForegroundColor Red
        exit 2
    }
    $runHashes[$run] = Save-RunArtifacts -Run $run -Root $runRoot
    Write-Host "[RUN$run] completed in $([int]$runSeconds[$run].TotalSeconds)s, $($runHashes[$run].Count) artifacts hashed" -ForegroundColor Green
}

# == Compare ================================================================
Write-Host ""
Write-Report "==================================================" "Cyan"
Write-Report "=          REPRODUCIBILITY RESULTS                =" "Cyan"
Write-Report "==================================================" "Cyan"
Write-Report ""
Write-Report ("Environment: {0} | {1} | PowerShell {2}" -f $rustcVer, $tarVer, $PSVersionTable.PSVersion)
Write-Report ("ProjectRoot: {0}" -f $ProjectRoot)
if ($crossPath) {
    Write-Report ("CrossPathRoot: {0}  (run1=this tree, run2=sibling; HEAD {1} both sides)" -f $CrossPathRoot, $headSelf)
}
Write-Report ("BuildMode={0} KernelFeatures='{1}' CleanBetweenRuns={2} Mutex={3} RemapPathPrefix='{4}'" -f `
    $BuildMode, $KernelFeatures, (-not $NoClean), $BuildMutexDir, $RemapPathPrefix)
Write-Report ("Run1: {0}s | Run2: {1}s" -f [int]$runSeconds[1].TotalSeconds, [int]$runSeconds[2].TotalSeconds)
Write-Report ""

$all = New-Object System.Collections.Generic.List[string]
foreach ($k in $runHashes[1].Keys) { if (-not $all.Contains($k)) { $all.Add($k) } }
foreach ($k in $runHashes[2].Keys) { if (-not $all.Contains($k)) { $all.Add($k) } }
$all = $all | Sort-Object

$diffCount = 0
$missingCount = 0
$espRows = New-Object System.Collections.Generic.List[string]

Write-Report ("{0,-62} {1,-17} {2}" -f "ARTIFACT", "STATUS", "DETAIL")
Write-Report ("{0}" -f ("-" * 140))
foreach ($rel in $all) {
    $h1 = $runHashes[1][$rel]
    $h2 = $runHashes[2][$rel]
    if ($null -eq $h1 -and $null -eq $h2) { continue }
    if ($null -eq $h1 -or $null -eq $h2) {
        $missingCount++
        Write-Report ("{0,-62} {1,-17} {2}" -f $rel, "MISSING-ONE-RUN", "present: run1=$($null -ne $h1) run2=$($null -ne $h2)") "Red"
        continue
    }
    if ($h1 -eq $h2) {
        Write-Report ("{0,-62} {1,-17} {2}" -f $rel, "REPRODUCIBLE", $h1) "Green"
    } else {
        $diffCount++
        $p1 = Join-Path $reproDir ("run1\" + ($rel -replace '[\\/]', '__'))
        $p2 = Join-Path $reproDir ("run2\" + ($rel -replace '[\\/]', '__'))
        $detail = Get-DiffSummary -A $p1 -B $p2
        Write-Report ("{0,-62} {1,-17} {2}" -f $rel, "NONDETERMINISTIC", $detail) "Red"
        Write-Report ("{0,-62} {1,-17} {2}" -f "", "", "run1=$h1")
        Write-Report ("{0,-62} {1,-17} {2}" -f "", "", "run2=$h2")
    }
    if ($rel -like "target\esp\*") {
        $espRows.Add(("{0}  sha256:{1}" -f ($rel -replace '^target\\esp\\', '\'), $h1))
    }
}
Write-Report ("{0}" -f ("-" * 140))
Write-Report ""

# Canonical release-image manifest (ESP staging tree)
Write-Report "CANONICAL ARTIFACT MANIFEST - release image contents (ESP tree):" "Cyan"
Write-Report "  target\esp\ is mounted by QEMU as a FAT32 ESP (-drive fat:rw:target/esp)"
Write-Report "  \EFI\BOOT\BOOTX64.EFI        UEFI bootloader (veridian-bootloader.efi)"
Write-Report "  \EFI\veridian\kernel.bin     flat kernel binary (llvm-objcopy -O binary)"
Write-Report "  \EFI\veridian\init.elf       init process ELF"
Write-Report "  \EFI\veridian\initramfs.tar  ustar: registry.elf llm_agent.elf vision_agent.elf dummy.safetensors"
Write-Report "  disk.img                   64 MiB zeroed placeholder (ESP uses dir mode; img carries no payload)"
Write-Report ""

if ($diffCount -eq 0 -and $missingCount -eq 0) {
    Write-Report "VERDICT: REPRODUCIBLE - all $($all.Count) artifacts bit-identical across two clean builds" "Green"
    Write-Report (Format-VerdictLine -Status "REPRODUCIBLE" -Total $all.Count) "Cyan"
    $exitCode = 0
} else {
    Write-Report "VERDICT: NONDETERMINISTIC - $diffCount artifact(s) differ, $missingCount missing in one run" "Red"
    Write-Report (Format-VerdictLine -Status "NONDETERMINISTIC" -Total $all.Count -Diffs $diffCount -Missing $missingCount) "Cyan"
    if ($FailOnDiff) {
        $exitCode = 1
    } else {
        Write-Report "ADVISORY: -FailOnDiff not set - verdict is report-only, exit code stays 0 (rerun with -FailOnDiff to hard-gate)" "Yellow"
        $exitCode = 0
    }
}
Write-Report ""

# Persist report
$reportDir = Split-Path -Parent $ReportPath
if ($reportDir -and -not (Test-Path $reportDir)) { New-Item -ItemType Directory -Path $reportDir -Force | Out-Null }
$script:reportLines | Out-File -FilePath $ReportPath -Encoding utf8
Write-Host "[REPORT] Written to $ReportPath" -ForegroundColor Cyan

if (-not $KeepSnapshots) {
    Remove-Item -LiteralPath (Join-Path $reproDir "run1") -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath (Join-Path $reproDir "run2") -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "[REPRO] Snapshots removed (use -KeepSnapshots to retain run1/run2 copies)" -ForegroundColor DarkGray
} else {
    Write-Host "[REPRO] Snapshots kept under $reproDir\run1 and run2" -ForegroundColor DarkGray
}

exit $exitCode
