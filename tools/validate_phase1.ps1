# validate_phase1.ps1 — VeridianOS Phase 1 closure validator (PowerShell 5.1).
#
# Produces a deterministic ASCII verdict over the closure evidence. The output
# contract (10 check lines + VERDICT + EXIT) is implemented byte-identically by
# tools/validate_phase1.sh; the two MUST agree, verified by `diff`/`cmp`.
#
# Exit code: 0  => VERDICT: PHASE 1 CLOSED   (all checks PASS)
#            1  => VERDICT: NARROW CORRECTION (any check FAIL)
#
# PS 5.1 binding: no `&&`/`||`/ternary/`??`. All output lines are written via
# [Console]::Write with an explicit "`n" so that redirected stdout is LF,
# byte-identical to the sh validator's printf. Evidence files are read with
# [System.IO.File]::ReadAllLines (strips CRLF/LF), so marker matching compares
# content lines directly.
#
# Path strategy (verified): the worktree is on NTFS at C:\Users\leo1l\... (no
# \\wsl$ hop). CHECK-1 uses git.exe -C MAIN (ordinary .git; seals are shared
# refs and resolve natively). CHECK-4 uses the wsl.exe fallback because
# git.exe -C <worktree> cannot resolve the worktree's `.git` FILE (its gitdir
# pointer is a POSIX /mnt/c/... path) — tested and pinned before the committed
# run (determinism over tool preference).
$ErrorActionPreference = 'Stop'

# --- paths ---------------------------------------------------------------
$MAIN  = 'C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os'
$WT    = 'C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os-phase1-integration'
$WSLWT = '/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration'
$WS4   = "$WT\kernel\logs\ws4"
$D     = "$WS4\matrix"

# --- emission ------------------------------------------------------------
$P = 'PASS'; $F = 'FAIL'
[Console]::Write("VERIDIANOS PHASE 1 CLOSURE VALIDATOR`n")
function Emit([string]$id, [string]$label, [string]$tok) {
  [Console]::Write(('CHECK-{0} {1}: {2}' -f $id, $label, $tok) + "`n")
}

# --- marker helpers (mirror sh's line_exact/line_pref) --------------------
function Count-LinesExact([string]$file, [string]$literal) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $cnt = 0
  foreach ($l in [System.IO.File]::ReadAllLines($file)) {
    if ($l.TrimEnd(" `t`r") -eq $literal) { $cnt++ }
  }
  return $cnt
}
function Count-LinesPref([string]$file, [string]$literal) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $cnt = 0
  foreach ($l in [System.IO.File]::ReadAllLines($file)) {
    if ($l.StartsWith($literal)) { $cnt++ }
  }
  return $cnt
}
function Count-LinesRegex([string]$file, [string]$pattern) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $cnt = 0
  foreach ($l in [System.IO.File]::ReadAllLines($file)) {
    if ($l -match $pattern) { $cnt++ }
  }
  return $cnt
}
function Get-Artifact([string]$log, [string]$ext) {
  # log -> dir/<cell>-<run>.<ext>  (classify/verify sidecar naming)
  $dir = Split-Path $log
  $cell = Split-Path -Leaf $dir
  $run = [System.IO.Path]::GetFileNameWithoutExtension($log)
  return Join-Path $dir "$cell-$run.$ext"
}
function Count-Cell([string]$cell) {
  $n = 0
  foreach ($log in @(Get-ChildItem -Path "$D\$cell" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)) {
    $base = $log.FullName -replace '\.log$', ''
    if ((Test-Path -LiteralPath "$base.cmd.txt") -and (Test-Path -LiteralPath "$base.runner.out")) { $n++ }
  }
  return $n
}

