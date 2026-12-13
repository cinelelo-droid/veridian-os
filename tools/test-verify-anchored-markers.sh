#!/usr/bin/env bash
# Fixture: positive serial markers must anchor at line start in the
# verify-r02bi3af / verify-r02bi3af0e / verify-r02bi3af0w /
# verify-r02bi3ar2-production / verify-r02b-ilc / verify-r02bi3a /
# verify-r02bi3ar2 log verifiers and the phase4/phase5/s10 matrix
# verify functions. One echoed line containing every marker must NOT pass;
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


# verify-r02bi3af: Success + PreInitRejectedRestored, incl. mid-line
# tokens (frequency_hz=, restore=verified) that count only on anchored
# [R02BI3AF] lines.
markersaf=(
  '[R02BI3AF] HPET calibration required'
  '[R02BI3AF] temporary HPET calibration transaction entered'
  '[R02BI3AF] calibration samples stable samples=5'
  '[R02BI3AF] HPET configuration restore verified'
  '[R02BI3AF] frequency source selected source=hpet-calibrated frequency_hz=3704183335'
  '[R02BI3AF] calibration protocol passed'
  '[R02A1] OBSERVE_BEFORE_USERLAND selected_mask=0x1 online_mask=0x1 ready_mask=0x1'
)
printf 'echo %s\n' "${markersaf[*]}" > "$tmp/forgedaf.log"
printf '%s\n' "${markersaf[@]}" > "$tmp/realaf.log"
bash tools/verify-r02bi3af-log.sh --log "$tmp/forgedaf.log" --mode Success --expect-aps 0 --expect-mask 0x1 >/dev/null 2>&1; check "af forged echo line refused" 1 $?
bash tools/verify-r02bi3af-log.sh --log "$tmp/realaf.log" --mode Success --expect-aps 0 --expect-mask 0x1 >/dev/null 2>&1; check "af anchored markers pass" 0 $?
printf 'echo [R02BI3AF] calibration rejected reason=x restore=verified; BSP-only before INIT\n' > "$tmp/forgedaf2.log"
printf '[R02BI3AF] calibration rejected reason=x restore=verified; BSP-only before INIT\n' > "$tmp/realaf2.log"
bash tools/verify-r02bi3af-log.sh --log "$tmp/forgedaf2.log" --mode PreInitRejectedRestored >/dev/null 2>&1; check "af forged reject line refused" 1 $?
bash tools/verify-r02bi3af-log.sh --log "$tmp/realaf2.log" --mode PreInitRejectedRestored >/dev/null 2>&1; check "af anchored reject line passes" 0 $?
# Real captured log still passes Success (smp1: aps=0 mask=0x1).
bash tools/verify-r02bi3af-log.sh --log kernel/logs/phase2/final/smp1/run01.log --mode Success --expect-aps 0 --expect-mask 0x1 >/dev/null 2>&1; check "af real smp1 log passes" 0 $?


# --- wave47 sweep: verify-r02b-ilc / verify-r02bi3a / verify-r02bi3ar2 ---
printf 'echo [R02BILC] A.1 selected-target snapshot mask=0x1 target_count=0 [R02BILC] no AP targets selected; BSP-only topology [R02BILC] selected-target protocol passed [R02BILC] target iteration complete attempts=0\n' > "$tmp/forgedilc.log"
printf '%s\n' '[R02BILC] A.1 selected-target snapshot mask=0x1 target_count=0' '[R02BILC] no AP targets selected; BSP-only topology' '[R02BILC] target iteration complete attempts=0' '[R02BILC] selected-target protocol passed' > "$tmp/realilc.log"
bash tools/verify-r02b-ilc-log.sh --log "$tmp/forgedilc.log" --smp 1 >/dev/null 2>&1; check "ilc forged echo line refused" 1 $?
bash tools/verify-r02b-ilc-log.sh --log "$tmp/realilc.log" --smp 1 >/dev/null 2>&1; check "ilc anchored markers pass" 0 $?

