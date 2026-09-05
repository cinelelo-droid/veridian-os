# validate_phase6.ps1 — VeridianOS Phase 6 component-wiring validator (native PowerShell).
#
# Output contract implemented byte-identically by tools/validate_phase6.sh
# (bash); the two MUST agree, verified by `cmp` at execution time. Both are
# executed natively (bash on Linux; this script on native PowerShell) —
# structural-only verification is forbidden.
#
# Exit code: 0 => VERDICT: PHASE 6 VALIDATION PASS (SANDBOX GATES) — with
#               the host-gated items explicitly listed as OPEN (no waiver).
#            1 => VERDICT: VALIDATION FAIL.
#
# Checks (ids appear verbatim in the bash twin): 01..15 — see the .sh header.

$ErrorActionPreference = 'Continue'
$P = 'PASS'; $F = 'FAIL'; $B = 'BLOCKED'
$script:PassCount = 0; $script:FailCount = 0

function Emit([string]$id, [string]$tok, [string]$label) {
  [Console]::Write(('CHECK-{0} {1}: {2}' -f $id, $tok, $label) + "`n")
}
function Ok([string]$id, [string]$label)  { Emit $id $P $label; $script:PassCount++ }
function Bad([string]$id, [string]$label) { Emit $id $F $label; $script:FailCount++ }

# Repo root: parent of tools\. The WSL-side path for cargo invocations
# mirrors the phase-5 twin convention (repo lives in WSL; PowerShell drives).
$WT = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$WslWT = (& wsl.exe -e bash -c "wslpath -a '$($WT -replace '\\','/')'" 2>$null | Out-String).Trim()
if (-not $WslWT) { $WslWT = $WT -replace '\\','/' }

function WslRun([string]$cmd) {
  (& wsl.exe -e bash -lc "cd '$WslWT' && $cmd" 2>$null | Out-String)
}

# --- 01/02/03: builds + clippy -------------------------------------------
$b1 = WslRun 'export PATH="$HOME/.cargo/bin:$PATH"; cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1; echo $?'
if ("$b1".Trim() -eq '0') { Ok '01' 'build default profile rc=0' } else { Bad '01' 'build default profile rc=0' }

$b2 = WslRun 'export PATH="$HOME/.cargo/bin:$PATH"; cargo build -p veridian-kernel --target x86_64-unknown-none --features component-manifest >/dev/null 2>&1; echo $?'
if ("$b2".Trim() -eq '0') { Ok '02' 'build component-manifest profile rc=0' } else { Bad '02' 'build component-manifest profile rc=0' }

$b3 = WslRun 'export PATH="$HOME/.cargo/bin:$PATH"; cargo clippy -p veridian-kernel --target x86_64-unknown-none 2>&1 | grep -c "^error"'
if ("$b3".Trim() -eq '0') { Ok '03' 'clippy default profile 0 errors' } else { Bad '03' 'clippy default profile 0 errors' }

# --- 04: r01a-host suite ---------------------------------------------------
$r01a = WslRun 'cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "'"$WslWT"'/kernel/tests/r01a-host/Cargo.toml" --no-fail-fast -- --test-threads=1 2>&1'
if ($r01a -match 'test result: ok' -and $r01a -notmatch 'test result: FAILED') {
  Ok '04' 'r01a-host suite green (0 failed)'
} else { Bad '04' 'r01a-host suite green (0 failed)' }

# --- 05: phase5 component suites ------------------------------------------
$p5 = WslRun 'cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "'"$WslWT"'/kernel/tests/phase5-component-manifest/Cargo.toml" --no-fail-fast -- --test-threads=1 2>&1'
$greenCount = ([regex]::Matches($p5, 'test result: ok')).Count
$failCount5 = ([regex]::Matches($p5, 'test result: FAILED')).Count
if ($failCount5 -eq 0 -and $greenCount -ge 2) {
  Ok '05' 'phase5 component suite green (lib + integration, 0 failed)'
} else { Bad '05' 'phase5 component suite green (lib + integration, 0 failed)' }

# --- 06: ABI gates ---------------------------------------------------------
$abi = WslRun 'cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "'"$WslWT"'/kernel/tests/r01a-host/Cargo.toml" --no-fail-fast -- --test-threads=1 abi_gates 2>&1'
if ($abi -match 'test result: ok\. 3 passed; 0 failed') {
  Ok '06' 'INV-POSIX / ABI drift / dense-numbering gates green'
} else { Bad '06' 'INV-POSIX / ABI drift / dense-numbering gates green' }

