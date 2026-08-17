# validate_phase2.ps1 — VeridianOS Phase 2 implementation validator (PowerShell 5.1).
#
# Produces a deterministic ASCII verdict over the Phase 2 evidence on branch
# phase2-platform-broker (closure 8fcb32f). The output contract is implemented
# byte-identically by tools/validate_phase2.sh; the two MUST agree, verified by
# `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 2 VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL          (any check FAIL)
#
# PS 5.1 binding: no `&&`/`||`/ternary/`??`. All output lines are written via
# [Console]::Write with an explicit "`n" so that redirected stdout is LF,
# byte-identical to the sh validator's printf. Evidence files are read with
# [System.IO.File]::ReadAllLines (strips CRLF/LF), so marker matching compares
# content lines directly.
#
# Path strategy (verified, mirrors validate_phase1.ps1): the worktree is on
# NTFS at C:\Users\leo1l\... (no \\wsl$ hop). MAIN ops use git.exe -C MAIN
# (ordinary .git; seals + frozen leaks shared refs resolve natively). WT ops
# use the wsl.exe fallback because git.exe -C <worktree> cannot resolve the
# worktree's `.git` FILE (its gitdir pointer is a POSIX /mnt/c path) and
# because the build + diff-forbidden-token scans run on the WSL side.
$ErrorActionPreference = 'Stop'

$CLOSURE = '8fcb32fcbda877603ff27b4bbd9a9cc8e3c00157'
$SEAL_B  = '4d69764b517be78eac1305c93c4fa8737abf8f5a'
$SEAL_E  = '552c5e7dcd6f4e88de99d3313360ad5a4e56df1f'
$MAIN    = 'C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os'
$WT      = 'C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os-phase1-integration'
$WSLWT   = '/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration'

# --- emission ------------------------------------------------------------
$P = 'PASS'; $F = 'FAIL'
[Console]::Write("VERIDIANOS PHASE 2 VALIDATOR`n")
function Emit([string]$id, [string]$label, [string]$tok) {
  [Console]::Write(('CHECK-{0} {1}: {2}' -f $id, $label, $tok) + "`n")
}

# --- marker helpers (mirror sh) ------------------------------------------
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
function Get-Artifact([string]$log, [string]$ext) {
  $dir = Split-Path $log
  $cell = Split-Path -Leaf $dir
  $run = [System.IO.Path]::GetFileNameWithoutExtension($log)
  return Join-Path $dir "$cell-$run.$ext"
}

# git -C <worktree> via wsl.exe; returns a filtered (non-empty) line array.
function Git-Wt([string[]]$a) {
  $out = @(& wsl.exe -e git -C $WSLWT @a 2>$null)
  $r = @()
  foreach ($l in $out) { if ($l -and "$l".Length -gt 0) { $r += $l } }
  return ,$r
}
# count added-line matches of a regex in the trailing `git diff` stream lines
function Count-Added([object[]]$lines, [string]$rx, [switch]$notComment) {
  $c = 0
  foreach ($l in $lines) {
    if ($l -match '^\+' -and -not $l.StartsWith('+++') -and $l -match $rx) {
      if ($notComment -and $l -match '^\+\s*//') { continue }
      $c++
    }
  }
  return $c
}
function Count-AddedBlocks([object[]]$lines) {
  return (Count-Added $lines '^\+\s*(unsafe\s*[{]|unsafe\s+fn)')
}

$fail = 0

# --- 1 lineage -----------------------------------------------------------
$br = (& wsl.exe -e git -C $WSLWT rev-parse --abbrev-ref HEAD 2>$null | Out-String).Trim()
& wsl.exe -e git -C $WSLWT merge-base --is-ancestor $CLOSURE HEAD 2>$null | Out-Null
$anc = 0; if ($LASTEXITCODE -eq 0) { $anc = 1 }
$t = $P
if ($br -ne 'phase2-platform-broker' -or $anc -ne 1) { $t = $F; $fail = 1 }
Emit '1' 'lineage phase2-platform-broker + closure 8fcb32f ancestor' $t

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