printf 'echo [R02BI3A] bootstrap clock selected [R02BI3A] clock frequency validated [R02BI3A] architectural deadline protocol passed [R02BI3A] INIT deadline honored [R02BI3A] SIPI deadline honored [R02BI3A] AP progress deadlines honored [R02BI2] AP online acknowledged [R02BI2] AP online acknowledged [R02BI2] AP online acknowledged\n' > "$tmp/forgedi3a.log"
printf '%s\n' '[R02BI3A] bootstrap clock selected' '[R02BI3A] clock frequency validated' '[R02BI3A] INIT deadline honored' '[R02BI3A] SIPI deadline honored' '[R02BI3A] AP progress deadlines honored' '[R02BI2] AP online acknowledged' '[R02BI2] AP online acknowledged' '[R02BI2] AP online acknowledged' '[R02BI3A] architectural deadline protocol passed' > "$tmp/reali3a.log"
bash tools/verify-r02bi3a-log.sh --log "$tmp/forgedi3a.log" --mode Success --expected-attempts 3 >/dev/null 2>&1; check "i3a forged echo line refused" 1 $?
bash tools/verify-r02bi3a-log.sh --log "$tmp/reali3a.log" --mode Success --expected-attempts 3 >/dev/null 2>&1; check "i3a anchored markers pass" 0 $?

printf '[R02BI3AR2] final online mask mask=0x3 expected_aps=1 [R02BI3AF] frequency source selected source=cpuid-0x15 frequency_hz=100 [R02BI3AF] calibration protocol passed [R02BI3AR2] AP Online arbitration won logical_id=1 attempt_epoch=1 [R02BI3AR2] Online commit completed logical_id=1 attempt_epoch=1 [R02BI3AR2] online mask updated logical_id=1 attempt_epoch=1 [R02BI3AR2] AP deadline honored logical_id=1 attempt_epoch=1\n' > "$tmp/forgedar2.log"
printf '%s\n' '[R02BI3AF] frequency source selected source=cpuid-0x15 frequency_hz=100' '[R02BI3AF] calibration protocol passed' '[R02BI3AR2] AP Online arbitration won logical_id=1 attempt_epoch=1' '[R02BI3AR2] Online commit completed logical_id=1 attempt_epoch=1' '[R02BI3AR2] online mask updated logical_id=1 attempt_epoch=1' '[R02BI3AR2] AP deadline honored logical_id=1 attempt_epoch=1' '[R02BI3AR2] final online mask mask=0x3 expected_aps=1' > "$tmp/realar2.log"
bash tools/verify-r02bi3ar2-log.sh --log "$tmp/forgedar2.log" --mode Success --expect-aps 1 --expect-mask 0x3 >/dev/null 2>&1; check "ar2 forged single line refused" 1 $?
bash tools/verify-r02bi3ar2-log.sh --log "$tmp/realar2.log" --mode Success --expect-aps 1 --expect-mask 0x3 >/dev/null 2>&1; check "ar2 anchored markers pass" 0 $?
printf 'echo [R02BI3AF] calibration rejected reason=x restore=verified; BSP-only before INIT\n' > "$tmp/forgedar2b.log"
printf '[R02BI3AF] calibration rejected reason=x restore=verified; BSP-only before INIT\n' > "$tmp/realar2b.log"
bash tools/verify-r02bi3ar2-log.sh --log "$tmp/forgedar2b.log" --mode PreInitRejectedRestored >/dev/null 2>&1; check "ar2 forged reject line refused" 1 $?
bash tools/verify-r02bi3ar2-log.sh --log "$tmp/realar2b.log" --mode PreInitRejectedRestored >/dev/null 2>&1; check "ar2 anchored reject line passes" 0 $?

# --- wave47 sweep: matrix verify functions (extracted, not run) ---
extract_fn(){ sed -n "/^$2() {/,/^}/p" "$1"; }
markersp4=('[PHASE4] virtio-pci transport initialized' '[PHASE4] broker provisioned virtio-blk' '[PHASE4] capability handoff complete' '[PHASE4] ring-3 driver active' '[PHASE4] dma translation verified' '[PHASE4] single round-trip PASS' '[PHASE4] clean shutdown / revocation PASS')
printf 'echo %s\n' "${markersp4[*]}" > "$tmp/forgedp4.log"
printf '%s\n' "${markersp4[@]}" > "$tmp/realp4.log"
eval "$(extract_fn tools/phase4_matrix.sh verify_log)"
verify_log "$tmp/forgedp4.log"; check "phase4 matrix forged echo line refused" 1 $?
verify_log "$tmp/realp4.log"; check "phase4 matrix anchored markers pass" 0 $?
eval "$(sed -n '/^MARKERS=(/,/^)/p' tools/phase5_matrix_recon.sh)"
eval "$(extract_fn tools/phase5_matrix_recon.sh verify_log)"
verify_log "$tmp/forgedp4.log"; check "phase5 recon matrix forged echo line refused" 1 $?
verify_log "$tmp/realp4.log"; check "phase5 recon matrix anchored markers pass" 0 $?
for mscript in tools/phase5_ws4_canon1_matrix.sh tools/phase5_vfs_ws4_canon1_matrix.sh; do
  eval "$(extract_fn "$mscript" verify_smp1)"
  eval "$(extract_fn "$mscript" verify_smp2)"
  printf 'echo [R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets [R02BI3AF0] BSP-only before INIT\n[R02BI1] topology frozen x compatibility=BspOnly\n' > "$tmp/forgedws4.log"
  printf '%s\n' '[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets' '[R02BI3AF0] BSP-only before INIT' '[R02BI1] topology frozen x compatibility=BspOnly' > "$tmp/realws4.log"
  verify_smp1 "$tmp/forgedws4.log"; check "$mscript smp1 forged echo line refused" 1 $?
  verify_smp1 "$tmp/realws4.log"; check "$mscript smp1 anchored markers pass" 0 $?
  printf 'echo [R02BI3AR2] final online mask mask=0x3 expected_aps=1\n[R02BI3AR2] Online commit completed\n[R02BI3AR2] AP deadline honored\n' > "$tmp/forgedws42.log"
  printf '%s\n' '[R02BI3AR2] final online mask mask=0x3 expected_aps=1' '[R02BI3AR2] Online commit completed' '[R02BI3AR2] AP deadline honored' > "$tmp/realws42.log"
  verify_smp2 "$tmp/forgedws42.log"; check "$mscript smp2 forged echo line refused" 1 $?
  verify_smp2 "$tmp/realws42.log"; check "$mscript smp2 anchored markers pass" 0 $?
