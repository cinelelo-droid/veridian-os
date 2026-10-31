#!/usr/bin/env bash
# closure_boot_matrix.sh — deterministic boot-matrix table generator for the
# Phase 1 closure bundle (directive B). No timestamps, no absolute paths in the
# table output. Reads the sealed WS4 evidence tree only.
#
# Usage: bash tools/closure_boot_matrix.sh <ws4-dir> <out-md> [out-gen]
#   ws4-dir  = kernel/logs/ws4 (evidence root)
#   out-md   = output markdown table file
#   out-gen  = optional stdout copy (progress + summary)

set -u
WS4="${1:?ws4-dir}"
OUT="${2:?out-md}"
GEN="${3:-}"
MATRIX="$WS4/matrix"

# --- helpers ---------------------------------------------------------------
count_exact() { # file, literal  -> count of exact whole-token lines
  grep -E "^$(printf '%s' "$2" | sed 's/[.[\*^$()+?{|]/\\&/g')[[:space:]]*$" "$1" 2>/dev/null | wc -l
}
count_pref() { # file, literal  -> count of lines STARTING with the whole token
  # (trailing fields permitted; used for Online-commit / AP-deadline-honored which
  #  carry clock=... logical_id=... attempt_epoch=... traffic after the token)
  grep -E "^$(printf '%s' "$2" | sed 's/[.[\*^$()+?{|]/\\&/g')[[:space:]]" "$1" 2>/dev/null | wc -l
}
has_at_least() { [ "$(count_exact "$1" "$2")" -ge "$3" ]; }
files_present() { # dir, runNN -> 0 if all three present
  for ext in log cmd.txt runner.out; do [ -f "$1/$2.$ext" ] || return 1; done
}

verdict=PASS
R1=0; R2=0; R4=0

{
  echo "# boot-matrix.md — Phase 1 closure bundle, directive B"
  echo ""
  echo "Generated deterministically by \`tools/closure_boot_matrix.sh\`. Every"
  echo "marker is a whole-token, end-anchored match against the sealed serial"
  echo "logs under \`kernel/logs/ws4/matrix/\`. Exit-124 semantics: PLAN.md:242"
  echo "(\`timeout --foreground 90s\`; exit 124 = EXPECTED idle-boot terminal of"
  echo "a booted monolithic kernel, NOT a failure)."
  echo ""
  echo "| cell | run | files | marker(s) | sidecar | verifier artifact | verdict |"
  echo "| --- | --- | --- | --- | --- | --- | --- |"
} > "$OUT"

mkrow() { # cell run files markers sidecar verifier verdict
  printf '| %s | %s | %s | %s | %s | %s | %s |\n' "$1" "$2" "$3" "$4" "$5" "$6" "$7" >> "$OUT"
}

# --- smp=1 (3 sanity runs): BspOnly, mask=0x1, aps=0 -----------------------
for i in 01 02 03; do
  run="run$i"; cell="smp1"; d="$MATRIX/smp1"; ok=1
  files_present "$d" "$run" || { ok=0; files="MISSING"; }
  [ $ok -eq 1 ] && files="log+cmd+runner"
  bsp=$(count_exact "$d/$run.log" '[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets')
  pre=$(count_exact "$d/$run.log" '[R02BI3AF0] BSP-only before INIT')
  frozen=$(grep -E '^\[R02BI1\] topology frozen .*compatibility=BspOnly[[:space:]]*$' "$d/$run.log" 2>/dev/null | wc -l)
  [ "$bsp" -ge 1 ] && [ "$pre" -ge 1 ] && [ "$frozen" -ge 1 ] || ok=0
  markers="BspOnly x$bsp; BSP-only x$pre; frozen+BspOnly x$frozen"
  sc=""
  grep -q '^iter1_exit_status=124$' "$d/$run.cmd.txt" 2>/dev/null && sc="exit124" || { ok=0; sc="NO-124"; }
  grep -q '^ws4_env_string=WS4-CANON-1|' "$d/$run.cmd.txt" 2>/dev/null && sc="$sc;env" || { ok=0; sc="$sc;NOENV"; }
  cls=$(grep -c '^CLASSIFICATION=BspOnly$' "$d/smp1-$run.classify.txt" 2>/dev/null)
  [ "$cls" -ge 1 ] || ok=0
  [ $ok -eq 1 ] && R1=$((R1+1)) || verdict=FAIL
  mkrow "$cell" "$run" "$files" "$markers" "$sc" "classify=BspOnly x$cls" "$([ $ok -eq 1 ] && echo PASS || echo FAIL)"
