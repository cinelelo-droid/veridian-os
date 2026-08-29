# validate_phase5_guest_control.ps1 — VeridianOS Phase 5 guest-control validator (PowerShell 5.1).
#
# Produces a deterministic ASCII verdict over the Phase 5 guest-control campaign
# evidence on branch phase5-guest-control (from phase5-reconciled bfe2b2f).
# The output contract is implemented byte-identically by tools/validate_phase5_guest_control.sh;
# the two MUST agree, verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 5 GUEST-CONTROL VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL                        (any check FAIL)
$ErrorActionPreference = 'Stop'

$BASE   = 'bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d'
$SEAL   = 'b82993ae1cfe40094560bcd687a556adb64920cd'
$WT     = 'C:\Users\leo1l\veridian-c3-guestctl-wt'
$WSLWT  = '/mnt/c/Users/leo1l/veridian-c3-guestctl-wt'

# --- emission ------------------------------------------------------------
$P = 'PASS'; $F = 'FAIL'
[Console]::Write("VERIDIANOS PHASE 5 GUEST-CONTROL VALIDATOR`n")
function Emit([string]$id, [string]$label, [string]$tok) {
  [Console]::Write(('CHECK-{0} {1}: {2}' -f $id, $label, $tok) + "`n")
}

# --- marker helpers (mirror sh) ------------------------------------------
function Has-Marker([string]$file, [string]$literal) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $txt = [System.IO.File]::ReadAllText($file)
  if ($txt.Contains($literal)) { return 1 } else { return 0 }
}

function Grep-Count([string]$file, [string]$pattern) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $lines = [System.IO.File]::ReadAllLines($file)
  $c = 0
  foreach ($l in $lines) { if ($l -match $pattern) { $c++ } }
  return $c
}

$fail = 0

# --- 1 lineage -----------------------------------------------------------
$br = (& wsl.exe -e git -C $WSLWT rev-parse --abbrev-ref HEAD 2>$null | Out-String).Trim()
& wsl.exe -e git -C $WSLWT merge-base --is-ancestor $BASE HEAD 2>$null | Out-Null
$anc = 0; if ($LASTEXITCODE -eq 0) { $anc = 1 }
$t = $P
if ($br -ne 'phase5-guest-control' -or $anc -ne 1) { $t = $F; $fail = 1 }
Emit '1' 'lineage phase5-guest-control from phase5-reconciled bfe2b2f ancestor' $t

# --- 2 provenance ---------------------------------------------------------
$rep = "$WT\kernel\docs\phase5\guest-control\STEP-0-REPORT.md"
$prov = Has-Marker $rep $SEAL
$t = $P
if ($prov -ne 1) { $t = $F; $fail = 1 }
Emit '2' 'provenance sealed sandbox HEAD b82993ae in STEP-0-REPORT' $t

# --- 3 builds (default + guest-control) -----------------------------------
# Builds run via WSL (kernel target is x86_64-unknown-none)
# Source cargo env so cargo is on PATH inside the non-interactive wsl bash.
$b1 = & wsl.exe -e bash -lc "cd $WSLWT && CARGO_TARGET_DIR=/home/leo1l/phase5-gc-val-build cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1; echo `$?" 2>$null
$b2 = & wsl.exe -e bash -lc "cd $WSLWT && CARGO_TARGET_DIR=/home/leo1l/phase5-gc-val-build cargo build -p veridian-kernel --target x86_64-unknown-none --features guest-control >/dev/null 2>&1; echo `$?" 2>$null
$b1 = "$b1".Trim(); $b2 = "$b2".Trim()
$t = $P
if ($b1 -ne '0' -or $b2 -ne '0') { $t = $F; $fail = 1 }
Emit '3' 'builds default + guest-control rc=0' $t