done
eval "$(extract_fn tools/s10_matrix.sh verify_log_markers)"
printf 'echo [PHASE2] platform manifest frozen [PHASE2] device broker initialized [PMM] reservation self-test passed\n' > "$tmp/forgeds10.log"
printf '%s\n' '[PHASE2] platform manifest frozen ioapics=1 mask=0x1 installed=true' '[PHASE2] device broker initialized devices=1' '[PMM] reservation self-test passed (17 ranges)' > "$tmp/reals10.log"
verify_log_markers "$tmp/forgeds10.log"; check "s10 matrix forged echo line refused" 1 $?
verify_log_markers "$tmp/reals10.log"; check "s10 matrix anchored markers pass" 0 $?
verify_log_markers kernel/logs/phase2/final/smp1/run01.log; check "s10 markers real smp1 log passes" 0 $?


# --- wave47 sweep 2: validate_phase has_marker anchoring ---
for vscript in tools/validate_phase3.sh tools/validate_phase4.sh tools/validate_phase5_recon.sh; do
  eval "$(sed -n '/^has_marker() /p' "$vscript")"
  printf 'echo [PHASE4] single round-trip PASS\n' > "$tmp/forgedv.log"
  printf '[PHASE4] single round-trip PASS\n' > "$tmp/realv.log"
  has_marker "$tmp/forgedv.log" '[PHASE4] single round-trip PASS'; check "$vscript has_marker forged echo refused" 1 $?
  has_marker "$tmp/realv.log" '[PHASE4] single round-trip PASS'; check "$vscript has_marker anchored passes" 0 $?
done
has_marker kernel/logs/phase4/boot/phase4-g3-canon.log '[PHASE4] virtio-pci transport initialized'; check "phase4 real g3 log marker passes" 0 $?
has_marker kernel/logs/phase3/boots/amd/run01.log '[PHASE3] iommu roundtrip PASS'; check "phase3 real amd log marker passes" 0 $?
grep -q "index(\$0,\"\[IOMMU\]\")==1" tools/validate_phase3.sh; check "phase3 te token anchored to IOMMU line" 0 $?
grep -qF "'^\[CM\] booted" tools/validate_phase6.sh; check "phase6 CM marker anchored" 0 $?
grep -q "'^test result: ok'" tools/validate_phase6.sh; check "phase6 test-result anchored" 0 $?
grep -q "'^\\\\\[SVM\\\\\] CPUID" tools/run-qemu-linux-kvm.sh; check "linux probe SVM line anchored" 0 $?
printf 'echo [SVM] CPUID 0x8000000A decoded: np=true nrips=true\n' > "$tmp/forgedprobe.log"
grep -q '^\[SVM\] CPUID 0x8000000A decoded: .*np=true' "$tmp/forgedprobe.log"; check "linux probe forged echo refused" 1 $?
printf '[SVM] CPUID 0x8000000A decoded: revision=1 np=true nrips=true\n' > "$tmp/realprobe.log"
grep -q '^\[SVM\] CPUID 0x8000000A decoded: .*np=true' "$tmp/realprobe.log"; check "linux probe anchored passes" 0 $?

exit "$fail"
