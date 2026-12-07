<#
.SYNOPSIS
    Clean-room reproducibility job: two COLD builds of one pinned tree, compared
    artifact by artifact. The runnable artifact behind criterion 9.

.DESCRIPTION
    This is Lane 5's experiment (kernel/logs/l5-cleanroom.sh, commit 57cd1b586)
    run through this host's gate instead of beside it. Lane 5 asserted two
    things: a build from an EMPTY target/ reproduces, and the documented boot
    chain still runs afterwards. Their script cannot run here as written -- it
    hard-codes /mnt/c/... paths, needs mkfifo (its own GAP FOUND note says drvfs
    cannot create FIFOs), and drives tools/run-userland-tcg.sh, which expects a
    Linux filesystem. So the experiment is the same, the harness is the one this
    host supports: tools/ci-boot-smoke.ps1, invoked once per run with a private,
    freshly emptied CARGO_TARGET_DIR.

    What "cold" means here, precisely: a new empty CARGO_TARGET_DIR per run, so
    cargo recompiles every crate from source. The registry cache and the
    toolchain are shared (they are inputs, not outputs). Nothing else is reused
    between runs.

    What it does NOT establish: that two different MACHINES agree, that a
    different toolchain agrees, or that a differently-pathed checkout agrees.
    Those are separate experiments and none of them is claimed here.

.PARAMETER Runs
    How many cold runs. Two is the minimum that can detect non-determinism.

.PARAMETER Boot
    Also boot each run (-Mode Boot) and assert the marker chain, like Lane 5's
    script did. Default is image-only, because the determinism question is
    answered by the artifacts and the boot doubles the wall clock.

.PARAMETER PathVariance
    Give each run its OWN target directory instead of reusing one wiped path.
    This is the stronger experiment, and on this tree it fails for a reason worth
    knowing: rust-lld's /Brepro timestamp and the RSDS GUID are both hashes over
    the LINK INPUT PATHS, so two different target directories produce two
    different -- otherwise byte-identical -- bootloaders. Separating "the
    compiler is deterministic" from "the linker hashes paths" is the point.

.PARAMETER AllowDirty
    Permit an uncommitted worktree. Off by default: the snapshot is built from
    HEAD, so uncommitted edits would silently not be part of the claim.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\ci-cleanroom-repro.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\ci-cleanroom-repro.ps1 -Runs 2 -Boot
#>
[CmdletBinding()]
param(
    [int]$Runs = 2,
    [switch]$PathVariance,
    [switch]$Boot,
    [switch]$AllowDirty,
    [string]$RepoRoot = '',
    [int]$TimeoutSec = 1800,
    [string]$Tag = ''
)

$ErrorActionPreference = 'Stop'
$ExitHarness = 3
$ExitDiffer = 4

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$Gate = Join-Path $ScriptDir 'ci-boot-smoke.ps1'
if (-not (Test-Path -LiteralPath $Gate)) { Write-Host "HARNESS-FAIL: gate not found: $Gate"; exit $ExitHarness }
if (-not $RepoRoot) { $RepoRoot = (Resolve-Path (Join-Path $ScriptDir '..')).Path }
$RepoRoot = (Resolve-Path -LiteralPath $RepoRoot).Path

function Say([string]$m) { Write-Host "[ci-cleanroom] $m" }

