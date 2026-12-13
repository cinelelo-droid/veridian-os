#!/usr/bin/env bash
# check-repro.sh — Native Alpha criterion 9: byte-reproducible boot image.
# Builds the ESP twice (tools/check-boot-smoke.sh --build-only --keep), each
# time with its OWN CARGO_TARGET_DIR and ESP/D1 dir, >= GAP seconds apart so
# any timestamp leak shows, then compares sha256 of every staged ESP artefact
# (BOOTX64.EFI, kernel.bin, init.elf, initramfs.tar), each tar member, the
# D1 disk and the intermediate ELFs/PE. Prints a table and PASS/FAIL.
#
# Usage: tools/check-repro.sh [--a DIR] [--b DIR] [--work DIR] [--gap S] [--keep]
# Wrap in `flock /home/user/locks/heavy.lock` on the shared box.
# Exit: 0 identical, 1 differ, 3 harness error.
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
ta=/tmp/tgt-repro-a; tb=/tmp/tgt-repro-b; work=/tmp/repro-work; gap=61; keep=0
while [[ $# -gt 0 ]]; do case "$1" in
  --a) ta="$2"; shift 2;; --b) tb="$2"; shift 2;; --work) work="$2"; shift 2;;
  --gap) gap="$2"; shift 2;; --keep) keep=1; shift;;
  -h|--help) sed -n 2,12p "$0"; exit 0;; *) echo "check-repro: unknown $1" >&2; exit 3;; esac; done
[[ "$ta" != "$tb" ]] || { echo "check-repro: --a and --b must differ" >&2; exit 3; }
rm -rf "$ta" "$tb" "$work"; mkdir -p "$work"
cleanup() { [[ "$keep" -eq 1 ]] || rm -rf "$ta" "$tb" "$work"; }
trap cleanup EXIT

build() { # <tag> <target dir>
  CARGO_TARGET_DIR="$2" RUN_ROOT="$work/$1" tools/check-boot-smoke.sh --build-only --keep \
    --esp "$work/$1/esp" --disk "$work/$1/d1.img" >"$work/$1.log" 2>&1 \
    || { echo "check-repro: build $1 failed (see $work/$1.log)" >&2; tail -5 "$work/$1.log" >&2; keep=1; exit 3; }
}
echo "[check-repro] build A -> $ta"; build a "$ta"
echo "[check-repro] waiting ${gap}s (timestamp separation)"; sleep "$gap"
echo "[check-repro] build B -> $tb"; build b "$tb"

for t in a b; do mkdir -p "$work/$t/tar"; tar -xf "$work/$t/esp/EFI/veridian/initramfs.tar" -C "$work/$t/tar"; done
files=("esp/EFI/BOOT/BOOTX64.EFI" "esp/EFI/veridian/kernel.bin" "esp/EFI/veridian/init.elf" \
       "esp/EFI/veridian/initramfs.tar" "d1.img")
for f in "$work"/a/tar/*; do files+=("tar/$(basename "$f")"); done
echo "tar -tvf: $(tar --full-time -tvf "$work/a/esp/EFI/veridian/initramfs.tar" | head -1)" >"$work/tarinfo"
rc=0; n=0
cmpf() { # <label> <fileA> <fileB>
  local ha hb st=SAME
  ha="$(sha256sum <"$2" | cut -c1-64)"; hb="$(sha256sum <"$3" | cut -c1-64)"
  if [[ "$ha" != "$hb" ]]; then st=DIFFER; rc=1; fi
  printf '%-7s %-44s %s %s\n' "$st" "$1" "${ha:0:16}" "${hb:0:16}"
  if [[ "$st" == DIFFER ]]; then echo "        differing bytes: $(cmp -l "$2" "$3" | wc -l); first offsets: $(cmp -l "$2" "$3" | head -8 | awk '{printf "%d ",$1-1}')"; fi
  n=$((n+1))
}
printf '%-7s %-44s %-16s %-16s\n' STATUS ARTEFACT sha256-A sha256-B
for f in "${files[@]}"; do cmpf "$f" "$work/a/$f" "$work/b/$f"; done
# intermediates: every top-level executable ELF + the UEFI PE
for f in "$ta"/x86_64-unknown-none/release/*; do
  [[ -f "$f" && -x "$f" ]] || continue
  b="$(basename "$f")"; cmpf "intermediate/$b" "$f" "$tb/x86_64-unknown-none/release/$b"
done
cmpf "intermediate/veridian-bootloader.efi" "$ta/x86_64-unknown-uefi/release/veridian-bootloader.efi" "$tb/x86_64-unknown-uefi/release/veridian-bootloader.efi"
cat "$work/tarinfo"
if [[ "$rc" -eq 0 ]]; then echo "[check-repro] PASS ($n artefacts byte-identical across two target dirs, builds >=${gap}s apart)"
else echo "[check-repro] FAIL"; keep=1; fi
exit "$rc"
