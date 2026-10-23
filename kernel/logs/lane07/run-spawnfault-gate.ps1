# Lane-07 focused spawn_fault supervisor-reap gate.
#
# Boots the existing target\esp image straight to the interactive
# shell (2 markers, ~50 s), then drives ONLY the faulted-reap proof:
#   run spawn_fault -> component spawned (ud2 -> Faulted park)
#   tasks           -> spawn_fault row live
#   mem / ps        -> wall-time for FAULT_REAP_GRACE (~1 s) + sweep
#   tasks           -> 'last: spawn_fault faulted' epitaph
#
# Exists because the full run-gate battery (85 shell steps) is
# contention-fragile on the shared CI host; the lifecycle proofs live
# in run-gate.ps1's 40-marker chain.

param(
    [switch]$SkipBuild
)
$ErrorActionPreference = "Stop"
# kernel\logs\lane07\run-spawnfault-gate.ps1 -> four parents = repo root
$repo = Split-Path -Parent (Split-Path -Parent (
        Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)))

& (Join-Path $repo "tools\ci-boot-smoke.ps1") `
    -SkipBuild:$SkipBuild `
    -QemuTimeoutSec 420 `
    -LockTimeoutSec 1800 `
    -ScriptedShell `
    -ExtraShellSteps @(
        'echo l07-shell-alive=>l07-shell-alive',
        ('run spawn_fault=>component spawned ' + [char]39 + 'spawn_fault' + [char]39),
        'tasks=>spawn_fault',
        'mem=>',
        'ps=>',
        'tasks=>last: spawn_fault faulted'
    ) `
    -Markers @(
        '[BOOT] VeridianOS Bootloader',
        '[init] Interactive shell is live'
    )
exit $LASTEXITCODE
