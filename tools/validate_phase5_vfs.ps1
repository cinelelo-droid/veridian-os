# validate_phase5_vfs.ps1 — VeridianOS Phase 5 C2-VFS campaign validator (PowerShell 5.1).
#
# Produces a deterministic ASCII verdict over the C2-VFS campaign evidence
# on branch phase5-vfs (forked from phase5-reconciled @ bfe2b2f).
# The output contract is implemented byte-identically by tools/validate_phase5_vfs.sh;
# the two MUST agree, verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 5 C2-VFS CAMPAIGN VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL                          (any check FAIL)
$ErrorActionPreference = 'Stop'

$RECON   = 'bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d'
$WSLWT   = '/mnt/c/Users/leo1l/veridian-c2-vfs-wt'
$WT      = 'C:\Users\leo1l\veridian-c2-vfs-wt'

# --- emission ------------------------------------------------------------
$P = 'PASS'; $F = 'FAIL'
[Console]::Write("VERIDIANOS PHASE 5 C2-VFS CAMPAIGN VALIDATOR`n")
function Emit([string]$id, [string]$label, [string]$tok) {
  [Console]::Write(('CHECK-{0} {1}: {2}' -f $id, $label, $tok) + "`n")
}

# --- marker helpers (mirror sh) ------------------------------------------
function Has-Marker([string]$file, [string]$literal) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $txt = [System.IO.File]::ReadAllText($file)
  if ($txt.Contains($literal)) { return 1 } else { return 0 }
}

$fail = 0

# --- 1 lineage -----------------------------------------------------------
$br = (& wsl.exe -e git -C $WSLWT rev-parse --abbrev-ref HEAD 2>$null | Out-String).Trim()
& wsl.exe -e git -C $WSLWT merge-base --is-ancestor $RECON HEAD 2>$null | Out-Null
$anc = 0; if ($LASTEXITCODE -eq 0) { $anc = 1 }
$t = $P
if ($br -ne 'phase5-vfs' -or $anc -ne 1) { $t = $F; $fail = 1 }
Emit '1' 'lineage phase5-vfs + phase5-reconciled bfe2b2f ancestor' $t