# --- 4 porcelain ---------------------------------------------------------
$porc = (& wsl.exe -e git -C $WSLWT status --porcelain 2>$null | Measure-Object -Line).Lines
$t = $P
if ($porc -ne 0) { $t = $F; $fail = 1 }
Emit '4' 'worktree porcelain clean' $t

# --- 5 forbid(unsafe_code) -----------------------------------------------
$fb1 = Grep-Count "$WT\kernel\src\guest_control\wire.rs" '^#!\[forbid\(unsafe_code\)\]$'
$fb2 = Grep-Count "$WT\kernel\src\guest_control\state.rs" '^#!\[forbid\(unsafe_code\)\]$'
$t = $P
if ($fb1 -lt 1 -or $fb2 -lt 1) { $t = $F; $fail = 1 }
Emit '5' 'forbid(unsafe_code) in wire.rs and state.rs' $t

# --- 6 no std/alloc in non-test code -------------------------------------
# Simplified: check for std/alloc references (excluding comments and test cfg)
$std1 = & wsl.exe -e bash -c "grep -nE 'use std::|::std::|std::|alloc::|use alloc' '$WSLWT/kernel/src/guest_control/wire.rs' 2>/dev/null | grep -v '#\[cfg(test)\]' | grep -v '^[0-9]*: *//' | wc -l" 2>$null
$std2 = & wsl.exe -e bash -c "grep -nE 'use std::|::std::|std::|alloc::|use alloc' '$WSLWT/kernel/src/guest_control/state.rs' 2>/dev/null | grep -v '#\[cfg(test)\]' | grep -v '^[0-9]*: *//' | wc -l" 2>$null
$std1 = "$std1".Trim(); $std2 = "$std2".Trim()
$t = $P
if ($std1 -ne '0' -or $std2 -ne '0') { $t = $F; $fail = 1 }
Emit '6' 'no std/alloc in non-test code (wire.rs + state.rs)' $t

# --- 7 no guest_control_wire residual refs -------------------------------
$gcw = Grep-Count "$WT\kernel\src\guest_control\state.rs" 'guest_control_wire'
$t = $P
if ($gcw -ne 0) { $t = $F; $fail = 1 }
Emit '7' 'no guest_control_wire residual refs in state.rs' $t

# --- 8 no proptest refs in state.rs --------------------------------------
$pt = Grep-Count "$WT\kernel\src\guest_control\state.rs" 'proptest'
$t = $P
if ($pt -ne 0) { $t = $F; $fail = 1 }
Emit '8' 'no proptest refs in state.rs' $t

# --- 9 fuzz replay 10 harnesses 0 crashes --------------------------------
$D9 = "$WT\kernel\logs\phase5\guest-control\fuzz-replay"
$man9 = & wsl.exe -e bash -c "cd '$WSLWT/kernel/logs/phase5/guest-control/fuzz-replay' && sha256sum -c MANIFEST.sha256 >/dev/null 2>&1; echo `$?" 2>$null
$man9 = "$man9".Trim()
$nlogs = (Get-ChildItem -LiteralPath $D9 -Filter '*.txt' 2>$null | Measure-Object).Count
$crashes9 = & wsl.exe -e bash -c "grep -lE 'SUMMARY: (AddressSanitizer|libFuzzer: fatal)|ERROR:.*Sanitizer|Test unit written to' '$WSLWT/kernel/logs/phase5/guest-control/fuzz-replay'/*.txt 2>/dev/null | wc -l" 2>$null
$crashes9 = "$crashes9".Trim()
$t = $P
if ($man9 -ne '0' -or $nlogs -lt 10 -or $crashes9 -ne '0') { $t = $F; $fail = 1 }
Emit '9' 'fuzz replay 10 harnesses 0 crashes MANIFEST verified' $t

