#!/usr/bin/env bash
# Reproducible QEMU TCG demo: build the kernel/init/agents, stage the trained
# INT4 checkpoint and the Ring 3 client, boot, and require real incremental
# tokens plus a confirmed cancellation.
#
# Usage: tools/llm/run_demo.sh [--no-build] [--build-only] [--timeout S]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

NO_BUILD=0
BUILD_ONLY=0
TIMEOUT_S=300
while [[ $# -gt 0 ]]; do
    case "$1" in
        --no-build) NO_BUILD=1; shift ;;
        --build-only) BUILD_ONLY=1; shift ;;
        --timeout) TIMEOUT_S="${2:?}"; shift 2 ;;
        *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
done

RUN="$ROOT/target/llm-demo"
ESP="$RUN/esp"
VER="$ESP/EFI/veridian"
STAGE="$RUN/stage"
MODEL="$ROOT/models/demo/veridian-tiny-v1-int4.vdm"
LOG="$RUN/qemu.log"
mkdir -p "$VER" "$STAGE"

AGENT_FLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
INIT_FLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

if [[ "$NO_BUILD" -eq 0 ]]; then
    if [[ ! -f "$MODEL" ]]; then
        echo "[demo] missing $MODEL; run: python -m tools.llm.train_demo" >&2
        exit 2
    fi
    echo "[demo] building bootloader..."
    cargo build -p veridian-bootloader --release --target x86_64-unknown-uefi
    echo "[demo] building kernel (default features)..."
    cargo build -p veridian-kernel --target x86_64-unknown-none
    echo "[demo] building init..."
    RUSTFLAGS="$INIT_FLAGS" cargo build -p init --target x86_64-unknown-none
    echo "[demo] building registry + vision agent..."
    RUSTFLAGS="$AGENT_FLAGS" cargo build -p registry --target x86_64-unknown-none
    RUSTFLAGS="$AGENT_FLAGS" cargo build -p vision_agent --target x86_64-unknown-none
    echo "[demo] building llm_agent (release) + llm_client (release)..."
    RUSTFLAGS="$AGENT_FLAGS" cargo build -p llm_agent --release --target x86_64-unknown-none
    RUSTFLAGS="$AGENT_FLAGS" cargo build -p llm_client --release --target x86_64-unknown-none

    echo "[demo] static no-AVX scan..."
    tools/llm/verify_noavx.sh | tee "$RUN/noavx.txt"
fi

BOOT="$ROOT/target/x86_64-unknown-uefi/release/veridian-bootloader.efi"
KERNEL="$ROOT/target/x86_64-unknown-none/debug/veridian-kernel"
INIT="$ROOT/target/x86_64-unknown-none/debug/init"
REG="$ROOT/target/x86_64-unknown-none/debug/registry"
VISION="$ROOT/target/x86_64-unknown-none/debug/vision_agent"
AGENT="$ROOT/target/x86_64-unknown-none/release/llm_agent"
CLIENT="$ROOT/target/x86_64-unknown-none/release/llm_client"
for f in "$BOOT" "$KERNEL" "$INIT" "$REG" "$VISION" "$AGENT" "$CLIENT"; do
    [[ -f "$f" ]] || { echo "[demo] missing artifact: $f" >&2; exit 2; }
done

SYSROOT="$(rustc --print sysroot)"
OBJCOPY="$(find "$SYSROOT/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n1 || true)"
[[ -n "$OBJCOPY" ]] || { echo "[demo] llvm-objcopy not found" >&2; exit 2; }

rm -rf "$ESP" "$STAGE"
mkdir -p "$ESP/EFI/BOOT" "$VER" "$STAGE"
cp "$BOOT" "$ESP/EFI/BOOT/BOOTX64.EFI"
"$OBJCOPY" -O binary "$KERNEL" "$VER/kernel.bin"
cp "$INIT" "$VER/init.elf"
cp "$REG" "$STAGE/registry.elf"
cp "$AGENT" "$STAGE/llm_agent.elf"
cp "$VISION" "$STAGE/vision_agent.elf"
cp "$CLIENT" "$STAGE/llm_client.elf"
cp "$MODEL" "$STAGE/llm_model.vdm"
( cd "$STAGE" && tar --format=ustar -cf "$VER/initramfs.tar" \
    registry.elf llm_agent.elf vision_agent.elf llm_client.elf llm_model.vdm )

