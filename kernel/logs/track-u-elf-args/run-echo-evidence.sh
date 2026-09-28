#!/usr/bin/env bash
set -euo pipefail
cd /home/ubuntu/repos/veridian-os

esp_dir="target/runs/boot-smoke-20260928-111329/esp"
blk_disk="target/runs/boot-smoke-20260928-111329/d1.img"
run_root="kernel/logs/track-u-elf-args"
serial_base="$run_root/logs/track-u-echo.com1"
log="$run_root/logs/track-u-echo.serial.log"

mkdir -p "$(dirname "$serial_base")"
rm -f "$serial_base.in" "$serial_base.out" "$log"
mkfifo "$serial_base.in" "$serial_base.out"
exec 8<>"$serial_base.in"
cat "$serial_base.out" >> "$log" &
drain=$!

iommu="intel-iommu,intremap=on"
qemu-system-x86_64 -device intel-iommu,help 2>&1 | grep -q dma-translation \
    && iommu="intel-iommu,dma-translation=on,intremap=on"

cp /usr/share/OVMF/OVMF_VARS_4M.fd /tmp/OVMF_VARS-echo.fd

timeout --foreground 900s qemu-system-x86_64 \
    -accel tcg -cpu max -machine q35 -m 256M -smp 1 \
    -chardev "pipe,id=com1,path=$serial_base" -serial chardev:com1 \
    -monitor none -no-reboot -no-shutdown \
    -device "$iommu" \
    -drive "format=raw,file=fat:rw:$esp_dir" \
    -drive "file=$blk_disk,if=none,id=testdrv,format=raw" \
    -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on" \
    -drive "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd" \
    -drive "if=pflash,format=raw,file=/tmp/OVMF_VARS-echo.fd" \
    -display none >>"$log" 2>&1 &
qemu=$!

# wait for the shell prompt, then inject the echo leg over the console door
for i in $(seq 1 600); do
    grep -aq "veridian> " "$log" 2>/dev/null && break
    sleep 1
done
printf 'export ECHO_V=lit\n' >&8
sleep 5
printf 'run echo a b\n' >&8
sleep 20
printf 'run echo\n' >&8
sleep 15
printf 'quit\n' >&8
sleep 15

kill $qemu $drain 2>/dev/null || true
wait $qemu 2>/dev/null || true
echo "=== done ==="
