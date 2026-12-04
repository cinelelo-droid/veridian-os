<#
.SYNOPSIS
    test-ci-boot-smoke.ps1 — self-test for tools/ci-boot-smoke.ps1.

.DESCRIPTION
    Validates the GATE, not the OS. Runs the assertion engine offline
    (-Mode Assert) over a fixed case set and checks the exact exit code
    each case must produce:

        0  PASS        full ordered chain present
        2  BOOT-FAIL   a leg missing, or the spine out of order
        3  HARNESS-FAIL bad invocation / unreadable log

    Cases (all offline: no build, no QEMU, no network):
      pass-claimed-console.log     every marker, claimed mode      -> 0
      fail-missing-exit-verdict    one P4 leg removed               -> 2
      fail-spine-out-of-order      all markers present, order bad   -> 2
      kernel/logs/g8/...           a REAL early-boot capture with
                                   no userland/prompt              -> 2
      known-red-registry.log       S10=FAIL + its diag companion
                                   -> 2 AND classified KNOWN-RED (never a pass)
      fail-d3-vfs-read-range.log   the [D3] vfs-read-range FAIL, owned by
                                   another lane -> 2, NOT classified
      fail-reg-orphan.log          the same forbidden line WITHOUT its
                                   diag companion -> 2, NOT classified
                                   (guards against widening the entry)
      (a nonexistent path)         proves HARNESS-FAIL              -> 3

    Exit 0 when every case matches its expected code, 1 otherwise.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\test-ci-boot-smoke.ps1
#>
[CmdletBinding()]
param([switch]$ShowOutput)   # -Verbose is a CmdletBinding common parameter; keep ours distinct

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

$ScriptDir = Split-Path -Parent $PSCommandPath
$ProjectRoot = Split-Path -Parent $ScriptDir
$Gate = Join-Path $ProjectRoot 'tools/ci-boot-smoke.ps1'
$FixtureDir = Join-Path $ProjectRoot 'tools/testdata/ci-boot-smoke'
$RunsRoot = Join-Path $ProjectRoot 'target/runs/ci-boot-selftest'

if (-not (Test-Path -LiteralPath $Gate)) { Write-Host "missing gate: $Gate" -ForegroundColor Red; exit 1 }

$cases = @(
    @{ Name = 'canonical-healthy';       Log = (Join-Path $FixtureDir 'pass-claimed-console.log');        Expect = 0; Why = 'S10 PASS + full SEC-02 signature' }
    @{ Name = 'fail-missing-exit-verdict'; Log = (Join-Path $FixtureDir 'fail-missing-exit-verdict.log'); Expect = 2; Why = 'pid-bound run exit verdict removed' }
    @{ Name = 'fail-spine-out-of-order'; Log = (Join-Path $FixtureDir 'fail-spine-out-of-order.log');     Expect = 2; Why = 'all markers present, spine order violated' }
    @{ Name = 'real-early-boot-capture'; Log = (Join-Path $ProjectRoot 'kernel/logs/g8/timeout-bound/serial.log'); Expect = 2; Why = 'real capture, no userland/prompt (honest FAIL)' }
    @{ Name = 'known-red-registry';      Log = (Join-Path $FixtureDir 'known-red-registry.log');          Expect = 2; Tag = 'KNOWN-RED';  Why = 'S10=FAIL with its diag companion: classified, still fails' }
    @{ Name = 'fail-reg-orphan';         Log = (Join-Path $FixtureDir 'fail-reg-orphan.log');             Expect = 2; Tag = 'UNCLASSIFIED'; Why = 'S10=FAIL without its companion stays unclassified' }
    @{ Name = 'd3-vfs-read-range';       Log = (Join-Path $FixtureDir 'fail-d3-vfs-read-range.log');      Expect = 2; Tag = 'UNCLASSIFIED'; Why = '[D3] FAIL stays OUT of the known-red table' }
    @{ Name = 'sec02-wrong-order';       Log = (Join-Path $FixtureDir 'sec02-wrong-order.log');           Expect = 2; Tag = 'SEC02-FAIL'; Why = 'token only AFTER the verdict line' }
    @{ Name = 'sec02-armed-only';        Log = (Join-Path $FixtureDir 'sec02-armed-only.log');            Expect = 2; Tag = 'SEC02-FAIL'; Why = 'armed line present, refusal leg missing' }
    @{ Name = 'sec02-opt-out';           Log = (Join-Path $FixtureDir 'pass-claimed-console.log');        Expect = 0; Tag = 'SEC02-SKIP'; Args = @('-SkipSec02Signature'); Why = 'explicit opt-out reports SKIP, never a pass' }
    @{ Name = 'missing-log';             Log = (Join-Path $FixtureDir 'no-such-file.log');                Expect = 3; Why = 'unreadable log must be HARNESS-FAIL' }
)

