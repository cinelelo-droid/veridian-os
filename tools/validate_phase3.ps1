# validate_phase3.ps1 — VeridianOS Phase 3 implementation validator (PowerShell 5.1).
#
# Produces a deterministic ASCII verdict over the Phase 3 evidence on branch
# phase3-iommu-realization (base PHASE2_CLOSURE_HEAD 017977a). The output
# contract is implemented byte-identically by tools/validate_phase3.sh; the two
# MUST agree, verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 3 VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL          (any check FAIL)
#
# PS 5.1 binding: no `&&`/`||`/ternary/`??`. All output lines are written via
# [Console]::Write with an explicit "`n" so that redirected stdout is LF,
# byte-identical to the sh validator's printf. Evidence files are read with
# [System.IO.File]::ReadAllLines (strips CRLF/LF), so marker matching compares
# content lines directly.
#
# Path strategy (verified, mirrors validate_phase2.ps1): the worktree is on
# NTFS at C:\Users\leo1l\... (no \\wsl$ hop). MAIN ops use git.exe -C MAIN
# (ordinary .git; seals + frozen leaks shared refs resolve natively). WT ops
# use the wsl.exe fallback because git.exe -C <worktree> cannot resolve the
# worktree's `.git` FILE (its gitdir pointer is a POSIX /mnt/c path) and
# because the build + diff-forbidden-token scans run on the WSL side.
$ErrorActionPreference = 'Stop'

$CLOSURE = '017977a9f4bf851b96d36b3323e2471c6a7ec2a8'
$SEAL_B  = '4d69764b517be78eac1305c93c4fa8737abf8f5a'
$SEAL_E  = '552c5e7dcd6f4e88de99d3313360ad5a4e56df1f'
$MAIN    = 'C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os'
$WT      = 'C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os-phase3-wt'
$WSLWT   = '/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase3-wt'

# --- emission ------------------------------------------------------------
$P = 'PASS'; $F = 'FAIL'
[Console]::Write("VERIDIANOS PHASE 3 VALIDATOR`n")
function Emit([string]$id, [string]$label, [string]$tok) {
  [Console]::Write(('CHECK-{0} {1}: {2}' -f $id, $label, $tok) + "`n")
}

# --- marker helpers (mirror sh) ------------------------------------------
function Has-Marker([string]$file, [string]$literal) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $txt = [System.IO.File]::ReadAllText($file)
  if ($txt.Contains($literal)) { return 1 } else { return 0 }
}
function Count-Exact([string]$file, [string]$literal) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $cnt = 0
  foreach ($l in [System.IO.File]::ReadAllLines($file)) {
    if ($l.TrimEnd(" `t`r") -eq $literal) { $cnt++ }
  }
  return $cnt
}

# git -C <worktree> via wsl.exe; returns a filtered (non-empty) line array.
function Git-Wt([string[]]$a) {
  $out = @(& wsl.exe -e git -C $WSLWT @a 2>$null)
  $r = @()
  foreach ($l in $out) { if ($l -and "$l".Length -gt 0) { $r += $l } }
  return ,$r
}

$fail = 0

# --- 1 lineage -----------------------------------------------------------
$br = (& wsl.exe -e git -C $WSLWT rev-parse --abbrev-ref HEAD 2>$null | Out-String).Trim()
& wsl.exe -e git -C $WSLWT merge-base --is-ancestor $CLOSURE HEAD 2>$null | Out-Null
$anc = 0; if ($LASTEXITCODE -eq 0) { $anc = 1 }
$t = $P
if ($br -ne 'phase3-iommu-realization' -or $anc -ne 1) { $t = $F; $fail = 1 }
Emit '1' 'lineage phase3-iommu-realization + closure 017977a ancestor' $t

# --- 2 seals (MAIN + WT) -------------------------------------------------
$s1m = (& git.exe -C $MAIN rev-parse 'refs/seals/r02b-i3b-head' 2>$null | Out-String).Trim()
$s2m = (& git.exe -C $MAIN rev-parse 'refs/seals/r02b-i3ar2-evidence' 2>$null | Out-String).Trim()
$s1w = (& wsl.exe -e git -C $WSLWT rev-parse 'refs/seals/r02b-i3b-head' 2>$null | Out-String).Trim()
$s2w = (& wsl.exe -e git -C $WSLWT rev-parse 'refs/seals/r02b-i3ar2-evidence' 2>$null | Out-String).Trim()
$ok = 1
if ($s1m -ne $SEAL_B -or $s2m -ne $SEAL_E -or $s1w -ne $SEAL_B -or $s2w -ne $SEAL_E) { $ok = 0 }
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '2' 'sealed refs resolve MAIN+WT (r02b-i3b-head, r02b-i3ar2-evidence)' $t