# --- 4 builds (both no_std profiles, via wsl cargo) ----------------------
$b1cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration && cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1'
$b2cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration && cargo build -p veridian-kernel --target x86_64-unknown-none --features r02b-i3ar2-linearizable >/dev/null 2>&1'
& wsl.exe -e bash -c $b1cmd; $b1 = $LASTEXITCODE
& wsl.exe -e bash -c $b2cmd; $b2 = $LASTEXITCODE
$t = $P
if ($b1 -ne 0 -or $b2 -ne 0) { $t = $F; $fail = 1 }
Emit '4' 'no_std builds default + linearizable rc=0' $t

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

# --- 7 forbid(unsafe_code) platform port ---------------------------------
$fb = 0
foreach ($f in @("$WT\kernel\src\platform\mod.rs", "$WT\kernel\src\platform\broker\mod.rs")) {
  foreach ($l in [System.IO.File]::ReadAllLines($f)) {
    if ($l -eq '#![forbid(unsafe_code)]') { $fb++ }
  }
}
$t = $P; if ($fb -ne 2) { $t = $F; $fail = 1 }
Emit '7' 'platform port forbid(unsafe_code) 2 roots' $t

# --- 8 IOMMU dry-run -----------------------------------------------------
$ioc = (Git-Wt @('diff', '--name-only', "$CLOSURE..HEAD", '--', 'kernel/src/iommu.rs', 'kernel/src/iommu/*.rs', 'kernel/src/iommu/**/*.rs')).Count
$t = $P; if ($ioc -ne 0) { $t = $F; $fail = 1 }
Emit '8' 'IOMMU dry-run (kernel/src/iommu/ delta empty)' $t

# --- 9 boot matrix 23/23 -------------------------------------------------
$D9 = "$WT\kernel\logs\phase2\s10\matrix"
$green = 0
foreach ($l in [System.IO.File]::ReadAllLines("$D9\RESULT.txt")) {
  if ($l.StartsWith('GREEN ')) { $green++ }
}
$totok = 0
if ([System.IO.File]::ReadAllText("$D9\RESULT.txt").Contains('matrix-total-green=23/23 rc=0')) { $totok = 1 }
$c1 = 0
foreach ($log in @(Get-ChildItem -Path "$D9\smp1" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)) {
  if ((Count-LinesExact (Get-Artifact $log.FullName 'classify.txt') 'CLASSIFICATION=BspOnly') -ge 1) { $c1++ }
}
$c2 = 0
foreach ($log in @(Get-ChildItem -Path "$D9\smp2" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)) {
  if ((Count-LinesExact (Get-Artifact $log.FullName 'verify.txt') 'PASS: R2 Success aps=1 mask=0x3') -ge 1) { $c2++ }
}
$c4 = 0
foreach ($log in @(Get-ChildItem -Path "$D9\smp4" -Filter 'run*.log' -File -ErrorAction SilentlyContinue)) {
  if ((Count-LinesExact (Get-Artifact $log.FullName 'verify.txt') 'PASS: R2 Success aps=3 mask=0xf') -ge 1) { $c4++ }
}
$t = $P
if ($green -ne 23 -or $totok -ne 1 -or $c1 -ne 3 -or $c2 -ne 10 -or $c4 -ne 10) { $t = $F; $fail = 1 }
Emit '9' 'WS4-CANON-1 boot matrix 23/23 green' $t

# --- 10 test accounting --------------------------------------------------
$ta = [System.IO.File]::ReadAllText("$WT\kernel\logs\phase2\TEST-ACCOUNTING.md")
$ta1 = 0; if ($ta.Contains('297 new; zero deletions, zero renames')) { $ta1 = 1 }
$ta2 = 0; if ($ta.Contains('1 ignored')) { $ta2 = 1 }
$t = $P; if ($ta1 -ne 1 -or $ta2 -ne 1) { $t = $F; $fail = 1 }
Emit '10' 'test accounting 523=226+297 zero-del/ren 1-ignored' $t

