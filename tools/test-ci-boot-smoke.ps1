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
      fail-empty-serial.log        zero-byte capture               -> 2
      fail-missing-exit-verdict    one P4 leg removed               -> 2
      fail-spine-out-of-order      all markers present, order bad   -> 2
      kernel/logs/g8/...           a REAL early-boot capture with
                                   no userland/prompt              -> 2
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
    @{ Name = 'fail-empty-serial';       Log = (Join-Path $FixtureDir 'fail-empty-serial.log');          Expect = 2; Why = 'empty serial log must be SERIAL-EMPTY BOOT-FAIL' }
    @{ Name = 'fail-missing-exit-verdict'; Log = (Join-Path $FixtureDir 'fail-missing-exit-verdict.log'); Expect = 2; Why = 'pid-bound run exit verdict removed' }
    @{ Name = 'fail-spine-out-of-order'; Log = (Join-Path $FixtureDir 'fail-spine-out-of-order.log');     Expect = 2; Why = 'all markers present, spine order violated' }
    @{ Name = 'fail-reg-timeout-not-observed'; Log = (Join-Path $FixtureDir 'known-red-registry.log');   Expect = 2; Why = 'S10 FAIL must classify as BOOT-FAIL, never error the gate' }
    @{ Name = 'fail-reg-no-diag';        Log = (Join-Path $FixtureDir 'fail-reg-orphan.log');             Expect = 2; Why = 'S10 FAIL without its diag companion still fails' }
    @{ Name = 'real-early-boot-capture'; Log = (Join-Path $ProjectRoot 'kernel/logs/g8/timeout-bound/serial.log'); Expect = 2; Why = 'real capture, no userland/prompt (honest FAIL)' }
    @{ Name = 'missing-log';             Log = (Join-Path $FixtureDir 'no-such-file.log');            Expect = 3; Why = 'unreadable log must be HARNESS-FAIL' }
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
    $firstFail = ''
    foreach ($l in $out) { if ("$l" -match 'first failing marker: (.+)$') { $firstFail = $Matches[1]; break } }
    $rows += [pscustomobject]@{
        Case = $c.Name; Expect = $c.Expect; Actual = $code; Verdict = $verdict
        Why = $c.Why; FirstFailure = $firstFail
    }
    if ($ShowOutput) { $out | ForEach-Object { Write-Host "      $_" } }
}

Write-Host ''
Write-Host '=== ci-boot-smoke self-test ==='
$rows | Format-Table -AutoSize -Property Case, Expect, Actual, Verdict, Why | Out-String -Width 200 | Write-Host
foreach ($r in $rows) {
    if ($r.FirstFailure) { Write-Host ("  {0}: first failing marker -> {1}" -f $r.Case, $r.FirstFailure) }
}

if ($bad -eq 0) {
    Write-Host "SELFTEST: PASS ($($rows.Count)/$($rows.Count) cases produced the expected exit code)" -ForegroundColor Green
    exit 0
}
Write-Host "SELFTEST: FAIL ($bad of $($rows.Count) cases produced an unexpected exit code)" -ForegroundColor Red
exit 1
