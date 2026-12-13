#!/usr/bin/env bash
# Fixture: positive serial markers must anchor at line start in the
# verify-r02bi3af0e / verify-r02bi3af0w / verify-r02bi3ar2-production
# log verifiers. One echoed line containing every marker must NOT pass;
# the same markers each at line start must pass.
set -u
cd "$(dirname "$0")/.." || exit 2
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
fail=0
check(){ # name expected_rc actual_rc
  if [[ "$2" == "$3" ]]; then echo "ok: $1 (rc=$3)"; else echo "FAIL: $1 expected rc=$2 got rc=$3"; fail=1; fi
}

markers0e=(
  '[R02BI3AF0E] BSP-exclusive pre-IF transaction entered'
  '[R02BI3AF0E] HPET config snapshot value=1'
  '[R02BI3AF0E] HPET timers quiescent timer_count=1'
  '[R02BI3AF0E] PM timer watchdog ready'
  '[R02BI3AF0E] HPET temporary enable written'
  '[R02BI3AF0E] HPET temporary enable readback passed'
  '[R02BI3AF0E] HPET counter progress observed'
  '[R02BI3AF0E] HPET original configuration restored'
  '[R02BI3AF0E] HPET restore readback passed'
  '[R02BI3AF0E] temporary enable protocol passed'
)
printf 'echo %s\n' "${markers0e[*]}" > "$tmp/forged0e.log"
printf '%s\n' "${markers0e[@]}" > "$tmp/real0e.log"
bash tools/verify-r02bi3af0e-log.sh --log "$tmp/forged0e.log" --mode success >/dev/null 2>&1; check "0e forged echo line refused" 1 $?
bash tools/verify-r02bi3af0e-log.sh --log "$tmp/real0e.log" --mode success >/dev/null 2>&1; check "0e anchored markers pass" 0 $?

markers0w=(
  '[R02BI3AF0W] FADT validated'
  '[R02BI3AF0W] PM timer descriptor validated'
  '[R02BI3AF0W] PM timer access prepared'
  '[R02BI3AF0W] PM timer width validated'
  '[R02BI3AF0W] PM timer progress observed'
  '[R02BI3AF0W] PM timer watchdog ready'
  '[R02BI3AF0W] prerequisite protocol passed'
)
printf 'quoted: %s\n' "${markers0w[*]}" > "$tmp/forged0w.log"
printf '%s\n' "${markers0w[@]}" > "$tmp/real0w.log"
bash tools/verify-r02bi3af0w-log.sh --log "$tmp/forged0w.log" --mode success >/dev/null 2>&1; check "0w forged quoted line refused" 1 $?
bash tools/verify-r02bi3af0w-log.sh --log "$tmp/real0w.log" --mode success >/dev/null 2>&1; check "0w anchored markers pass" 0 $?

printf 'x [R01C2] fixture registered\n' > "$tmp/forgedprod.log"
printf '[R01C2] fixture registered\n' > "$tmp/realprod.log"
bash tools/verify-r02bi3ar2-production.sh --log "$tmp/forgedprod.log" --profile r01c2-smp-migration >/dev/null 2>&1; check "production forged prefix refused" 1 $?
bash tools/verify-r02bi3ar2-production.sh --log "$tmp/realprod.log" --profile r01c2-smp-migration >/dev/null 2>&1; check "production anchored marker passes" 0 $?

exit "$fail"