# --- 3 frozen/phase4-inflight integrity ----------------------------------
$fc = (& git.exe -C $MAIN rev-list --count 'master..frozen/phase4-inflight' 2>$null | Out-String).Trim()
$fp = (& git.exe -C $MAIN show -s --format=%p 'frozen/phase4-inflight' 2>$null | Out-String).Trim()
$npar = ($fp -split '\s+' | Where-Object { $_ -ne '' }).Count
& git.exe -C $MAIN merge-base --is-ancestor 'frozen/phase4-inflight' 'master' 2>$null | Out-Null
$isanc = 0; if ($LASTEXITCODE -eq 0) { $isanc = 1 }
$t = $P
if ($fc -ne '1' -or $npar -ne 1 -or $isanc -ne 0) { $t = $F; $fail = 1 }
Emit '3' 'frozen/phase4-inflight single non-merge not-ancestor-of-master' $t

# --- 4 builds (three no_std profiles, via wsl cargo) ----------------------
$b1cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase3-wt && CARGO_TARGET_DIR=$PWD/target-phase3 cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1'
$b2cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase3-wt && CARGO_TARGET_DIR=$PWD/target-phase3 cargo build -p veridian-kernel --target x86_64-unknown-none --features iommu-program >/dev/null 2>&1'
$b3cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase3-wt && CARGO_TARGET_DIR=$PWD/target-phase3 cargo build -p veridian-kernel --target x86_64-unknown-none --features iommu-program,iommu-program-confirm >/dev/null 2>&1'
& wsl.exe -e bash -c $b1cmd; $b1 = $LASTEXITCODE
& wsl.exe -e bash -c $b2cmd; $b2 = $LASTEXITCODE
& wsl.exe -e bash -c $b3cmd; $b3 = $LASTEXITCODE
$t = $P
if ($b1 -ne 0 -or $b2 -ne 0 -or $b3 -ne 0) { $t = $F; $fail = 1 }
Emit '4' 'no_std builds default + iommu-program + confirm rc=0' $t

# --- 5 porcelain ---------------------------------------------------------
$porc = (Git-Wt @('status', '--porcelain')).Count
$t = $P; if ($porc -ne 0) { $t = $F; $fail = 1 }
Emit '5' 'worktree porcelain clean' $t

# --- 6 AP_ONLINE_TIMEOUT -------------------------------------------------
$ap = 0
foreach ($l in [System.IO.File]::ReadAllLines("$WT\kernel\src\arch\x86_64\smp.rs")) {
  if ($l -match '^const AP_ONLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros\(250_000\);$') { $ap++ }
}
$t = $P; if ($ap -lt 1) { $t = $F; $fail = 1 }
Emit '6' 'AP_ONLINE_TIMEOUT=250_000 unchanged' $t

# --- 7 C-10.1 cfg-split audit --------------------------------------------
$auditcmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase3-wt && tools/audit_iommu_cfg_split.sh >/dev/null 2>&1'
& wsl.exe -e bash -c $auditcmd; $audit = 0; if ($LASTEXITCODE -eq 0) { $audit = 1 }
$t = $P; if ($audit -ne 1) { $t = $F; $fail = 1 }
Emit '7' 'C-10.1 cfg-split audit PASS (default has no iommu-program)' $t

# --- 8 forbidden-token scan (unsafe/MMIO outside iommu-program gate) ------
# Files in the delta that ADD write_volatile/read_volatile must be exactly the
# gated programming modules.
$mmio_bad = 0
$files = Git-Wt @('diff', '--name-only', "$CLOSURE..HEAD", '--', '*.rs')
foreach ($f in $files) {
  $d = Git-Wt @('diff', "$CLOSURE..HEAD", '--', "$f")
  $has = 0
  foreach ($l in $d) {
    if ($l -match '^\+' -and -not $l.StartsWith('+++') -and $l -match 'write_volatile|read_volatile') { $has = 1 }
  }
  if ($has -eq 1) {
    if ($f -notmatch '(intel_vtd|amd_vi)\.rs$') { $mmio_bad = 1 }
  }
}
$fb = 0
foreach ($f in @("$WT\kernel\src\platform\mod.rs", "$WT\kernel\src\platform\broker\mod.rs")) {
  foreach ($l in [System.IO.File]::ReadAllLines($f)) {
    if ($l -eq '#![forbid(unsafe_code)]') { $fb++ }
  }
}
$t = $P; if ($mmio_bad -ne 0 -or $fb -ne 2) { $t = $F; $fail = 1 }
Emit '8' 'forbidden-token MMIO only in iommu-program gate + platform forbid(unsafe_code)' $t

