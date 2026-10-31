# VeridianOS - Lane-06 replay harness: scripted-shell response-tear matcher
#
# Regression test for the ci-boot-smoke.ps1 -ScriptedShell reply matcher --
# the fix for residual-premerge-N10 run03 ('Available comma'/'nds:' torn
# literal) and the orchestrator's 'run no_such_component' tear (host
# injection-annotation '32:117,430s: run ...' bisecting the 'hint:' line).
#
# Method: the REAL matcher functions are lifted out of
# tools/ci-boot-smoke.ps1 via the PowerShell AST (FunctionDefinitionAst
# extents -> Invoke-Expression), so the code under test is byte-identical
# to what the gate runs. The same ParseFile call doubles as the
# parse-clean check (any parse error aborts the suite).
#
# Fixtures replay post-injection serial windows in raw wire shape
# ('\r\r\n' from the Windows chardev-logfile quirk):
#   A. REAL torn window sliced verbatim out of
#      kernel/logs/lane06/determinism/residual-premerge-N10/run03/
#      boot-smoke.serial.log -- the 'help' response whose expected literal
#      'Available commands:' was split by 15 racing printk lines.
#   B. Orchestrator-shaped 'run no_such_component' window: expected
#      literal torn inside BOTH candidate response lines + the host
#      injection annotation glued mid-'hint:'.
#   C. Lane-06 local shape: 'run nosuch' -> 'not found' split by a
#      complete [init-tx] record.
#   D. Noise-glued prompt: 'veri' + [SCHED] record + 'dian> ' rejoins
#      through normalization.
#   E. run05-shaped prompt bisected by an UNterminated split
#      ('veridia' + '\n' + 'veridian> ') -- Test-ShellPrompt fallback.
#   N1..N5 negatives: missing response, truncated response, non-noise gap
#      ('bound'/'found' coincidence guard), >1024-byte gap (bounded
#      contract), out-of-order fragments.
#
# For every positive fixture the PRE-FIX matcher (raw '\r'-strip + strict
# IndexOf) is also evaluated to prove the failure reproduced and the fix
# is the delta.
#
# Exit code: 0 = all assertions held; 1 = at least one failed.
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-shell-reply-match.ps1

