<#
.SYNOPSIS
    ci-run-boot-gate.ps1 — the CI job for the native end-to-end boot gate.

.DESCRIPTION
    One command a CI step (or a human) runs to get a defensible verdict plus
    publishable evidence. In order:

      1. tools/test-ci-boot-smoke.ps1   — is the gate itself trustworthy?
                                          A broken harness must never be
                                          allowed to emit a boot verdict.
      2. tools/ci-boot-smoke.ps1 -Mode Boot [-SkipBuild]
                                        — build (opt-in) -> image -> headless
                                          QEMU -> ordered-chain assertion.
      3. publish                        — copy the sidecar, serial log and
                                          build log into one artifact
                                          directory with a summary.txt.

    No network access, no packages, nothing fetched.

    Step 1 failure is reported as HARNESS-FAIL (3), not as a boot failure:
    "the ruler is broken" and "the tree is broken" are different answers
    and CI must not conflate them.

    -SkipBuild is the default because CI normally builds in an earlier step;
    pass -Build to have this script do a release build first. If -SkipBuild
    finds no artifacts the gate returns 3 with a missing-artifact message
    and this wrapper passes that through rather than silently building.

    Exit codes: 0 PASS, 2 BOOT-FAIL, 3 HARNESS-FAIL — identical to
    tools/ci-boot-smoke.ps1, so a pipeline treats both gates alike. A
    KNOWN-RED classification is still BOOT-FAIL / 2: it is a tracked
    defect, not a pass.

.PARAMETER RepoRoot
    Gate another worktree instead of the tree this script lives in.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\ci-run-boot-gate.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\ci-run-boot-gate.ps1 -RepoRoot D:\wt\other-lane -Build