# MSYS tools want /c/... ; the gate wants C:\...
function To-BashPath([string]$p) { return ('/' + $p.Substring(0, 1).ToLower() + $p.Substring(2).Replace('\', '/')) }

# ---------------------------------------------------------------- provenance
$sha = (& git -C $RepoRoot rev-parse HEAD 2>$null | Select-Object -First 1)
if (-not $sha) { Write-Host "HARNESS-FAIL: not a git checkout: $RepoRoot"; exit $ExitHarness }
$dirty = @(& git -C $RepoRoot status --porcelain 2>$null | Where-Object { $_ -and ($_ -notmatch '^\?\? target/') })
$treeState = if ($dirty.Count -gt 0) { "dirty($($dirty.Count) paths)" } else { 'clean' }
Say "repo: $RepoRoot"
Say "commit: $sha  tree: $treeState"
if ($dirty.Count -gt 0 -and -not $AllowDirty) {
    Write-Host "HARNESS-FAIL: worktree is dirty, and the snapshot is built from HEAD."
    Write-Host "              Uncommitted edits would not be part of a reproducibility claim."
    Write-Host "              Commit them, or pass -AllowDirty to record the exclusion explicitly."
    $dirty | Select-Object -First 10 | ForEach-Object { Write-Host "              $_" }
    exit $ExitHarness
}

# ---------------------------------------------------------------- snapshot
# Pinned tree. git archive means no .git and no working-tree edits, so nothing
# can move under the build while it runs.
$stamp = if ($Tag) { $Tag } else { (Get-Date -Format 'yyyyMMdd-HHmmss') }
$base = Join-Path $RepoRoot ('target/cleanroom/' + $sha.Substring(0, 12))
$snap = Join-Path $base 'tree'
if (-not (Test-Path -LiteralPath (Join-Path $snap 'Cargo.toml'))) {
    if (Test-Path -LiteralPath $snap) { Remove-Item -LiteralPath $snap -Recurse -Force }
    New-Item -ItemType Directory -Path $snap -Force | Out-Null
    Say "materialising snapshot: git archive $($sha.Substring(0,12)) -> $snap"
    $bp = To-BashPath $RepoRoot
    $bsp = To-BashPath $snap
    & bash -c "cd '$bp' && git archive HEAD | tar -x -C '$bsp'"
    if ($LASTEXITCODE -ne 0) { Write-Host "HARNESS-FAIL: git archive failed (rc=$LASTEXITCODE)"; exit $ExitHarness }
}
if (-not (Test-Path -LiteralPath (Join-Path $snap 'Cargo.toml'))) { Write-Host "HARNESS-FAIL: snapshot has no Cargo.toml"; exit $ExitHarness }

$pub = Join-Path $RepoRoot ("target/ci-artifacts/cleanroom-$stamp")
New-Item -ItemType Directory -Path $pub -Force | Out-Null
$sum = Join-Path $pub 'cleanroom-summary.txt'
$summary = New-Object System.Collections.Generic.List[string]
$summary.Add("CLEANROOM-REPRO")
$summary.Add("timestamp=$(Get-Date -Format o)")
$summary.Add("host=$($env:COMPUTERNAME) os=$([System.Environment]::OSVersion.VersionString)")
$summary.Add("repo_root=$RepoRoot")
$summary.Add("commit=$sha")
$summary.Add("tree=$treeState archived_from=HEAD")
$summary.Add("mode=$(if ($Boot) { 'Boot' } else { 'Image' }) runs=$Runs cold=cargo_target_dir_emptied_per_run path_variance=$(if ($PathVariance) { 'yes (one target dir per run)' } else { 'no (one path, wiped)' })")
$summary.Add("snapshot=$snap")
$summary.Add("gate=$Gate")
$summary.Add("---")

# ---------------------------------------------------------------- runs
$mode = if ($Boot) { 'Boot' } else { 'Image' }
$inventories = @()
$codes = @()
for ($i = 1; $i -le $Runs; $i++) {
    # Default: ONE path, wiped between runs. Two different paths are a
    # different set of linker inputs (see -PathVariance), which would confound
    # "did the compile reproduce" with "did the input paths change".
    $target = if ($PathVariance) { Join-Path $base ("target-$i") } else { Join-Path $base 'target-cold' }
    if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Recurse -Force }
    New-Item -ItemType Directory -Path $target -Force | Out-Null
    $runRoot = Join-Path $base ("runs-$i")
    $runLog = Join-Path $pub ("run-$i.log")
    Say "run $i/$Runs -- cold build into $target"
    $env:CARGO_TARGET_DIR = $target
    try {
        $argv = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $Gate,
                  '-RepoRoot', $snap, '-Mode', $mode, '-TimeoutSec', $TimeoutSec, '-RunRoot', $runRoot)
        $out = @(& powershell @argv 2>&1 | ForEach-Object { "$_" })
        $rc = $LASTEXITCODE
    } finally {
        Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
    }
    $out | Out-File -LiteralPath $runLog -Encoding utf8
    $codes += $rc

    $inv = @{}
    $combined = ''
    foreach ($l in $out) {
        if ($l -match '^\[ci-boot-smoke\] combined image hash[^:]*:\s*([0-9a-f]{64})') { $combined = $Matches[1]; continue }
        if ($l -match '^\s{4}([0-9a-f]{64})\s{2}(\S.*?)\s*$') { $inv[$Matches[2]] = $Matches[1] }
    }
    $inventories += @{ Combined = $combined; Inventory = $inv; Rc = $rc; Log = $runLog }
    $summary.Add("run=$i rc=$rc mode=$mode target=$target log=$runLog")
    $summary.Add("run=$i combined=$combined artifacts=$($inv.Count)")
    Say ("  run {0}: rc={1} combined={2} artifacts={3}" -f $i, $rc, $(if ($combined) { $combined.Substring(0, 16) + '...' } else { '(none)' }), $inv.Count)
    foreach ($k in ($inv.Keys | Sort-Object)) { $summary.Add("run=$i image_sha256:$k=$($inv[$k])") }
    if ($rc -eq $ExitHarness) {
        Say "  HARNESS-FAIL in run $i -- see $runLog"
        $summary.Add("verdict=HARNESS-FAIL reason=gate-exit-3 run=$i")
    }
}

# ---------------------------------------------------------------- compare
$verdict = ''
$detail = ''
if ($inventories.Count -lt 2 -or ($inventories | Where-Object { $_.Rc -eq $ExitHarness })) {
    $verdict = 'HARNESS-FAIL'
    $detail = 'a run did not complete (gate exit 3); nothing is claimed about determinism'
} else {
    $moved = New-Object System.Collections.Generic.List[string]
    $allKeys = @($inventories | ForEach-Object { $_.Inventory.Keys } | Sort-Object -Unique)
    foreach ($k in $allKeys) {
        $vals = @($inventories | ForEach-Object { $_.Inventory[$k] })
        if (($vals | Sort-Object -Unique).Count -gt 1) {
            $moved.Add("$k : " + (($vals | ForEach-Object { if ($_) { $_.Substring(0, 12) } else { 'absent' } }) -join ' != '))
        }
    }
    $same = (@($inventories | ForEach-Object { $_.Combined } | Sort-Object -Unique).Count -eq 1)
    if ($same -and $moved.Count -eq 0) {
        $verdict = 'REPRODUCED'
        $detail = "all runs assembled combined image hash $($inventories[0].Combined)"
    } else {
        $verdict = 'ARTIFACTS-DIFFER'
        $detail = "$($moved.Count) of $($allKeys.Count) artifacts moved between cold builds"
    }
}

$summary.Add("---")
$summary.Add("verdict=$verdict")
$summary.Add("detail=$detail")
foreach ($m in @($moved)) { if ($m) { $summary.Add("moved=$m") } }
$summary.Add("boot=$(if ($Boot) { 'yes' } else { 'no (image-only)' })")
$summary.Add("claim=$Runs cold builds on THIS host, same commit, same toolchain, same build path; no claim about other hosts, toolchains or checkout paths")
$summary | Out-File -LiteralPath $sum -Encoding utf8

Write-Host ''
Write-Host "=== clean-room reproducibility ==="
Write-Host "  commit    $($sha.Substring(0,12))  runs $Runs  mode $mode  tree $treeState"
Write-Host "  paths     $(if ($PathVariance) { 'one target dir PER RUN (path-variance experiment)' } else { 'one target dir, wiped between runs' })"
foreach ($i in 0..($inventories.Count - 1)) {
    Write-Host ("  run {0}     rc={1}  combined={2}" -f ($i + 1), $inventories[$i].Rc, $inventories[$i].Combined)
}
Write-Host "  verdict   $verdict"
Write-Host "  detail    $detail"
if ($moved.Count -gt 0) { foreach ($m in $moved) { Write-Host "  moved     $m" } }
Write-Host "  summary   $sum"
Write-Host ''

if ($verdict -eq 'REPRODUCED') { exit 0 }
if ($verdict -eq 'ARTIFACTS-DIFFER') { exit $ExitDiffer }
exit $ExitHarness
