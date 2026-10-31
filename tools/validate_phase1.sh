#!/usr/bin/env bash
# validate_phase1.sh — VeridianOS Phase 1 closure validator (Linux/bash).
#
# Produces a deterministic ASCII verdict over the closure evidence. The output
# contract (10 check lines + VERDICT + EXIT) is implemented byte-identically by
# tools/validate_phase1.ps1 (PowerShell 5.1); the two MUST agree, verified by
# `diff`/`cmp` at execution time.
#
# Exit code: 0  => VERDICT: PHASE 1 CLOSED   (all checks PASS)
#            1  => VERDICT: NARROW CORRECTION (any check FAIL)
#
# Checks:
#   1a sealed refs resolve to pinned hashes
#   1b gate-chain objects present (C6, C7, REVIEW)
#   2   MANIFEST.sha256 entries all verify (105/105)
#   3a matrix run counts smp1=3 smp2=10 smp4=10 (all per-run files present)
#   3b smp1 BspOnly semantics 3/3
#   3c smp2 Success aps=1 mask=0x3 10/10
#   3d smp4 Success aps=3 mask=0xf 10/10
#   3e sidecars exit124 + WS4-CANON-1 env 23/23
#   3f classify/verify artifacts PASS 23/23
#   4   worktree porcelain clean
set -u

WT="$(cd "$(dirname "$0")/.." && pwd)"
WS4="$WT/kernel/logs/ws4"
D="$WS4/matrix"

fail=0
printf 'VERIDIANOS PHASE 1 CLOSURE VALIDATOR\n'
# emit <check-id> <label> <pass/fail token> [counts already embedded in label]
emit() { # id label token
  printf 'CHECK-%s %s: %s\n' "$1" "$2" "$3"
}
P=PASS
F=FAIL

# --- marker helpers ---------------------------------------------------------
# Marker literals contain `[` `]` `=`; escape every ERE metacharacter so the
# results are identical under GNU grep AND ugrep (ugrep's `-F -x` whole-line
# count differs from GNU's, so we build an explicit anchored ERE instead).
regex_escape() { # literal -> ERE-escaped (works on GNU and ugrep)
  printf '%s' "$1" | sed 's/[][(){}.*+?^$|\\]/\\&/g'
}
line_exact() { # file literal -> count of lines exactly equal to the literal
  # `[[:space:]]*$` tolerates CRLF terminators (matrix logs are CRLF).
  grep -Ec "^$(regex_escape "$2")[[:space:]]*$" "$1" 2>/dev/null
}
line_pref() { # file literal -> count of lines STARTING with the literal
  grep -Ec "^$(regex_escape "$2")" "$1" 2>/dev/null
}
artifact() { # logfile ext -> dir/<cell>-<run>.<ext>  (classify/verify sidecar naming)
  local log="$1" ext="$2" dir run cell
  dir="${log%/*}"; run="${log##*/}"; run="${run%.log}"; cell="${dir##*/}"
  printf '%s/%s-%s.%s' "$dir" "$cell" "$run" "$ext"
}

# --- 1a seals ---------------------------------------------------------------
s1=$(git -C "$WT" rev-parse refs/seals/r02b-i3b-head 2>/dev/null)
s2=$(git -C "$WT" rev-parse refs/seals/r02b-i3ar2-evidence 2>/dev/null)
if [ "$s1" = "4d69764b517be78eac1305c93c4fa8737abf8f5a" ] && \
   [ "$s2" = "552c5e7dcd6f4e88de99d3313360ad5a4e56df1f" ]; then t=$P; else t=$F; fi
emit "1a" "sealed refs resolve" "$t"; [ "$t" = "$F" ] && fail=1

# --- 1b gate objects --------------------------------------------------------
ok=1
for c in 7a5230747049f353358a3bba05cba24b377db30d \
         34822ca454b3580b170f0b48ac2f96b642e0e175 \
         1a91ceb104c8c0b7506672f744ea8ccfd12910dc; do
  [ "$(git -C "$WT" cat-file -t "$c" 2>/dev/null)" = "commit" ] || ok=0
done
t=$P; [ $ok -eq 1 ] || { t=$F; fail=1; }
emit "1b" "gate-chain objects present" "$t"

# --- 2 manifest 105/105 -----------------------------------------------------
mok=$( (cd "$WS4" && sha256sum -c MANIFEST.sha256) 2>/dev/null | grep -c ': OK$' )
mfail=$( (cd "$WS4" && sha256sum -c MANIFEST.sha256) 2>/dev/null | grep -c 'FAILED\|No such file' )
t=$P; { [ "$mok" -eq 105 ] && [ "$mfail" -eq 0 ]; } || { t=$F; fail=1; }
emit "2" "manifest entries verified 105/105" "$t"

# --- 3a matrix counts -------------------------------------------------------
count_cell() { # cell -> number of runs with all three per-run files
  local cell="$1" n=0 log base
  for log in "$D/$cell"/run*.log; do
    [ -e "$log" ] || continue
    base="${log%.log}"
    [ -f "$base.cmd.txt" ] && [ -f "$base.runner.out" ] && n=$((n+1))
  done
  printf '%s' "$n"
}
n1=$(count_cell smp1); n2=$(count_cell smp2); n4=$(count_cell smp4)
t=$P
{ [ "$n1" -eq 3 ] && [ "$n2" -eq 10 ] && [ "$n4" -eq 10 ]; } || { t=$F; fail=1; }
emit "3a" "matrix run counts smp1=3 smp2=10 smp4=10" "$t"