$rows = @()
$bad = 0
foreach ($c in $cases) {
    if (-not (Test-Path -LiteralPath $c.Log) -and $c.Expect -ne 3) {
        Write-Host ("  SKIP {0} (fixture absent: {1})" -f $c.Name, $c.Log) -ForegroundColor Yellow
        continue
    }
    $caseArgs = @('-Mode', 'Assert', '-Log', $c.Log, '-RunRoot', $RunsRoot)
    if ($c.ContainsKey('Args')) { $caseArgs += $c.Args }
    $out = & powershell -NoProfile -ExecutionPolicy Bypass -File $Gate @caseArgs 2>&1
    $code = $LASTEXITCODE
    $verdict = 'MISMATCH'
    if ($code -eq $c.Expect) { $verdict = 'ok' } else { $bad++ }

    # Exit code alone cannot tell "known-red, tracked" from "known-red
    # wrongly widened" from "brand new failure" -- assert the tag too.
    $tag = if ($c.ContainsKey('Tag')) { $c.Tag } else { $null }
    if ($tag) {
        $joint = $out -join "`n"
        $tagRules = @{
            'KNOWN-RED'  = { ($joint -match 'KNOWN-RED \(tracked defect') -and ($joint -match 'tolerated=false|NOT tolerated') }
            # Unclassified: a MISSING forbidden row, and no known-red claim.
            # Unclassified: a hard P6/P0 failure row, and no known-red claim.
            'UNCLASSIFIED' = { ($joint -match '\[FAIL\] P6 declared diagnostics|MISSING +P0-forbidden') -and ($joint -notmatch 'KNOWN-RED \(tracked defect') }
            'SEC02-OK'   = { $joint -match '\[OK  \] P5 SEC-02 signature +1/1' }
            'SEC02-FAIL' = { $joint -match '\[FAIL\] P5 SEC-02 signature' }
            # Flag off must say SKIP, and must never render as OK/FAIL.
            'SEC02-SKIP' = { ($joint -match '\[SKIP\] P5 SEC-02 signature') -and ($joint -notmatch '\[OK  \] P5 SEC-02') }
        }
        if (-not $tagRules.ContainsKey($tag)) { throw "unknown tag rule: $tag" }
        if (-not (& $tagRules[$tag])) { $verdict = 'TAG-MISMATCH'; $bad++; $code = "$code/tag" }
    }
    $firstFail = ''
    foreach ($l in $out) { if ("$l" -match 'first failing marker: (.+)$') { $firstFail = $Matches[1]; break } }
    $rows += [pscustomobject]@{
        Case = $c.Name; Expect = $c.Expect; Tag = $(if ($tag) { $tag } else { '-' })
        Actual = $code; Verdict = $verdict; Why = $c.Why; FirstFailure = $firstFail
    }
    if ($ShowOutput) { $out | ForEach-Object { Write-Host "      $_" } }
}

Write-Host ''
Write-Host '=== ci-boot-smoke self-test ==='
$rows | Format-Table -AutoSize -Property Case, Expect, Tag, Actual, Verdict | Out-String -Width 200 | Write-Host
foreach ($r in $rows) {
    if ($r.FirstFailure) { Write-Host ("  {0}: first failing marker -> {1}" -f $r.Case, $r.FirstFailure) }
}

if ($bad -eq 0) {
    Write-Host "SELFTEST: PASS ($($rows.Count)/$($rows.Count) cases produced the expected exit code)" -ForegroundColor Green
    exit 0
}
Write-Host "SELFTEST: FAIL ($bad of $($rows.Count) cases produced an unexpected exit code)" -ForegroundColor Red
exit 1