# --- 1a seals ------------------------------------------------------------
$fail = 0
$s1 = (& git.exe -C $MAIN rev-parse 'refs/seals/r02b-i3b-head' 2>$null | Out-String).Trim()
$s2 = (& git.exe -C $MAIN rev-parse 'refs/seals/r02b-i3ar2-evidence' 2>$null | Out-String).Trim()
$t = $F
if ($s1 -eq '4d69764b517be78eac1305c93c4fa8737abf8f5a' -and $s2 -eq '552c5e7dcd6f4e88de99d3313360ad5a4e56df1f') { $t = $P }
Emit '1a' 'sealed refs resolve' $t
if ($t -eq $F) { $fail = 1 }

# --- 1b gate objects -----------------------------------------------------
$ok = 1
foreach ($c in @('7a5230747049f353358a3bba05cba24b377db30d',
                 '34822ca454b3580b170f0b48ac2f96b642e0e175',
                 '1a91ceb104c8c0b7506672f744ea8ccfd12910dc')) {
  $ty = (& git.exe -C $MAIN cat-file -t $c 2>$null | Out-String).Trim()
  if ($ty -ne 'commit') { $ok = 0 }
}
$t = $P; if ($ok -ne 1) { $t = $F; $fail = 1 }
Emit '1b' 'gate-chain objects present' $t