# --- 3b smp1 BspOnly semantics ----------------------------------------------
b1=0
for log in "$D/smp1"/run*.log; do
  [ -e "$log" ] || continue
  cls="$(artifact "$log" classify.txt)"
  if [ "$(line_exact "$log" '[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets')" -ge 1 ] && \
     [ "$(line_exact "$log" '[R02BI3AF0] BSP-only before INIT')" -ge 1 ] && \
     [ "$(grep -Ec '^\[R02BI1\] topology frozen .*compatibility=BspOnly[[:space:]]*$' "$log")" -ge 1 ] && \
     [ "$(grep -c '^CLASSIFICATION=BspOnly$' "$cls" 2>/dev/null)" -ge 1 ]; then b1=$((b1+1)); fi
done
t=$P; [ "$b1" -eq 3 ] || { t=$F; fail=1; }
emit "3b" "smp1 BspOnly semantics 3/3" "$t"

# --- 3c smp2 Success aps=1 mask=0x3 ----------------------------------------
b2=0
for log in "$D/smp2"/run*.log; do
  [ -e "$log" ] || continue
  vf="$(artifact "$log" verify.txt)"
  if [ "$(line_exact "$log" '[R02BI3AR2] final online mask mask=0x3 expected_aps=1')" -ge 1 ] && \
     [ "$(line_pref "$log" '[R02BI3AR2] Online commit completed')" -ge 1 ] && \
     [ "$(line_pref "$log" '[R02BI3AR2] AP deadline honored')" -ge 1 ] && \
     [ "$(grep -c '^PASS: R2 Success aps=1 mask=0x3$' "$vf" 2>/dev/null)" -ge 1 ]; then b2=$((b2+1)); fi
done
t=$P; [ "$b2" -eq 10 ] || { t=$F; fail=1; }
emit "3c" "smp2 Success aps=1 mask=0x3 10/10" "$t"

# --- 3d smp4 Success aps=3 mask=0xf ----------------------------------------
b4=0
for log in "$D/smp4"/run*.log; do
  [ -e "$log" ] || continue
  vf="$(artifact "$log" verify.txt)"
  if [ "$(line_exact "$log" '[R02BI3AR2] final online mask mask=0xf expected_aps=3')" -ge 1 ] && \
     [ "$(line_pref "$log" '[R02BI3AR2] Online commit completed')" -ge 1 ] && \
     [ "$(line_pref "$log" '[R02BI3AR2] AP deadline honored')" -ge 1 ] && \
     [ "$(grep -c '^PASS: R2 Success aps=3 mask=0xf$' "$vf" 2>/dev/null)" -ge 1 ]; then b4=$((b4+1)); fi
done
t=$P; [ "$b4" -eq 10 ] || { t=$F; fail=1; }
emit "3d" "smp4 Success aps=3 mask=0xf 10/10" "$t"

# --- 3e sidecars exit124 + WS4-CANON-1 env ----------------------------------
sc=0
for cmd in "$D"/smp*/run*.cmd.txt; do
  [ -e "$cmd" ] || continue
  if grep -q '^iter1_exit_status=124$' "$cmd" && \
     grep -q '^ws4_env_string=WS4-CANON-1|' "$cmd"; then sc=$((sc+1)); fi
done
t=$P; [ "$sc" -eq 23 ] || { t=$F; fail=1; }
emit "3e" "sidecars exit124+env WS4-CANON-1 23/23" "$t"

# --- 3f verifier artifacts --------------------------------------------------
va=0
for log in "$D/smp1"/run*.log; do
  [ -e "$log" ] || continue
  cls="$(artifact "$log" classify.txt)"
  [ "$(grep -c '^CLASSIFICATION=BspOnly$' "$cls" 2>/dev/null)" -ge 1 ] && va=$((va+1))
done
for log in "$D/smp2"/run*.log "$D/smp4"/run*.log; do
  [ -e "$log" ] || continue
  vf="$(artifact "$log" verify.txt)"
  [ "$(grep -Ec '^PASS: R2 Success aps=[0-9]+ mask=0x[0-9a-f]+$' "$vf" 2>/dev/null)" -ge 1 ] && va=$((va+1))
done
t=$P; [ "$va" -eq 23 ] || { t=$F; fail=1; }
emit "3f" "verifier artifacts PASS 23/23" "$t"

# --- 4 porcelain ------------------------------------------------------------
porc=$(git -C "$WT" status --porcelain | wc -l)
t=$P; [ "$porc" -eq 0 ] || { t=$F; fail=1; }
emit "4" "worktree porcelain clean" "$t"

# --- VERDICT + EXIT ---------------------------------------------------------
if [ "$fail" -eq 0 ]; then
  printf 'VERDICT: PHASE 1 CLOSED\n'
  printf 'EXIT: 0\n'
  exit 0
else
  printf 'VERDICT: NARROW CORRECTION\n'
  printf 'EXIT: 1\n'
  exit 1
fi