if [[ "$BUILD_ONLY" -eq 1 ]]; then
    echo "[demo] build/stage complete: $ESP"
    exit 0
fi

OVMF_CODE="$ROOT/target/ovmf/OVMF_CODE.fd"
OVMF_VARS="$ROOT/target/ovmf/OVMF_VARS.fd"
if [[ ! -f "$OVMF_CODE" || ! -f "$OVMF_VARS" ]]; then
    echo "[demo] missing OVMF firmware under target/ovmf" >&2
    exit 2
fi
cp "$OVMF_VARS" "$RUN/OVMF_VARS.fd"

QEMU="${QEMU:-}"
if [[ -z "$QEMU" ]]; then
    if command -v qemu-system-x86_64 >/dev/null 2>&1; then
        QEMU="$(command -v qemu-system-x86_64)"
    elif [[ -x "/c/Program Files/qemu/qemu-system-x86_64.exe" ]]; then
        QEMU="/c/Program Files/qemu/qemu-system-x86_64.exe"
    else
        echo "[demo] qemu-system-x86_64 not found" >&2
        exit 2
    fi
fi

winpath() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -m "$1"
    else
        printf '%s\n' "$1"
    fi
}
WESP="$(winpath "$ESP")"
WCODE="$(winpath "$OVMF_CODE")"
WVARS="$(winpath "$RUN/OVMF_VARS.fd")"
WLOG="$(winpath "$LOG")"
: >"$LOG"

QEMU_ARGS=(
    -accel tcg
    -cpu qemu64
    -machine q35
    -m 256M
    -smp 1
    -serial "file:$WLOG"
    -no-reboot
    -no-shutdown
    -display none
    -drive "format=raw,file=fat:rw:$WESP"
    -drive "if=pflash,format=raw,readonly=on,file=$WCODE"
    -drive "if=pflash,format=raw,file=$WVARS"
)
{
    echo "qemu=$QEMU"
    echo "args=${QEMU_ARGS[*]}"
    echo "model=$MODEL"
    echo "model_sha256=$(sha256sum "$MODEL" | awk '{print $1}')"
    echo "started=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} >"$RUN/run.env"

echo "[demo] booting QEMU TCG (timeout ${TIMEOUT_S}s)..."
"$QEMU" "${QEMU_ARGS[@]}" &
QPID=$!
ok=0
for ((i = 0; i < TIMEOUT_S; i++)); do
    sleep 1
    if grep -q '\[llm_client\] demo complete' "$LOG" 2>/dev/null; then
        ok=1
        break
    fi
    if ! kill -0 "$QPID" 2>/dev/null; then
        break
    fi
done
sleep 1
kill -9 "$QPID" 2>/dev/null || true
wait "$QPID" 2>/dev/null || true

TOKENS=$(grep -c '\[llm_client\] token id=' "$LOG" 2>/dev/null || true)
{
    echo "finished=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "client_complete=$ok"
    echo "tokens=$TOKENS"
} >>"$RUN/run.env"

check() {
    if ! grep -q "$1" "$LOG"; then
        echo "[demo] GATE FAIL missing: $1" >&2
        return 1
    fi
}
fail=0
check '\[llm_agent\] model loaded' || fail=1
check '\[llm_agent\] selfcheck OK' || fail=1
check '\[llm_agent\] registered with naming server' || fail=1
check '\[llm_client\] found llm_agent endpoint' || fail=1
check '\[llm_client\] DONE' || fail=1
check '\[llm_client\] CANCELLED' || fail=1
check '\[llm_client\] demo complete' || fail=1
if [[ "${TOKENS:-0}" -lt 27 ]]; then
    echo "[demo] GATE FAIL token count ${TOKENS:-0} < 27" >&2
    fail=1
fi
if grep -q '\[llm_client\] FAIL' "$LOG"; then
    echo "[demo] GATE FAIL client reported FAIL" >&2
    fail=1
fi

if [[ "$fail" -ne 0 ]]; then
    echo "[demo] log tail:" >&2
    tail -80 "$LOG" >&2
    exit 1
fi

echo "[demo] PASS tokens=$TOKENS"
grep -E '\[llm_agent\] (model loaded|selfcheck|kv_bytes|session|prefill|done|cancelled|reaping)|\[llm_client\] (open|prompt|token|DONE|CANCELLED|closed|demo)' "$LOG" | tail -60