#>
[CmdletBinding()]
param(
    [string]$RepoRoot = '',
    [string]$ArtifactDir = '',
    [string]$MarkerSource = '',
    [switch]$Build,
    [switch]$WithAssistant,
    [int]$Memory = 256,
    [int]$TimeoutSec = 1500,
    [int]$ProbeTimeoutSec = 300,
    [switch]$NoLock
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0

$EXIT_PASS = 0
$EXIT_BOOT_FAIL = 2
$EXIT_HARNESS_FAIL = 3

$ScriptDir = Split-Path -Parent $PSCommandPath
$GateRoot = if ($RepoRoot) { (Resolve-Path -LiteralPath $RepoRoot).Path } else { Split-Path -Parent $ScriptDir }

$Gate = Join-Path $GateRoot 'tools/ci-boot-smoke.ps1'
$SelfTest = Join-Path $ScriptDir 'test-ci-boot-smoke.ps1'

function Say([string]$m) { Write-Host "[ci-boot-gate] $m" }

if (-not (Test-Path -LiteralPath $Gate)) {
    Say "HARNESS-FAIL: gate not found at $Gate"
    exit $EXIT_HARNESS_FAIL
}
if (-not (Test-Path -LiteralPath $SelfTest)) {
    Say "HARNESS-FAIL: self-test not found at $SelfTest"
    exit $EXIT_HARNESS_FAIL
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$stagingRoot = Join-Path $GateRoot "target/runs/ci-gate-$stamp"
$artifacts = if ($ArtifactDir) { $ArtifactDir } else { Join-Path $GateRoot "target/ci-artifacts/boot-gate-$stamp" }
New-Item -ItemType Directory -Force -Path $stagingRoot | Out-Null
New-Item -ItemType Directory -Force -Path $artifacts | Out-Null

# ---------------------------------------------------------------------
# Step 1 -- is the gate trustworthy? A red ruler proves nothing.
# ---------------------------------------------------------------------
Say 'step 1/2: self-test (does the gate itself behave?)'
$selfOut = & powershell -NoProfile -ExecutionPolicy Bypass -File $SelfTest 2>&1 |
    Tee-Object -Variable selfRaw |
    ForEach-Object { Write-Host "    $_" }
$selfCode = $LASTEXITCODE
$selfOut = @($selfRaw)
if ($selfCode -ne 0) {
    Say "HARNESS-FAIL: the gate's own self-test failed (exit $selfCode)."
    Say '  Refusing to emit a boot verdict from a harness that cannot classify known cases.'
    Add-Content -LiteralPath (Join-Path $artifacts 'summary.txt') -Value @(
        "stamp=$stamp"
        'verdict=HARNESS-FAIL'
        "self_test_exit=$selfCode"
        'note=self-test failed; boot verdict withheld by design'
    )
    $selfOut | Set-Content -LiteralPath (Join-Path $artifacts 'selftest.log')
    Say "artifacts: $artifacts"
    exit $EXIT_HARNESS_FAIL
}
$selfOut | Set-Content -LiteralPath (Join-Path $artifacts 'selftest.log')
Say '  self-test PASS'

# ---------------------------------------------------------------------
# Step 2 -- the boot gate.
# ---------------------------------------------------------------------
$gateArgs = @(
    '-Mode', 'Boot'
    '-RunRoot', $stagingRoot
    '-Memory', "$Memory"
    '-TimeoutSec', "$TimeoutSec"
    '-ProbeTimeoutSec', "$ProbeTimeoutSec"
)
if (-not $Build) { $gateArgs += '-SkipBuild' }
if ($WithAssistant) { $gateArgs += '-WithAssistant' }
if ($NoLock) { $gateArgs += '-NoLock' }
if ($MarkerSource) { $gateArgs += @('-MarkerSource', $MarkerSource) }
if ($RepoRoot) { $gateArgs += @('-RepoRoot', $RepoRoot) }

Say "step 2/2: boot gate ($(if ($Build) { 'with build' } else { '-SkipBuild' }))"
& powershell -NoProfile -ExecutionPolicy Bypass -File $Gate @gateArgs 2>&1 |
    Tee-Object -Variable gateRaw |
    ForEach-Object { Write-Host "    $_" }
$gateCode = $LASTEXITCODE
$gateOut = @($gateRaw)

# ---------------------------------------------------------------------
# Step 3 -- publish.
# ---------------------------------------------------------------------
$runDir = Get-ChildItem -LiteralPath $stagingRoot -Directory -ErrorAction SilentlyContinue |
    Sort-Object Name -Descending | Select-Object -First 1
$sidecar = $null
if ($runDir) {
    $candidate = Join-Path $runDir.FullName 'boot-gate.cmd.txt'
    if (Test-Path -LiteralPath $candidate) {
        Copy-Item -LiteralPath $candidate -Destination (Join-Path $artifacts 'boot-gate.cmd.txt') -Force
        $sidecar = Join-Path $artifacts 'boot-gate.cmd.txt'
    }
    foreach ($name in @('serial.log', 'build.log')) {
        $p = Join-Path $runDir.FullName $name
        if (Test-Path -LiteralPath $p) { Copy-Item -LiteralPath $p -Destination (Join-Path $artifacts $name) -Force }
    }
}
$gateOut | Set-Content -LiteralPath (Join-Path $artifacts 'gate.log')

$verdict = 'HARNESS-FAIL'
$knownRed = ''
$base = ''
$branch = ''
$tree = ''
$image = ''
$logSha = ''
$freshness = 'unknown'
$staleAllowed = 'false'
$freshnessReason = ''
$verdictClass = 'unknown'
$verdictClassReason = ''
if ($sidecar) {
    $lines = Get-Content -LiteralPath $sidecar
    foreach ($l in $lines) {
        if ($l -match '^VERDICT: (.+)$') { $verdict = $Matches[1].Trim() }
        if ($l -match '^known_red=([^|]+)') { $knownRed = $Matches[1] }
        if ($l -match '^BASE: (.+)$') { $base = $Matches[1].Trim() }
        if ($l -match '^BRANCH: (.+)$') { $branch = $Matches[1].Trim() }
        if ($l -match '^TREE: (.+)$') { $tree = $Matches[1].Trim() }
        if ($l -match '^image_combined_sha256=(.+)$') { $image = $Matches[1].Trim() }
        if ($l -match '^log_sha256=(.+)$') { $logSha = $Matches[1].Trim() }
        if ($l -match '^freshness=(.+)$') { $freshness = $Matches[1].Trim() }
        if ($l -match '^freshness_reason=(.+)$') { $freshnessReason = $Matches[1].Trim() }
        if ($l -match '^stale_allowed=(.+)$') { $staleAllowed = $Matches[1].Trim() }
        if ($l -match '^verdict_class=(.+)$') { $verdictClass = $Matches[1].Trim() }
        if ($l -match '^verdict_class_reason=(.+)$') { $verdictClassReason = $Matches[1].Trim() }
    }
}
if ($gateCode -eq $EXIT_PASS) { $verdict = 'PASS' }
# A missing/unreadable sidecar left the default HARNESS-FAIL in place even
# when the gate's exit code says BOOT-FAIL -- the summary must not claim a
# harness failure the exit code contradicts. The exit code is authoritative.
if ($gateCode -eq $EXIT_BOOT_FAIL -and $verdict -eq 'HARNESS-FAIL') { $verdict = 'BOOT-FAIL' }
if ($gateCode -eq $EXIT_HARNESS_FAIL -and $verdictClass -ne 'unknown') { $verdict = "HARNESS-FAIL ($verdictClass)" }

$summary = @(
    "stamp=$stamp"
    "verdict=$verdict"
    "exit_code=$gateCode"
    "known_red=$(if ($knownRed) { $knownRed } else { 'none' })"
    "tolerated=false"
    # Did the artifacts this verdict describes actually match the sources?
    # A FRESH/STALE/UNKNOWN class on every published summary means a stale
    # verdict can never be mistaken for a current one.
    "freshness=$freshness"
    "stale_allowed=$staleAllowed"
    "freshness_reason=$freshnessReason"
    # OK | GUEST-SILENT | QEMU-EARLY-EXIT | TRANSPORT-FAIL | TRANSPORT-SILENT
    "verdict_class=$verdictClass"
    "verdict_class_reason=$verdictClassReason"
    "branch=$branch"
    "base=$base"
    "tree=$tree"
    "image_combined_sha256=$image"
    "serial_sha256=$logSha"
    "repo_root=$GateRoot"
    "mode=$(if ($Build) { 'build+boot' } else { 'boot-only(-SkipBuild)' })"
    "artifacts=$artifacts"
)
$summary | Set-Content -LiteralPath (Join-Path $artifacts 'summary.txt')

Say '--- summary ---'
$summary | ForEach-Object { Write-Host "    $_" }
Say "artifacts published: $artifacts"

switch ($gateCode) {
    0 { Say 'RESULT: PASS'; exit $EXIT_PASS }
    2 {
        if ($knownRed) {
            Say "RESULT: BOOT-FAIL -- KNOWN-RED $knownRed (tracked defect, still failing by design)"
        } else {
            Say 'RESULT: BOOT-FAIL'
        }
        exit $EXIT_BOOT_FAIL
    }
    default {
        Say "RESULT: HARNESS-FAIL (exit $gateCode)"
        exit $EXIT_HARNESS_FAIL
    }
}
