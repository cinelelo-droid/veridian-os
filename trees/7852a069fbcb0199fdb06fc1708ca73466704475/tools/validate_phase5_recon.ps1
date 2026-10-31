# validate_phase5_recon.ps1 — VeridianOS Phase 5 reconciliation validator (PowerShell 5.1).
#
# Produces a deterministic ASCII verdict over the Phase 5 reconciliation evidence
# on branch phase5-reconciled (base phase4-user-space-sandboxing + master merge).
# The output contract is implemented byte-identically by tools/validate_phase5_recon.sh;
# the two MUST agree, verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 5 RECONCILIATION VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL                        (any check FAIL)
$ErrorActionPreference = 'Stop'

$CLOSURE = '00bc98ddf8519fb8398db988ea123a80ecf2e6a0'
$MASTER  = 'ead32314'
$SEAL_B  = '4d69764b517be78eac1305c93c4fa8737abf8f5a'
$SEAL_E  = '552c5e7dcd6f4e88de99d3313360ad5a4e56df1f'
$MAIN    = 'C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os'
$WT      = 'C:\Users\leo1l\.gemini\antigravity\scratch\veridian-r0-recon-wt'
$WSLWT   = '/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-r0-recon-wt'

# --- emission ------------------------------------------------------------
$P = 'PASS'; $F = 'FAIL'
[Console]::Write("VERIDIANOS PHASE 5 RECONCILIATION VALIDATOR`n")
function Emit([string]$id, [string]$label, [string]$tok) {
  [Console]::Write(('CHECK-{0} {1}: {2}' -f $id, $label, $tok) + "`n")
}