# --- 9 IOMMU-enabled boots (AMD + Intel) ---------------------------------
$BA = "$WT\kernel\logs\phase3\boots"
$amd_rt = Has-Marker "$BA\amd\run01.log" '[PHASE3] iommu roundtrip PASS'
$intel_rt = Has-Marker "$BA\intel\run01.log" '[PHASE3] iommu roundtrip PASS'
$te_amd = Has-Marker "$BA\amd\run01.log" 'te_enabled_units=1'
$amd_pf = 0; if ([System.IO.File]::ReadAllText("$BA\amd\run01.log").Contains('#PF DEBUG')) { $amd_pf = 1 }
$intel_pf = 0; if ([System.IO.File]::ReadAllText("$BA\intel\run01.log").Contains('#PF DEBUG')) { $intel_pf = 1 }
$t = $P
if ($amd_rt -ne 1 -or $intel_rt -ne 1 -or $amd_pf -ne 0 -or $intel_pf -ne 0 -or $te_amd -ne 1) { $t = $F; $fail = 1 }
Emit '9' 'IOMMU boots AMD+Intel roundtrip PASS te_enabled_units=1 zero #PF' $t

# --- 10 C-10.2 default-profile marker equivalence ------------------------
$c102 = "$BA\c102\run01.log"
$m1 = Has-Marker $c102 '[PHASE2] platform manifest frozen ioapics=1 mask=0x1 installed=true'
$m2 = Has-Marker $c102 '[PHASE2] device broker initialized devices=1 ownership-before-userland=true'
$m3 = Has-Marker $c102 '[PMM] reservation self-test passed (17 ranges)'
$t = $P; if ($m1 -ne 1 -or $m2 -ne 1 -or $m3 -ne 1) { $t = $F; $fail = 1 }
Emit '10' 'C-10.2 default-profile markers identical to Phase 2 closure' $t

# --- 11 boot matrix 23/23 ------------------------------------------------
$D11 = "$BA\matrix"
$green = 0
foreach ($l in [System.IO.File]::ReadAllLines("$D11\RESULT.txt")) {
  if ($l.StartsWith('GREEN ')) { $green++ }
}
$totok = 0
if ([System.IO.File]::ReadAllText("$D11\RESULT.txt").Contains('matrix-total-green=23/23 rc=0')) { $totok = 1 }
$t = $P; if ($green -ne 23 -or $totok -ne 1) { $t = $F; $fail = 1 }
Emit '11' 'WS4-CANON-1 boot matrix 23/23 green' $t

# --- 12 host suite accounting --------------------------------------------
$ta = [System.IO.File]::ReadAllText("$WT\kernel\logs\phase3\TEST-ACCOUNTING.md")
$ta1 = 0; if ($ta.Contains('598 passed')) { $ta1 = 1 }
$ta2 = 0; if ($ta.Contains('0 failed')) { $ta2 = 1 }
$ta3 = 0; if ($ta.Contains('1 ignored')) { $ta3 = 1 }
$t = $P; if ($ta1 -ne 1 -or $ta2 -ne 1 -or $ta3 -ne 1) { $t = $F; $fail = 1 }
Emit '12' 'host suite accounting 598/0/1' $t

# --- 13 fuzz stats + manifest --------------------------------------------
$s13dir = "$WT\kernel\logs\phase3\fuzz"
$mok = 0; $mfail = 0
foreach ($ln in [System.IO.File]::ReadAllLines("$s13dir\MANIFEST.sha256")) {
  $idx = $ln.IndexOf('  .')
  if ($idx -lt 0) { $mfail++; continue }
  $want = $ln.Substring(0, $idx).Trim()
  $rel = $ln.Substring($idx + 2).Trim()
  if ($rel.StartsWith('.\')) { $rel = $rel.Substring(2) }
  $full = Join-Path $s13dir $rel
  if (-not (Test-Path -LiteralPath $full)) { $mfail++; continue }
  $got = (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($got -eq $want.ToLowerInvariant()) { $mok++ } else { $mfail++ }
}
$fstat = [System.IO.File]::ReadAllText("$s13dir\FUZZ-STATS-PHASE3.md")
$f1 = 0; if ($fstat.Contains('zero crash/timeout/leak')) { $f1 = 1 }
$t = $P
if ($mok -lt 2 -or $mfail -ne 0 -or $f1 -ne 1) { $t = $F; $fail = 1 }
Emit '13' 'fuzz 0 crashes + manifest verified' $t

# --- VERDICT + EXIT ------------------------------------------------------
if ($fail -eq 0) {
  [Console]::Write("VERDICT: PHASE 3 VALIDATION PASS`n")
  [Console]::Write("EXIT: 0`n")
  exit 0
} else {
  [Console]::Write("VERDICT: VALIDATION FAIL`n")
  [Console]::Write("EXIT: 1`n")
  exit 1
}