[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"
$ToolsDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$ProjectRoot = Split-Path -Parent $ToolsDir
$gateScript = Join-Path $ToolsDir "ci-boot-smoke.ps1"

# -- Parse gate script; lift the matcher functions (also the parse check) --
$tokens = $null; $errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile(
    $gateScript, [ref]$tokens, [ref]$errors)
if ($errors -and $errors.Count -gt 0) {
    foreach ($e in $errors) { Write-Host "PARSE-ERROR: $($e.Message) @ $($e.Extent.StartLineNumber)" }
    exit 1
}
$wanted = @('ConvertTo-ShellReplyView', 'Test-NoiseOnlyGap',
            'Find-ShellResponseEnd', 'Test-ShellPrompt')
$defs = $ast.FindAll({ param($n)
        $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
        ($wanted -contains $n.Name) }, $true)
if ($defs.Count -ne $wanted.Count) {
    Write-Host "INFRA: expected $($wanted.Count) matcher functions in $gateScript, found $($defs.Count)"
    exit 1
}
foreach ($d in $defs) { Invoke-Expression $d.Extent.Text }

$pass = 0; $fail = 0
function Check([string]$Name, [bool]$Cond, [string]$Detail = "") {
    if ($Cond) { $script:pass++; Write-Host "  PASS  $Name" -ForegroundColor Green }
    else { $script:fail++; Write-Host "  FAIL  $Name  $Detail" -ForegroundColor Red }
}

# Pre-fix matcher: exactly what the gate did before this change.
function Find-OldStyle {
    param([string]$RawWindow, [string]$Expected)
    $reply = $RawWindow.Replace("`r", "")
    $at = $reply.IndexOf($Expected, [System.StringComparison]::Ordinal)
    if ($at -lt 0) { return $false }
    return (Test-ShellPrompt $reply ($at + $Expected.Length))
}

# New matcher: normalize then tolerant find then prompt probe.
function Find-NewStyle {
    param([string]$RawWindow, [string]$Expected)
    $reply = ConvertTo-ShellReplyView $RawWindow
    $end = Find-ShellResponseEnd $reply $Expected
    if ($end -lt 0) { return $false }
    return (Test-ShellPrompt $reply $end)
}

$LF = "`r`r`n"   # Windows chardev-logfile line ending (raw wire shape)

Write-Host "== lane06 response-tear matcher replay ==" -ForegroundColor Cyan
Write-Host "gate script: $gateScript"

# -- Fixture A: REAL run03 torn 'help' window --------------------------
$run03 = Join-Path $ProjectRoot (
    "kernel\logs\lane06\determinism\residual-premerge-N10\run03\boot-smoke.serial.log")
if (Test-Path -LiteralPath $run03 -PathType Leaf) {
    $raw = [System.IO.File]::ReadAllText($run03)
    $firstComma = $raw.IndexOf('Available comma')
    $tornComma  = $raw.IndexOf('Available comma', $firstComma + 1)
    if ($tornComma -lt 0) { throw "INFRA: run03 log lacks the torn 'Available comma'" }
    $winStart = $raw.LastIndexOf('veridian> ', $tornComma)
    # The real re-prompt is glued inside 'f from initramfsveridian> ' at the
    # end of the torn help body -- an earlier 'veridian> ' substring exists
    # inside the '[init] Interactive shell is live: veridian> prompt...'
    # noise line, so anchor on the glued shape instead.
    $promptAt = $raw.IndexOf('initramfsveridian> ', $tornComma)
    if ($promptAt -ge 0) { $promptAt += 'initramfs'.Length }
    if ($winStart -lt 0 -or $promptAt -lt 0) { throw "INFRA: run03 window bounds not found" }
    $windowA = $raw.Substring($winStart, ($promptAt + 10) - $winStart)
    Write-Host ("fixture A: run03 real window {0}..{1} ({2} bytes)" -f $winStart, ($promptAt + 10), $windowA.Length)

    Check "A.old-misses   (strict IndexOf cannot see torn literal)" `
        (-not (Find-OldStyle $windowA 'Available commands:'))
    Check "A.new-matches  (noise strip rejoins 'Available comma'+'nds:')" `
        (Find-NewStyle $windowA 'Available commands:')
} else {
    Write-Host "  SKIP  fixture A -- $run03 not present" -ForegroundColor Yellow
}

# -- Fixture B: orchestrator 'run no_such_component' tear ----------------
# Guest answered correctly; BOTH candidate copies of the literal are torn
# and the host injection annotation '32:117,430s: run no_such_component'
# is glued mid-'hint:' line -- the reported wart, one layer deeper than
# 3a42bd3's prompt bisection.
$windowB =
    "veridian> run no_such_component$LF" +
    "[spawn-srv] request w0=1$LF" +
    "[spawn-srv] component not f32:117,430s: run no_such_component$LF" +
    "ound in initramfs registry$LF" +
    "run: requesting init spawn for 'no_such_component'...$LF" +
    "run: component not found in initramf[SCHED] Created managed user thread `"tcb-child`" idx=18, stack_top=0xffffffff80aa41c0$LF" +
    "s registry$LF" +
    "  hint: 'ls' lists initramfs contents$LF" +
    "veridian> "
Check "B.old-misses   (both literal copies torn -> strict fails)" `
    (-not (Find-OldStyle $windowB 'not found in initramfs registry'))
Check "B.new-matches  (annotation + [SCHED] records stripped)" `
    (Find-NewStyle $windowB 'not found in initramfs registry')

# -- Fixture C: lane06 local 'not found' tear ---------------------------
$windowC =
    "veridian> run nosuch$LF" +
    "run: requesting init spawn for 'nosuch'...$LF" +
    "not f[init-tx] ipc cap transfer send OK$LF" +
    "ound$LF" +
    "veridian> "
Check "C.old-misses   ('not found' torn by [init-tx] record)" `
    (-not (Find-OldStyle $windowC 'not found'))
Check "C.new-matches  (bisection rejoined)" `
    (Find-NewStyle $windowC 'not found')

# -- Fixture D: prompt itself torn by a COMPLETE noise record ------------
$windowD =
    "veridian> mem$LF" +
    "System Telemetry Statistics:$LF" +
    "  Context Switches: 1074$LF" +
    "veri[SCHED] Created managed user thread `"tcb-child`" idx=16, stack_top=0xffffffff80aa41c0$LF" +
    "dian> "
Check "D.new-matches  (prompt rejoined through normalization)" `
    (Find-NewStyle $windowD 'System Telemetry Statistics:')

# -- Fixture E: prompt bisected by UNterminated noise (run05 shape) ------
# '[SYSCALL] ...' fragment landed without its newline before 'dian> '
# resumed -- normalization cannot strip it (no '\n'), so this exercises
# Test-ShellPrompt's own bounded-bisection path on the cleaned view.
$windowE =
    "veridian> mem$LF" +
    "System Telemetry Statistics:$LF" +
    "veri[SYSCALL] SYS_TCB_RESUME: thread is not susp" +
    "dian> "
Check "E.new-matches  (prompt split fallback, unterminated noise)" `
    (Find-NewStyle $windowE 'System Telemetry Statistics:')
# run05's other shape: 'veridia' + bare newline + 'veridian> '
$windowE2 =
    "veridian> mem$LF" +
    "System Telemetry Statistics:$LF" +
    "veridia$LF" +
    "veridian> "
Check "E2.new-matches (prompt split across bare newline)" `
    (Find-NewStyle $windowE2 'System Telemetry Statistics:')

# -- Negatives ------------------------------------------------------------
$wN1 = "veridian> run nosuch$LF" + "veridian> "                      # silent
Check "N1.absent-response rejected" `
    (-not (Find-NewStyle $wN1 'not found'))

$wN2 = "veridian> run nosuch$LF" +
       "run: component not found in initramf$LF" + "veridian> "     # truncated
Check "N2.truncated-response rejected ('s registry' never lands)" `
    (-not (Find-NewStyle $wN2 'not found in initramfs registry'))

$wN3 = "veridian> run nosuch$LF" +
       "not f$LF" + "[init] ok$LF" + "around bound$LF" + "veridian> "
Check "N3.non-noise gap rejected ('ound' in around/bound is not a tear)" `
    (-not (Find-NewStyle $wN3 'not found'))

# >1024-byte interposition: the bound applies to the UNTERMINATED-noise
# path (newline-terminated records are stripped outright -- a 1.6KB tear of
# complete printk lines is legitimately rejoined, as fixture A proves at
# 942B). Here the noise run never terminates, so only the bound rejects it.
$wN4a = "veridian> run nosuch$LF" + "not f" + "[init] " + ("x" * 1200) + "ound"
Check "N4.gap-over-1024 rejected (bounded contract)" `
    (-not (Find-NewStyle $wN4a 'not found'))

$wN5 = "veridian> run nosuch$LF" + "ound$LF" + "not f$LF" + "veridian> "
Check "N5.out-of-order fragments rejected" `
    (-not (Find-NewStyle $wN5 'not found'))

# Unterminated noise glued mid-literal: printk record never completed --
# the fragments must NOT match yet (fail-closed until the line lands)...
$wN6 = "veridian> help$LF" + "Available comma[init] WARNING: Shell out"
Check "N6.unterminated-noise waits (no premature match)" `
    (-not ((Find-ShellResponseEnd (ConvertTo-ShellReplyView $wN6) 'Available commands:') -ge 0))
# ...and once the record completes and the suffix lands, it matches.
$wN6b = $wN6 + "put consumed by console-srv$LF" + "nds:$LF" + "veridian> "
Check "N6b.completed-record matches ('comma'+'nds:' rejoin)" `
    (Find-NewStyle $wN6b 'Available commands:')

Write-Host "------------------------------------------------------------"
Write-Host ("result: {0} passed, {1} failed" -f $pass, $fail) `
    -ForegroundColor $(if ($fail -eq 0) { "Green" } else { "Red" })
exit $(if ($fail -eq 0) { 0 } else { 1 })
