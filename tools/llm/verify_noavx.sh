#!/usr/bin/env bash
# Static proof that the LLM binaries contain no AVX/AVX2/AVX-512 instructions.
# Scalar SSE2 is allowed; VEX/EVEX mnemonics and YMM/ZMM registers are not.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SYSROOT="$(rustc --print sysroot)"
OBJDUMP="$(find "$SYSROOT/lib/rustlib" -type f -name 'llvm-objdump*' | head -n1 || true)"
if [[ -z "$OBJDUMP" ]]; then
    echo "[noavx] llvm-objdump not found under $SYSROOT" >&2
    exit 2
fi

if [[ $# -gt 0 ]]; then
    ELFS=("$@")
else
    ELFS=(
        "$ROOT/target/x86_64-unknown-none/release/llm_agent"
        "$ROOT/target/x86_64-unknown-none/release/llm_client"
    )
fi

status=0
out_dir="${NOAVX_OUT:-$ROOT/target/llm-demo}"
mkdir -p "$out_dir"
for elf in "${ELFS[@]}"; do
    if [[ ! -f "$elf" ]]; then
        echo "[noavx] missing ELF: $elf" >&2
        status=1
        continue
    fi
    name="$(basename "$elf")"
    disasm="$out_dir/${name}.disasm.txt"
    "$OBJDUMP" -d --no-show-raw-insn "$elf" >"$disasm"
    if grep -Eq '%[yz]mm|%zmm' "$disasm"; then
        echo "[noavx] FAIL $name: YMM/ZMM register reference" >&2
        grep -En '%[yz]mm|%zmm' "$disasm" | head -5 >&2
        status=1
        continue
    fi
    avx="$(awk '/^[[:space:]]*[0-9a-f]+:/ {print $2}' "$disasm" \
        | grep -E '^v' | grep -vE '^(verr|verw)$' | sort -u || true)"
    if [[ -n "$avx" ]]; then
        echo "[noavx] FAIL $name: VEX/EVEX mnemonics: $(echo "$avx" | tr '\n' ' ')" >&2
        status=1
        continue
    fi
    echo "[noavx] PASS $name (no AVX mnemonics, no YMM/ZMM)"
done
exit "$status"
