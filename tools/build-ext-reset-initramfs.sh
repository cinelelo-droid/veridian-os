#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ $# != 2 ]]; then
    echo "Usage: $0 KERNEL_BUILD OUTPUT_CPIO" >&2
    exit 2
fi
kernel_build="$1"
output="$2"
config="$kernel_build/.config"
generator="$kernel_build/usr/gen_init_cpio"
[[ -r "$config" && -x "$generator" ]] || {
    echo "[ext-reset] built kernel config/gen_init_cpio missing" >&2
    exit 1
}
work="$root/target/ext-reset-initramfs"
mkdir -p "$work" "$(dirname "$output")"
sysrq=0
if rg -q '^CONFIG_MAGIC_SYSRQ=y$' "$config"; then
    sysrq=1
    for flag in CONFIG_PROC_FS CONFIG_PROC_SYSCTL; do
        rg -q "^$flag=y$" "$config" || {
            echo "[ext-reset] sysrq-c gated on $flag=y" >&2
            exit 1
        }
    done
fi
echo "[ext-reset] config=$config"
sha256sum "$config"
rg '^(CONFIG_MAGIC_SYSRQ=|# CONFIG_MAGIC_SYSRQ |CONFIG_PROC_FS=|CONFIG_PROC_SYSCTL=|CONFIG_PANIC_TIMEOUT=)' "$config"
gcc -nostdlib -static -no-pie -Wl,--build-id=none -Wl,-e,_start \
    -DSYSRQ_AVAILABLE="$sysrq" "$root/tools/linux-guest/src/ext-reset-init.S" \
    -o "$work/init"
printf 'dir /dev 0755 0 0\nnod /dev/console 0600 0 0 c 5 1\ndir /proc 0755 0 0\nfile /init %s 0755 0 0\n' \
    "$work/init" > "$work/archive.list"
"$generator" -t 0 "$work/archive.list" > "$output"
echo "[ext-reset] trigger_sysrq=$sysrq init=$work/init output=$output"
sha256sum "$work/init" "$output"
cpio -it < "$output"
