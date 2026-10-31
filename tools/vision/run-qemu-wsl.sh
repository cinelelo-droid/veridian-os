#!/bin/bash
# Runs the staged ESP under QEMU (WSL2/KVM or TCG). The repository path is
# derived from this script's location, so it works from any worktree.
set -u
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
ESP="$ROOT/target/esp"
LOG="$ROOT/target/vision-serial.log"
VARS=/tmp/vision-OVMF_VARS.fd
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$VARS"
rm -f "$LOG"
ACCEL="${1:-kvm}"
if [ "$ACCEL" = "kvm" ]; then
  ACCEL_ARGS="-accel kvm -cpu host"
else
  ACCEL_ARGS="-accel tcg -cpu max"
fi
qemu-system-x86_64 -machine q35 -m 256 -smp 1 $ACCEL_ARGS \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file="$VARS" \
  -drive format=raw,file=fat:rw:"$ESP" \
  -serial file:"$LOG" -display none -no-reboot &
PID=$!
for i in $(seq 1 300); do
  sleep 1
  if grep -q '\[vision-e2e\] PASS' "$LOG" 2>/dev/null; then kill $PID 2>/dev/null; wait $PID 2>/dev/null; echo "RESULT=PASS"; exit 0; fi
  if grep -q '\[vision-e2e\] FAIL' "$LOG" 2>/dev/null; then kill $PID 2>/dev/null; wait $PID 2>/dev/null; echo "RESULT=FAIL"; exit 1; fi
  if ! kill -0 $PID 2>/dev/null; then echo "RESULT=QEMU_EXIT"; exit 2; fi
done
kill $PID 2>/dev/null; wait $PID 2>/dev/null; echo "RESULT=TIMEOUT"; exit 3