done

# --- smp=2 (10 runs): Success aps=1 mask=0x3 ------------------------------
for i in 01 02 03 04 05 06 07 08 09 10; do
  run="run$i"; cell="smp2"; d="$MATRIX/smp2"; ok=1
  files_present "$d" "$run" || { ok=0; files="MISSING"; }
  [ $ok -eq 1 ] && files="log+cmd+runner"
  fin=$(count_exact "$d/$run.log" '[R02BI3AR2] final online mask mask=0x3 expected_aps=1')
  com=$(count_pref "$d/$run.log" '[R02BI3AR2] Online commit completed')
  hon=$(count_pref "$d/$run.log" '[R02BI3AR2] AP deadline honored')
  [ "$fin" -ge 1 ] && [ "$com" -ge 1 ] && [ "$hon" -ge 1 ] || ok=0
  markers="final mask=0x3 aps=1 x$fin; commit x$com; honored x$hon"
  sc=""
  grep -q '^iter1_exit_status=124$' "$d/$run.cmd.txt" 2>/dev/null && sc="exit124" || { ok=0; sc="NO-124"; }
  grep -q '^ws4_env_string=WS4-CANON-1|' "$d/$run.cmd.txt" 2>/dev/null && sc="$sc;env" || { ok=0; sc="$sc;NOENV"; }
  vf=$(grep -c '^PASS: R2 Success aps=1 mask=0x3$' "$d/smp2-$run.verify.txt" 2>/dev/null)
  [ "$vf" -ge 1 ] || ok=0
  [ $ok -eq 1 ] && R2=$((R2+1)) || verdict=FAIL
  mkrow "$cell" "$run" "$files" "$markers" "$sc" "verify=PASS x$vf" "$([ $ok -eq 1 ] && echo PASS || echo FAIL)"
done

# --- smp=4 (10 runs): Success aps=3 mask=0xf ------------------------------
for i in 01 02 03 04 05 06 07 08 09 10; do
  run="run$i"; cell="smp4"; d="$MATRIX/smp4"; ok=1
  files_present "$d" "$run" || { ok=0; files="MISSING"; }
  [ $ok -eq 1 ] && files="log+cmd+runner"
  fin=$(count_exact "$d/$run.log" '[R02BI3AR2] final online mask mask=0xf expected_aps=3')
  com=$(count_pref "$d/$run.log" '[R02BI3AR2] Online commit completed')
  hon=$(count_pref "$d/$run.log" '[R02BI3AR2] AP deadline honored')
  [ "$fin" -ge 1 ] && [ "$com" -ge 1 ] && [ "$hon" -ge 1 ] || ok=0
  markers="final mask=0xf aps=3 x$fin; commit x$com; honored x$hon"
  sc=""
  grep -q '^iter1_exit_status=124$' "$d/$run.cmd.txt" 2>/dev/null && sc="exit124" || { ok=0; sc="NO-124"; }
  grep -q '^ws4_env_string=WS4-CANON-1|' "$d/$run.cmd.txt" 2>/dev/null && sc="$sc;env" || { ok=0; sc="$sc;NOENV"; }
  vf=$(grep -c '^PASS: R2 Success aps=3 mask=0xf$' "$d/smp4-$run.verify.txt" 2>/dev/null)
  [ "$vf" -ge 1 ] || ok=0
  [ $ok -eq 1 ] && R4=$((R4+1)) || verdict=FAIL
  mkrow "$cell" "$run" "$files" "$markers" "$sc" "verify=PASS x$vf" "$([ $ok -eq 1 ] && echo PASS || echo FAIL)"
done

# --- summary ---------------------------------------------------------------
{
  echo ""
  echo "## Summary"
  echo ""
  echo "| cell | runs | marker semantics | result |"
  echo "| --- | --- | --- | --- |"
  echo "| smp=1 | 3 | BspOnly, mask=0x1, aps=0 | **$R1/3** |"
  echo "| smp=2 | 10 | Success, aps=1, mask=0x3 | **$R2/10** |"
  echo "| smp=4 | 10 | Success, aps=3, mask=0xf | **$R4/10** |"
  echo ""
  echo "**Total: $((R1+R2+R4))/23** — bundle verdict for directive B: **$verdict**"
} >> "$OUT"

if [ -n "$GEN" ]; then
  echo "rows: smp1=$R1/3 smp2=$R2/10 smp4=$R4/10; verdict=$verdict" | tee "$GEN"
fi
[ "$verdict" = "PASS" ]