# --- 2 manifest 105/105 --------------------------------------------------
$mok = 0; $mfail = 0
foreach ($ln in [System.IO.File]::ReadAllLines("$WS4\MANIFEST.sha256")) {
  $idx = $ln.IndexOf('  .')
  if ($idx -lt 0) { $mfail++; continue }
  $want = $ln.Substring(0, $idx).Trim()
  $rel = $ln.Substring($idx + 2).Trim()
  if ($rel.StartsWith('.\')) { $rel = $rel.Substring(2) }
  $full = Join-Path $WS4 $rel
  if (-not (Test-Path -LiteralPath $full)) { $mfail++; continue }
  $got = (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($got -eq $want.ToLowerInvariant()) { $mok++ } else { $mfail++ }
}
$t = $P
if ($mok -ne 105 -or $mfail -ne 0) { $t = $F; $fail = 1 }
Emit '2' 'manifest entries verified 105/105' $t

# --- 3a matrix counts ----------------------------------------------------
$n1 = Count-Cell 'smp1'; $n2 = Count-Cell 'smp2'; $n4 = Count-Cell 'smp4'
$t = $P
if ($n1 -ne 3 -or $n2 -ne 10 -or $n4 -ne 10) { $t = $F; $fail = 1 }
Emit '3a' 'matrix run counts smp1=3 smp2=10 smp4=10' $t

# --- 3b smp1 BspOnly semantics -------------------------------------------
$b1 = 0
foreach ($log in @(Get-ChildItem -Path "$D\smp1" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)) {
  $lf = $log.FullName
  $cls = Get-Artifact $lf 'classify.txt'
  if ((Count-LinesExact $lf '[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets') -ge 1 -and
      (Count-LinesExact $lf '[R02BI3AF0] BSP-only before INIT') -ge 1 -and
      (Count-LinesRegex $lf '^\[R02BI1\] topology frozen .*compatibility=BspOnly\s*$') -ge 1 -and
      (Count-LinesExact $cls 'CLASSIFICATION=BspOnly') -ge 1) { $b1++ }
}
$t = $P; if ($b1 -ne 3) { $t = $F; $fail = 1 }
Emit '3b' 'smp1 BspOnly semantics 3/3' $t

# --- 3c smp2 Success aps=1 mask=0x3 --------------------------------------
$b2 = 0
foreach ($log in @(Get-ChildItem -Path "$D\smp2" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)) {
  $lf = $log.FullName
  $vf = Get-Artifact $lf 'verify.txt'
  if ((Count-LinesExact $lf '[R02BI3AR2] final online mask mask=0x3 expected_aps=1') -ge 1 -and
      (Count-LinesPref $lf '[R02BI3AR2] Online commit completed') -ge 1 -and
      (Count-LinesPref $lf '[R02BI3AR2] AP deadline honored') -ge 1 -and
      (Count-LinesExact $vf 'PASS: R2 Success aps=1 mask=0x3') -ge 1) { $b2++ }
}
$t = $P; if ($b2 -ne 10) { $t = $F; $fail = 1 }
Emit '3c' 'smp2 Success aps=1 mask=0x3 10/10' $t

# --- 3d smp4 Success aps=3 mask=0xf --------------------------------------
$b4 = 0
foreach ($log in @(Get-ChildItem -Path "$D\smp4" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)) {
  $lf = $log.FullName
  $vf = Get-Artifact $lf 'verify.txt'
  if ((Count-LinesExact $lf '[R02BI3AR2] final online mask mask=0xf expected_aps=3') -ge 1 -and
      (Count-LinesPref $lf '[R02BI3AR2] Online commit completed') -ge 1 -and
      (Count-LinesPref $lf '[R02BI3AR2] AP deadline honored') -ge 1 -and
      (Count-LinesExact $vf 'PASS: R2 Success aps=3 mask=0xf') -ge 1) { $b4++ }
}
$t = $P; if ($b4 -ne 10) { $t = $F; $fail = 1 }
Emit '3d' 'smp4 Success aps=3 mask=0xf 10/10' $t

# --- 3e sidecars exit124 + WS4-CANON-1 env -------------------------------
$sc = 0
foreach ($cmd in @(Get-ChildItem -Path (Join-Path $D 'smp*\run*.cmd.txt') -File -ErrorAction SilentlyContinue)) {
  $txt = [System.IO.File]::ReadAllText($cmd.FullName)
  if ($txt.Contains('iter1_exit_status=124') -and $txt.Contains('ws4_env_string=WS4-CANON-1|')) { $sc++ }
}
$t = $P; if ($sc -ne 23) { $t = $F; $fail = 1 }
Emit '3e' 'sidecars exit124+env WS4-CANON-1 23/23' $t

# --- 3f verifier artifacts ----------------------------------------------
$va = 0
foreach ($log in @(Get-ChildItem -Path "$D\smp1" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)) {
  $cls = Get-Artifact $log.FullName 'classify.txt'
  if ((Count-LinesExact $cls 'CLASSIFICATION=BspOnly') -ge 1) { $va++ }
}
$logs24 = @(Get-ChildItem -Path "$D\smp2" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)
$logs24 += @(Get-ChildItem -Path "$D\smp4" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)
foreach ($log in $logs24) {
  $vf = Get-Artifact $log.FullName 'verify.txt'
  if ((Count-LinesRegex $vf '^PASS: R2 Success aps=[0-9]+ mask=0x[0-9a-f]+$') -ge 1) { $va++ }
}
$t = $P; if ($va -ne 23) { $t = $F; $fail = 1 }
Emit '3f' 'verifier artifacts PASS 23/23' $t

# --- 4 porcelain (wsl.exe fallback; git.exe -C worktree cannot follow the
#     `.git` FILE's POSIX gitdir pointer — tested, so wsl is pinned) ------
$porcelain = @(& wsl.exe -e git -C $WSLWT status --porcelain 2>$null)
$porc = $porcelain.Count
$t = $P; if ($porc -ne 0) { $t = $F; $fail = 1 }
Emit '4' 'worktree porcelain clean' $t

# --- transcript (written AFTER all checks so it cannot affect CHECK-4) ---
$CLOS = "$WS4\closure"
$transcript = @(
  'VERIDIANOS PHASE 1 CLOSURE VALIDATOR TRANSCRIPT',
  ('PowerShell: ' + $PSVersionTable.PSVersion.ToString()),
  ('Invoked: ' + (Get-Date -Format o)),
  '-- stdout follows (byte-identical to sh) --'
)
$transcript | Set-Content -LiteralPath "$CLOS\validate-ps1-transcript.txt" -Encoding UTF8

# --- VERDICT + EXIT ------------------------------------------------------
if ($fail -eq 0) {
  [Console]::Write("VERDICT: PHASE 1 CLOSED`n")
  [Console]::Write("EXIT: 0`n")
  exit 0
} else {
  [Console]::Write("VERDICT: NARROW CORRECTION`n")
  [Console]::Write("EXIT: 1`n")
  exit 1
}