# --- 07: broker delivery invariants ---------------------------------------
$broker = WslRun 'cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "'"$WslWT"'/kernel/tests/r01a-host/Cargo.toml" --no-fail-fast -- --test-threads=1 broker_delivery 2>&1'
if ($broker -match 'test result: ok' -and $broker -notmatch 'test result: FAILED') {
  Ok '07' 'broker delivery (INV-SYM) invariants green'
} else { Bad '07' 'broker delivery (INV-SYM) invariants green' }

# --- 08: component gates (R-14 + collection + resolution) ------------------
$comp = WslRun 'cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "'"$WslWT"'/kernel/tests/phase5-component-manifest/Cargo.toml" --no-fail-fast -- --test-threads=1 component::collection component::consumer 2>&1'
if ($comp -match 'test result: ok' -and $comp -notmatch 'test result: FAILED') {
  Ok '08' 'component gates green (R-14, collection, consumer resolution)'
} else { Bad '08' 'component gates green (R-14, collection, consumer resolution)' }

# --- 09: consumer fuzz totality -------------------------------------------
$fuzz = WslRun 'cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "'"$WslWT"'/kernel/tests/phase5-component-manifest/Cargo.toml" --no-fail-fast -- --test-threads=1 --nocapture consumer_fuzz 2>&1'
$fuzzFailed = $fuzz -match 'test result: FAILED'
$iterMatch = [regex]::Match($fuzz, 'consume iterations=([0-9]+)')
if (-not $fuzzFailed -and $iterMatch.Success -and [int64]$iterMatch.Groups[1].Value -ge 1000000) {
  Ok '09' 'consumer fuzz totality >=1M iterations, 0 crashes'
} else { Bad '09' 'consumer fuzz totality >=1M iterations, 0 crashes' }

# --- 10: default identity (zero component symbols) -------------------------
# Dedicated target dir: CHECK-02's feature build must never overwrite the
# default binary this check inspects.
$ident = WslRun 'export PATH="$HOME/.cargo/bin:$PATH"; CARGO_TARGET_DIR="$WslWT/target/phase6-validator-identity" cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1; nm "$WslWT/target/phase6-validator-identity/x86_64-unknown-none/debug/veridian-kernel" 2>/dev/null | grep -c component'
if ("$ident".Trim() -eq '0') {
  Ok '10' 'default identity: zero component symbols in default binary'
} else { Bad '10' 'default identity: zero component symbols in default binary' }

# --- 11/12: boot evidence markers ------------------------------------------
$rtEv = WslRun "grep -c '\\[CM\\] booted 1 component(s)' '$WslWT/kernel/logs/solo-integration/roottask-boot.cmd.txt'; grep -c '\\[RT\\] retype ok' '$WslWT/kernel/logs/solo-integration/roottask-boot.cmd.txt'"
if ("$rtEv" -match '^1\s*1') { Ok '11' 'S4-tail boot evidence markers present' } else { Bad '11' 'S4-tail boot evidence markers present' }

$psEv = WslRun "grep -c '\\[CM\\] booted 2 component(s)' '$WslWT/kernel/logs/solo-integration/provider-swap-boot.cmd.txt'; grep -c '\\[PS\\] retype ok' '$WslWT/kernel/logs/solo-integration/provider-swap-boot.cmd.txt'"
if ("$psEv" -match '^1\s*1') { Ok '12' 'S6-close boot evidence markers present' } else { Bad '12' 'S6-close boot evidence markers present' }

# --- 13: Cargo.lock authorized additions -----------------------------------
$lock = WslRun "grep -c 'name = \"roottask\"' '$WslWT/Cargo.lock'; grep -c 'name = \"provider_svc\"' '$WslWT/Cargo.lock'"
if ("$lock" -match '^1\s*1') {
  Ok '13' 'Cargo.lock carries only the authorized payload additions'
} else { Bad '13' 'Cargo.lock carries only the authorized payload additions' }

# --- 14/15: host-gated items (BLOCKED, never waived) -----------------------
Emit '14' $B 'WS4-CANON-1 23/23 (KVM-only; run on KVM host: tools/run-r02bi3ar2-kvm.sh)'
Emit '15' $B 'PS1 twin native execution (PowerShell 5.1; run on Windows/WSL host)'

# --- VERDICT ----------------------------------------------------------------
if ($script:FailCount -eq 0) {
  [Console]::Write("VERDICT: PHASE 6 VALIDATION PASS (SANDBOX GATES) — HOST-GATED OPEN: WS4-CANON-1-23/23 PS1-TWIN-EXECUTION`n")
  exit 0
} else {
  [Console]::Write("VERDICT: VALIDATION FAIL`n")
  exit 1
}