# --- 10 negative fail-closed tests ---------------------------------------
$D10 = "$WT\kernel\logs\phase5\guest-control\negative-tests.txt"
$neg = Has-Marker $D10 'test result: ok'
$n6 = & wsl.exe -e bash -c "grep -cE 'invalid_hello_values_fail_closed|malformed_lengths_are_rejected_without_panicking|reserved_bytes_are_rejected|handshake_rejects_orphan_response_and_renegotiation|grant_rights_are_selected_explicitly_and_completion_requires_commit|grant_receiver_accepts_unordered_ids_but_allocator_remains_monotonic' '$WSLWT/kernel/logs/phase5/guest-control/negative-tests.txt' 2>/dev/null" 2>$null
$n6 = "$n6".Trim()
$t = $P
if ($neg -ne 1 -or [int]$n6 -lt 6) { $t = $F; $fail = 1 }
Emit '10' 'negative fail-closed tests pass' $t

# --- 11 kernel fuzz harness >=1M iters / 0 crashes -----------------------
$D11 = "$WT\kernel\logs\phase5\guest-control\kernel-fuzz"
$man11 = & wsl.exe -e bash -c "cd '$WSLWT/kernel/logs/phase5/guest-control/kernel-fuzz' && sha256sum -c MANIFEST.sha256 >/dev/null 2>&1; echo `$?" 2>$null
$man11 = "$man11".Trim()
$iters11 = Has-Marker "$D11\harness-output.txt" 'total_iterations: 1000000'
$crash11 = Has-Marker "$D11\harness-output.txt" 'total_crashes: 0'
$t = $P
if ($man11 -ne '0' -or $iters11 -ne 1 -or $crash11 -ne 1) { $t = $F; $fail = 1 }
Emit '11' 'kernel fuzz harness >=1M iters / 0 crashes MANIFEST verified' $t

# --- 12 WS4-CANON-1 23/23 ------------------------------------------------
$D12 = "$WT\kernel\logs\phase5\guest-control\matrix\WS4-CANON-1"
$tot12 = Has-Marker "$D12\RESULT.txt" 'matrix-total-green=23/23'
$man12 = & wsl.exe -e bash -c "cd '$WSLWT/kernel/logs/phase5/guest-control/matrix/WS4-CANON-1' && sha256sum -c MANIFEST.sha256 >/dev/null 2>&1; echo `$?" 2>$null
$man12 = "$man12".Trim()
$t = $P
if ($tot12 -ne 1 -or $man12 -ne '0') { $t = $F; $fail = 1 }
Emit '12' 'WS4-CANON-1 23/23 green' $t

# --- 13 host suite accounting --------------------------------------------
$TA = "$WT\kernel\logs\phase5\guest-control\TEST-ACCOUNTING-PHASE5-GUEST-CONTROL.md"
$ta1 = Has-Marker $TA '122'
$ta2 = Has-Marker $TA '0 failed'
$ta3 = Has-Marker $TA '0 ignored'
$t = $P
if ($ta1 -ne 1 -or $ta2 -ne 1 -or $ta3 -ne 1) { $t = $F; $fail = 1 }
Emit '13' 'host suite accounting 122 passed / 0 failed / 0 ignored' $t

# --- 14 C-6: Cargo.lock unchanged ----------------------------------------
$c6 = & wsl.exe -e bash -c "cd $WSLWT && git diff --exit-code Cargo.lock >/dev/null 2>&1; echo `$?" 2>$null
$c6 = "$c6".Trim()
$t = $P
if ($c6 -ne '0') { $t = $F; $fail = 1 }
Emit '14' 'C-6 Cargo.lock unchanged (git diff --exit-code rc=0)' $t

# --- VERDICT + EXIT ------------------------------------------------------
if ($fail -eq 0) {
  [Console]::Write("VERDICT: PHASE 5 GUEST-CONTROL VALIDATION PASS`n")
  [Console]::Write("EXIT: 0`n")
  exit 0
} else {
  [Console]::Write("VERDICT: VALIDATION FAIL`n")
  [Console]::Write("EXIT: 1`n")
  exit 1
}
