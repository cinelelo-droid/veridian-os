#!/usr/bin/env bash
# Direct QEMU invocation for lane01 evidence (mirrors tools/run-qemu.ps1 args,
# skips the build pipeline; ESP dir already staged).
set -u
cd "$(dirname "$0")/.."
QEMU="/c/Program Files/qemu/qemu-system-x86_64.exe"
# stdin feeder: wait for boot+phases to reach the shell, then type commands,
# then keep the pipe open so the stdio chardev never sees EOF.
{
  sleep "${INJECT_DELAY:-55}"
  printf 'help\n';    sleep 3
  printf 'mem\n';     sleep 3
  printf 'echo lane01-serial-ok\n'; sleep 3
  printf 'ps\n';      sleep 3
  printf 'cap\n';     sleep 3
  sleep "${HOLD:-120}"
} | timeout -s KILL "${RUN_FOR:-190}" "$QEMU" \
  -m 256M \
  -serial stdio \
  -no-reboot -no-shutdown \
  -bios target/ovmf/OVMF.fd \
  -drive format=raw,file=fat:rw:target/esp \
  -display none \
  -cpu qemu64,+nx \
  -smp 4