# --- marker helpers (mirror sh) ------------------------------------------
function Has-Marker([string]$file, [string]$literal) {
  if (-not (Test-Path -LiteralPath $file)) { return 0 }
  $txt = [System.IO.File]::ReadAllText($file)
  if ($txt.Contains($literal)) { return 1 } else { return 0 }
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
& wsl.exe -e git -C $WSLWT merge-base --is-ancestor $MASTER HEAD 2>$null | Out-Null
$master_anc = 0; if ($LASTEXITCODE -eq 0) { $master_anc = 1 }
$t = $P
if ($br -ne 'phase5-reconciled' -or $anc -ne 1 -or $master_anc -ne 1) { $t = $F; $fail = 1 }
Emit '1' 'lineage phase5-reconciled + closure 00bc98d ancestor + master merged' $t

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

# --- 4 builds (four no_std profiles, via wsl cargo) ----------------------
$b1cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-r0-recon-wt && CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1'
$b2cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-r0-recon-wt && CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build cargo build -p veridian-kernel --target x86_64-unknown-none --features virtio >/dev/null 2>&1'
$b3cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-r0-recon-wt && CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build cargo build -p veridian-kernel --target x86_64-unknown-none --features pci-program >/dev/null 2>&1'
$b4cmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-r0-recon-wt && CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build cargo build -p veridian-kernel --target x86_64-unknown-none --features pci-program,iommu-program >/dev/null 2>&1'
& wsl.exe -e bash -c $b1cmd; $b1 = $LASTEXITCODE
& wsl.exe -e bash -c $b2cmd; $b2 = $LASTEXITCODE
& wsl.exe -e bash -c $b3cmd; $b3 = $LASTEXITCODE
& wsl.exe -e bash -c $b4cmd; $b4 = $LASTEXITCODE
$t = $P
if ($b1 -ne 0 -or $b2 -ne 0 -or $b3 -ne 0 -or $b4 -ne 0) { $t = $F; $fail = 1 }
Emit '4' 'no_std builds default + virtio + pci-program + pci-program,iommu-program rc=0' $t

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

# --- 7 C-10.1 & C-11 cfg-split audit ---------------------------------------
$auditcmd = 'export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TERM_COLOR=never; cd /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-r0-recon-wt && tools/audit_iommu_cfg_split.sh >/dev/null 2>&1'
& wsl.exe -e bash -c $auditcmd; $audit = 0; if ($LASTEXITCODE -eq 0) { $audit = 1 }
$t = $P; if ($audit -ne 1) { $t = $F; $fail = 1 }
Emit '7' 'C-10.1 and C-11 cfg-split audit PASS (no iommu/pci in default binary)' $t

# --- 8 forbidden-token scan (unsafe/MMIO outside gates) --------------------
$mmio_bad = 0
$diffLines = Git-Wt @('diff', "$CLOSURE..HEAD", '--', '*.rs')
$curFile = ''
foreach ($l in $diffLines) {
  if ($l.StartsWith('diff --git a/')) {
    $parts = $l.Split(' ')
    if ($parts.Count -ge 3) { $curFile = $parts[2].Substring(2) }
  } elseif ($l.StartsWith('+') -and -not $l.StartsWith('+++') -and ($l.Contains('write_volatile') -or $l.Contains('read_volatile'))) {
    if ($curFile -notmatch '(intel_vtd|amd_vi|transport|ecam|syscall/mod|crates/virtio-blk-driver/src/main)\.rs$') {
      $mmio_bad = 1
    }
  }
}
$fb = 0
foreach ($f in @("$WT\kernel\src\platform\mod.rs", "$WT\kernel\src\platform\broker\mod.rs", "$WT\kernel\src\virtio\core\mod.rs", "$WT\kernel\src\virtio\queue\mod.rs")) {
  foreach ($l in [System.IO.File]::ReadAllLines($f)) {
    if ($l -eq '#![forbid(unsafe_code)]') { $fb++ }
  }
}
$t = $P; if ($mmio_bad -ne 0 -or $fb -ne 4) { $t = $F; $fail = 1 }
Emit '8' 'forbidden-token MMIO only in gated modules + forbid(unsafe_code) in platform and virtio core' $t

# --- 9 Intel IOMMU G3 roundtrip boot evidence ------------------------------
$g3_log = "$WT\kernel\logs\phase5\recon\boot\intel-g3-roundtrip.log"
$m1 = Has-Marker $g3_log '[PHASE4] virtio-pci transport initialized'
$m2 = Has-Marker $g3_log '[PHASE4] broker provisioned virtio-blk'
$m3 = Has-Marker $g3_log '[PHASE4] capability handoff complete'
$m4 = Has-Marker $g3_log '[PHASE4] ring-3 driver active'
$m5 = Has-Marker $g3_log '[PHASE4] dma translation verified'
$m6 = Has-Marker $g3_log '[PHASE4] single round-trip PASS'
$m7 = Has-Marker $g3_log '[PHASE4] clean shutdown / revocation PASS'
$pf = 0; if ([System.IO.File]::ReadAllText($g3_log).Contains('#PF DEBUG')) { $pf = 1 }
$t = $P
if ($m1 -ne 1 -or $m2 -ne 1 -or $m3 -ne 1 -or $m4 -ne 1 -or $m5 -ne 1 -or $m6 -ne 1 -or $m7 -ne 1 -or $pf -ne 0) { $t = $F; $fail = 1 }
Emit '9' 'Intel IOMMU G3 roundtrip boot evidence 7/7 markers PASS zero #PF' $t

# --- 10 C-10.2 default-profile marker equivalence --------------------------
$c102 = "$WT\kernel\logs\phase5\recon\boot\phase5-default-control.log"
$dm1 = Has-Marker $c102 '[PMM] reservation self-test passed (17 ranges)'
$dm2 = Has-Marker $c102 '[init] Initramfs loaded successfully at ring 3!'
$dm3 = 1; if ([System.IO.File]::ReadAllText($c102).Contains('[PHASE4]')) { $dm3 = 0 }
$t = $P; if ($dm1 -ne 1 -or $dm2 -ne 1 -or $dm3 -ne 1) { $t = $F; $fail = 1 }
Emit '10' 'C-10.2 default-profile markers verified + zero Phase 4 leakage' $t

# --- 11 boot matrix 23/23 --------------------------------------------------
$D11 = "$WT\kernel\logs\phase5\recon\matrix\WS4-CANON-1"
$totok = 0
if ([System.IO.File]::ReadAllText("$D11\RESULT.txt").Contains('matrix-total-green=23/23')) { $totok = 1 }
$manok = 0
$manOut = (& wsl.exe -e bash -c "cd '$WSLWT/kernel/logs/phase5/recon/matrix/WS4-CANON-1' && sha256sum -c MANIFEST.sha256 >/dev/null 2>&1; echo `$?" 2>$null | Out-String).Trim()
if ($manOut -eq '0') { $manok = 1 }
$t = $P; if ($totok -ne 1 -or $manok -ne 1) { $t = $F; $fail = 1 }
Emit '11' 'WS4-CANON-1 boot matrix 23/23 green' $t

# --- 12 host suite accounting ----------------------------------------------
$ta = [System.IO.File]::ReadAllText("$WT\kernel\logs\phase5\recon\TEST-ACCOUNTING-PHASE5-RECON.md")
$ta1 = 0; if ($ta.Contains('894 passed')) { $ta1 = 1 }
$ta2 = 0; if ($ta.Contains('0 failed')) { $ta2 = 1 }
$ta3 = 0; if ($ta.Contains('19 ignored')) { $ta3 = 1 }
$t = $P; if ($ta1 -ne 1 -or $ta2 -ne 1 -or $ta3 -ne 1) { $t = $F; $fail = 1 }
Emit '12' 'host suite accounting 894/0/19' $t

# --- 13 fuzz stats + manifest ----------------------------------------------
$s13dir = "$WT\kernel\logs\phase5\recon\fuzz"
$mok = 0; $mfail = 0
foreach ($ln in [System.IO.File]::ReadAllLines("$s13dir\MANIFEST.sha256")) {
  $idx = $ln.IndexOf('  .')
  if ($idx -lt 0) {
    $parts = $ln -split '\s+'
    if ($parts.Count -ge 2) {
      $want = $parts[0].Trim()
      $rel = $parts[1].Trim()
      if ($rel.StartsWith('./')) { $rel = $rel.Substring(2) }
      $full = Join-Path $s13dir $rel
      if (Test-Path -LiteralPath $full) {
        $got = (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($got -eq $want.ToLowerInvariant()) { $mok++; continue }
      }
    }
    $mfail++; continue
  }
  $want = $ln.Substring(0, $idx).Trim()
  $rel = $ln.Substring($idx + 2).Trim()
  if ($rel.StartsWith('.\')) { $rel = $rel.Substring(2) }
  $full = Join-Path $s13dir $rel
  if (-not (Test-Path -LiteralPath $full)) { $mfail++; continue }
  $got = (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($got -eq $want.ToLowerInvariant()) { $mok++ } else { $mfail++ }
}
$fstat = [System.IO.File]::ReadAllText("$s13dir\FUZZ-STATS-PHASE5-RECON.md")
$f1 = 0; if ($fstat.Contains('zero crash/timeout/leak')) { $f1 = 1 }
$t = $P
if ($mok -lt 1 -or $mfail -ne 0 -or $f1 -ne 1) { $t = $F; $fail = 1 }
Emit '13' 'fuzz 0 crashes + manifest verified' $t

# --- VERDICT + EXIT ------------------------------------------------------
if ($fail -eq 0) {
  [Console]::Write("VERDICT: PHASE 5 RECONCILIATION VALIDATION PASS`n")
  [Console]::Write("EXIT: 0`n")
  exit 0
} else {
  [Console]::Write("VERDICT: VALIDATION FAIL`n")
  [Console]::Write("EXIT: 1`n")
  exit 1
}