# --- 11 fuzz stats + manifest --------------------------------------------
$s11dir = "$WT\kernel\logs\phase2\s11"
$mok = 0; $mfail = 0
foreach ($ln in [System.IO.File]::ReadAllLines("$s11dir\MANIFEST.sha256")) {
  $idx = $ln.IndexOf('  .')
  if ($idx -lt 0) { $mfail++; continue }
  $want = $ln.Substring(0, $idx).Trim()
  $rel = $ln.Substring($idx + 2).Trim()
  if ($rel.StartsWith('.\')) { $rel = $rel.Substring(2) }
  $full = Join-Path $s11dir $rel
  if (-not (Test-Path -LiteralPath $full)) { $mfail++; continue }
  $got = (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($got -eq $want.ToLowerInvariant()) { $mok++ } else { $mfail++ }
}
$fstat = [System.IO.File]::ReadAllText("$s11dir\FUZZ-STATS-PHASE2.md")
$f1 = 0; if ($fstat.Contains('1,000,000 recorded runs')) { $f1 = 1 }
$f2 = 0; if ($fstat.Contains('zero crash/timeout/leak files')) { $f2 = 1 }
$t = $P
if ($mok -ne 6 -or $mfail -ne 0 -or $f1 -ne 1 -or $f2 -ne 1) { $t = $F; $fail = 1 }
Emit '11' 'fuzz 0 crashes >=1M runs/harness + manifest 6/6' $t

# --- 12 forbidden-token scan --------------------------------------------
$allRs = Git-Wt @('diff', "$CLOSURE..HEAD", '--', '*.rs')

$wv = Count-Added $allRs 'write_volatile'
$t = $P; if ($wv -ne 0) { $t = $F; $fail = 1 }
Emit '12a' 'forbidden-token write_volatile(.rs)=0' $t

$toml = Git-Wt @('diff', "$CLOSURE..HEAD", '--', 'Cargo.toml', '**/Cargo.toml', '*.toml')
$ip = Count-Added $toml 'iommu-program'
$t = $P; if ($ip -ne 0) { $t = $F; $fail = 1 }
Emit '12b' 'forbidden-token iommu-program(.toml)=0' $t

$dma = Count-Added $allRs 'VT-d|AMD-Vi|DMAR|IVRS' -notComment
$t = $P; if ($dma -ne 0) { $t = $F; $fail = 1 }
Emit '12c' 'forbidden-token dma-enable VT-d|AMD-Vi|DMAR|IVRS=0' $t

$plat = Git-Wt @('diff', "$CLOSURE..HEAD", '--', 'kernel/src/platform/*.rs', 'kernel/src/platform/**/*.rs')
$upl = Count-AddedBlocks $plat
$t = $P; if ($upl -ne 0) { $t = $F; $fail = 1 }
Emit '12d' 'forbidden-token unsafe-block platform=0' $t

$kern = Git-Wt @('diff', "$CLOSURE..HEAD", '--', 'kernel/src/*.rs', 'kernel/src/**/*.rs')
$usk = Count-AddedBlocks $kern
$pmm = Git-Wt @('diff', "$CLOSURE..HEAD", '--', 'kernel/src/mm/pmm.rs')
$upm = Count-AddedBlocks $pmm
$t = $P; if ($usk -ne 2 -or $upm -ne 2) { $t = $F; $fail = 1 }
Emit '12e' 'forbidden-token unsafe-block kernel/src=2 pmm.rs=2' $t

# --- VERDICT + EXIT ------------------------------------------------------
if ($fail -eq 0) {
  [Console]::Write("VERDICT: PHASE 2 VALIDATION PASS`n")
  [Console]::Write("EXIT: 0`n")
  exit 0
} else {
  [Console]::Write("VERDICT: VALIDATION FAIL`n")
  [Console]::Write("EXIT: 1`n")
  exit 1
}