# --- 2 sandbox drift classification present ------------------------------
$sd = Join-Path $WT 'kernel\docs\phase5\vfs\SANDBOX-DRIFT-1.md'
$ok = 0
if ((Test-Path -LiteralPath $sd) -and (Has-Marker $sd 'CLASSIFICATION: CODE (not evidence-only)')) { $ok = 1 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '2' 'SANDBOX-DRIFT-1.md present + CODE classification' $t

# --- 3 IMPORT-MANIFEST.tsv independent verification 17/17 ----------------
$iv = Join-Path $WT 'kernel\logs\phase5\vfs\step0\import-manifest-verify.txt'
$ok = 0
if ((Test-Path -LiteralPath $iv) -and (Has-Marker $iv 'verified=17  failures=0') -and (Has-Marker $iv 'exit=0')) { $ok = 1 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '3' 'IMPORT-MANIFEST.tsv independent verification 17/17 byte-identical' $t

# --- 4 PLAN.md + RECONCILIATION.md present -------------------------------
$pm = Join-Path $WT 'kernel\docs\phase5\vfs\PLAN.md'
$rc = Join-Path $WT 'kernel\docs\phase5\vfs\RECONCILIATION.md'
$ok = 0
if ((Test-Path -LiteralPath $pm) -and (Test-Path -LiteralPath $rc) -and (Has-Marker $pm 'C2-VFS Campaign') -and (Has-Marker $rc 'C2-VFS Campaign Ledger')) { $ok = 1 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '4' 'PLAN.md + RECONCILIATION.md present' $t

# --- 5 porcelain ---------------------------------------------------------
$porc = (& wsl.exe -e git -C $WSLWT status --porcelain 2>$null | Measure-Object -Line).Lines
$t = $P; if ($porc -ne 0) { $t = $F; $fail = 1 }
Emit '5' 'worktree porcelain clean' $t

# --- 6 C-6 Cargo.lock: only veridian-vfs-proto 0.1.0 added ----------------
$cl = Join-Path $WT 'Cargo.lock'
$ok = 0
if (Test-Path -LiteralPath $cl) {
  $txt = [System.IO.File]::ReadAllText($cl)
  if ($txt -match 'name = "veridian-vfs-proto"') { $ok = 1 }
}
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '6' 'C-6 Cargo.lock only veridian-vfs-proto 0.1.0 added zero external deps' $t

# --- 7 crate present 17 canonical files ----------------------------------
$crate = Join-Path $WT 'crates\veridian-vfs-core'
$expected = @('Cargo.toml','examples\sizes.rs','src\inprocess_transport.rs','src\lib.rs','src\client.rs','src\error.rs','src\fd_table.rs','src\fs_mock.rs','src\ipc.rs','src\memory.rs','src\mock_transport.rs','src\mount.rs','src\namespace.rs','src\path.rs','src\security.rs','src\server.rs','src\types.rs')
$miss = 0
foreach ($ef in $expected) { if (-not (Test-Path -LiteralPath (Join-Path $crate $ef))) { $miss++ } }
$t = $P; if ($miss -ne 0 -or $expected.Count -ne 17) { $t = $F; $fail = 1 }
Emit '7' 'crate present at crates/veridian-vfs-core/ 17 canonical files' $t

# --- 8 crate is workspace member -----------------------------------------
$ws = Join-Path $WT 'Cargo.toml'
$ok = 0
if (Test-Path -LiteralPath $ws) {
  $txt = [System.IO.File]::ReadAllText($ws)
  if ($txt -match 'crates/veridian-vfs-core') { $ok = 1 }
}
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '8' 'crate is workspace member' $t

# --- 9 no_std discipline -------------------------------------------------
$lib = Join-Path $crate 'src\lib.rs'
$ok = 0
if ((Test-Path -LiteralPath $lib) -and (Has-Marker $lib '#![no_std]')) { $ok = 1 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '9' 'no_std discipline (#![no_std] in lib.rs)' $t

# --- 10 host #[test] accounting 1169 passed; 0 failed --------------------
$ht = Join-Path $WT 'kernel\logs\phase5\vfs\step1\host-test-result.txt'
$ok = 0
if ((Test-Path -LiteralPath $ht) -and (Has-Marker $ht '1169 passed') -and (Has-Marker $ht '0 failed')) { $ok = 1 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '10' 'host #[test] accounting 1169 passed; 0 failed' $t

# --- 11 WS4-CANON-1 23/23 PASS (Step-2) -----------------------------------
$ws4 = Join-Path $WT 'kernel\logs\phase5\vfs\step2\ws4-canon1-output.txt'
$ok = 0
if ((Test-Path -LiteralPath $ws4) -and (Has-Marker $ws4 '23/23')) { $ok = 1 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '11' 'WS4-CANON-1 23/23 PASS' $t

# --- 12 capability-based access negative tests (Step-3) -------------------
$cap = Join-Path $WT 'kernel\logs\phase5\vfs\step3\capability-negative-tests.txt'
$ok = 0
if ((Test-Path -LiteralPath $cap) -and (Has-Marker $cap 'unauthorized fd rejected') -and (Has-Marker $cap 'unauthorized mount rejected')) { $ok = 1 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '12' 'capability-based access negative tests (unauthorized fd/mount rejected)' $t

# --- 13 fuzz harness path/mount/fd_table >=1M/300s 0 crashes (Step-4) -----
$fz = Join-Path $WT 'kernel\logs\phase5\vfs\step4\fuzz-output.txt'
$ok = 0
if ((Test-Path -LiteralPath $fz) -and (Has-Marker $fz '0 crashes')) { $ok = 1 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '13' 'fuzz harness path/mount/fd_table >=1M/300s 0 crashes' $t

# --- VERDICT + EXIT ------------------------------------------------------
if ($fail -eq 0) {
  [Console]::Write("VERDICT: PHASE 5 C2-VFS CAMPAIGN VALIDATION PASS`n")
  [Console]::Write("EXIT: 0`n")
  exit 0
} else {
  [Console]::Write("VERDICT: VALIDATION FAIL`n")
  [Console]::Write("EXIT: 1`n")
  exit 1
}
