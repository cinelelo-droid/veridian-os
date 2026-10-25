#!/usr/bin/env bash
# VeridianOS - CI Boot-Smoke Gate, Linux port of the DEFAULT profile of
# tools/ci-boot-smoke.ps1 (build via the tools/create-disk.ps1 recipe, stage
# the same ESP + initramfs, boot headless QEMU TCG, assert the ordered marker
# chain / reject list, optional scripted shell probe).
#
# Usage:
#   tools/ci-boot-smoke.sh [options]
#     --build-mode debug|release  default debug (same default as the .ps1)
#     --skip-build                reuse target/esp
#     --scripted-shell            socket-chardev serial + 8-step shell probe
#                                 (blank LF, help, echo hi, mem, ps, cap,
#                                 run spawn_exit, run hello - the last two
#                                 are a Linux-only extension covering the
#                                 init spawn service; the .ps1 has 6);
#                                 adds 2 agent banner markers (11 -> 13)
#                                 and rejects '[init] WARNING: spawn
#                                 service unavailable'
#     --extra-step 'cmd=>expect'  extra shell step (repeatable; with --scripted-shell)
#     --console-markers           Linux-only extension (NOT in the .ps1 default
#                                 profile): also require init's Phase-6
#                                 success line '[init] Interactive shell is
#                                 live on COM1' (printed only after console +
#                                 shell are up; '[shell] online' / '[console-srv]
#                                 TTY online' race each other, so neither is
#                                 ordered) and reject '[init] console stack
#                                 frame map failed'.
#                                 Cheap Phase-6 check when the full shell probe
#                                 is too slow for this TCG host.
#     --profile NAME              gate-profile row ported from the .ps1
#                                 $GateProfiles / $MarkerProfiles tables:
#                                   default    (no-flag behaviour)
#                                   storage    storage-d1 + StorageD1 staging,
#                                              16-marker D1 chain
#                                   storage-d2 same recipe, 42-marker D3b chain
#                                   virtio-net virtio-net(+storage-d1) +
#                                              StorageD1, blk + SLIRP net,
#                                              21-marker net chain
#                                 Non-default rows: smp 1 (row Smp; an
#                                 explicit --smp wins), QEMU extra args
#                                 '-machine q35 -device intel-iommu,
#                                 dma-translation=on' + scratch virtio-blk
#                                 (tools/build_d1_disk.py image, zeroed 8 MiB
#                                 fallback, deleted afterwards) [+ virtio-net
#                                 on '-netdev user'], all iommu_platform=on
#                                 disable-legacy=on; CPU 'max' (the row's
#                                 '-cpu max' overrides the base qemu64 in the
#                                 .ps1; CI_QEMU_CPU, if set, still wins);
#                                 default --qemu-timeout 600.
#     --storage-d1                create-disk.ps1 -StorageD1 parity: append
#                                 storage-d1 to kernel features, build+stage
#                                 virtio_blk_driver.elf, vfs_server.elf,
#                                 virtio_net_claimer.elf (release) and build
#                                 target/d1/storage-d1.img (implied by the
#                                 storage/storage-d2/virtio-net profiles)
#     --extra-marker STR          literal marker appended to the chain (repeatable)
#     --extra-reject STR          literal reject marker (repeatable)
#     --smp N                     default 4
#     --kernel-features F         cargo --features for veridian-kernel
#     --init-features F           cargo --features for init
#     --qemu-timeout S            default 240, or 480 with --scripted-shell
#                                 (the .ps1 uses 120 on a dedicated Windows
#                                 host; TCG on a shared 2-vCPU box needs
#                                 more headroom: the 6-step shell probe
#                                 measured 70 s alone and 208 s with one
#                                 other TCG guest running, release smp4)
#     --build-timeout S           default 0 = unbounded (cold builds)
#     --log-dir DIR               default <target-root>/target/ci-linux
#     --target-root DIR           gate another checkout (default: this repo)
#
# Exit codes (same contract as the .ps1):
#   0 PASS | 1 BOOT_FAIL (build fail/timeout, QEMU early exit, marker
#   timeout, infra) | 3 FATAL_MARKER (reject marker matched)
#   (2 LOCK_TIMEOUT is not used: no lane mutexes here.)
#
# Differences from the Windows gate, all non-functional for the boot:
#   * no .lck-build/.lck-qemu mutexes;
#   * BOOTX64.EFI PE TimeDateStamp/RSDS normalisation (repro only) skipped;
#   * the 64 MiB zero disk.img create-disk.ps1 writes (unused by QEMU,
#     which boots fat:rw:target/esp) is not written;
#   * OVMF from /usr/share/OVMF (CODE_4M + a fresh copy of VARS_4M) instead
#     of the downloaded edk2 nightly combined OVMF.fd.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BUILD_MODE=debug; SKIP_BUILD=0; SCRIPTED=0; SMP=4; KF=""; IF=""
QEMU_TIMEOUT=""; BUILD_TIMEOUT=0; LOG_DIR=""; EXTRA_STEPS=(); EXTRA_DRV=()
PROFILE=default; STORAGE_D1=0; SMP_SET=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --build-mode) BUILD_MODE="$2"; shift 2;;
    --skip-build) SKIP_BUILD=1; shift;;
    --scripted-shell) SCRIPTED=1; shift;;
    --extra-step) EXTRA_STEPS+=("--extra-step" "$2"); shift 2;;
    --extra-marker) EXTRA_DRV+=("--extra-marker" "$2"); shift 2;;
    --extra-reject) EXTRA_DRV+=("--extra-reject" "$2"); shift 2;;
    --console-markers) EXTRA_DRV+=(--extra-marker "[init] Interactive shell is live on COM1"
                                   --extra-reject "[init] console stack frame map failed"); shift;;
    --smp) SMP="$2"; SMP_SET=1; shift 2;;
    --profile) PROFILE="$2"; shift 2;;
    --storage-d1) STORAGE_D1=1; shift;;
    --kernel-features) KF="$2"; shift 2;;
    --init-features) IF="$2"; shift 2;;
    --qemu-timeout) QEMU_TIMEOUT="$2"; shift 2;;
    --build-timeout) BUILD_TIMEOUT="$2"; shift 2;;
    --log-dir) LOG_DIR="$2"; shift 2;;
    --target-root) ROOT="$(cd "$2" && pwd)"; shift 2;;
    -h|--help) sed -n '2,77p' "$0"; exit 0;;
    *) echo "unknown option: $1" >&2; exit 1;;
  esac
done
[[ "$BUILD_MODE" == debug || "$BUILD_MODE" == release ]] || { echo "bad --build-mode" >&2; exit 1; }

# ------------------------------------------------------------ profiles ----
# Marker chains copied verbatim from tools/ci-boot-smoke.ps1 $MarkerProfiles
# (comments there explain each marker's ordering guarantee).
PM_STORAGE=(
  '[BOOT] VeridianOS Bootloader'
  '[KERN] VeridianOS boot'
  '[KERN] BootInfo validated'
  '[KERN] Memory management initialized'
  '[PCI] device bdf='
  '[D1] blk device found'
  '[PHASE4] virtio-pci transport initialized'
  '[PHASE4] broker provisioned virtio-blk'
  '[D1] broker grant complete'
  'VeridianOS Phase V: Userland Transition'
  '[KERN] Found initramfs'
  '[LOADER] Process spawned and scheduled'
  '[SCHED] Scheduler started'
  '[init] Initramfs loaded successfully at ring 3!'
  "[init] Found and spawning 'registry.elf'"
  "[init] Found and spawning 'llm_agent.elf'"
)
PM_STORAGE_D2=(
  "${PM_STORAGE[@]}"
  "[init] Found and spawning 'vision_agent.elf'"
  "[init] Found and spawning 'virtio_blk_driver.elf'"
  "[init] Found and spawning 'vfs_server.elf'"
  '[VFS] alive'
  '[VFS] blk provider endpoint ok'
  '[D3] provider hello ok'
  '[D3] vfs server: mount ok'
  '[VFS] registered as vfs'
  '[D3] client read via server: PASS bytes=768'
  '[D3] client write via server: PASS bytes=48'
  '[D3] client sync via server: PASS'
  '[D3] vfs server: unmount ok'
  '[D3] vfs server: remount ok'
  '[D3] client persistence readback: PASS bytes=48'
  '[D3] client list via server: PASS files=4'
  '[D3] client stat via server: PASS size=512 miss=err'
  '[D3] client create via server: PASS files=5'
  '[D3] client delete via server: PASS files=4'
  '[D3] client persisted create: PASS files=5 bytes=512'
  '[D3] client persisted tombstone: PASS files=4 miss=err'
  '[D3] client persisted recreate: PASS bytes=256 files=4'
  '[D3] client write-boundary: PASS len512=done len513=err'
  '[D3] client reopen-write: PASS bytes=512 tail=kept'
  '[D3] client handle-bound: PASS max=16 refill=ok'
  '[D3] client stream-isolation: PASS files=2 gate=err'
  '[D3] client delete-busy: PASS open=err closed=ok'
)
PM_VIRTIO_NET=(
  '[BOOT] VeridianOS Bootloader'
  '[KERN] VeridianOS boot'
  '[PCI] device bdf='
  '[D1] blk device found'
  '[PHASE4] virtio-pci transport initialized'
  '[PHASE4] broker provisioned virtio-blk'
  '[NET] device found bdf='
  '[NET] virtio-pci transport initialized'
  '[NET] broker MMIO grant issued'
  '[NET] broker MMIO grant issued (msix)'
  '[NET] dma window hpa='
  '[NET] virtio-net found mac='
  '[NET] virtio msix armed'
  '[NET] device status DRIVER_OK'
  '[NET] rx buffers posted n=4'
  '[NET] tx ok'
  '[NET] irq wake path live'
  '[NET] dhcp offer ip='
  '[NET] icmp echo-reply from='
  '[NET] dns response rcode='
  '[NET] rx n='
)
# $GateProfiles rows: QemuExtraArgs minus '-cpu max' (handled as the CPU
# default below) with {BLKIMG} substituted after the scratch image exists.
Q_STORAGE=(-machine q35 -device intel-iommu,dma-translation=on
           -drive 'file={BLKIMG},if=none,id=testdrv,format=raw'
           -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on)
CHAIN=(); PROFILE_QARGS=(); ROW_KF=""; SCRATCH_BLK=0
case "$PROFILE" in
  default) ;;
  storage)    ROW_KF=storage-d1; CHAIN=("${PM_STORAGE[@]}");    PROFILE_QARGS=("${Q_STORAGE[@]}");;
  storage-d2) ROW_KF=storage-d1; CHAIN=("${PM_STORAGE_D2[@]}"); PROFILE_QARGS=("${Q_STORAGE[@]}");;
  virtio-net) ROW_KF=virtio-net; CHAIN=("${PM_VIRTIO_NET[@]}")
              PROFILE_QARGS=("${Q_STORAGE[@]}" -netdev user,id=n0
                             -device virtio-net-pci,netdev=n0,disable-legacy=on,iommu_platform=on);;
  *) echo "unknown --profile '$PROFILE' (valid: default, storage, storage-d2, virtio-net)" >&2; exit 1;;
esac
QEMU_CPU_DEFAULT="qemu64,+nx"
if [[ "$PROFILE" != default ]]; then
  STORAGE_D1=1; SCRATCH_BLK=1; QEMU_CPU_DEFAULT=max
  [[ $SMP_SET -eq 1 ]] || SMP=1
  [[ -n "$ROW_KF" ]] && KF="${ROW_KF}${KF:+,$KF}"
fi
if [[ $STORAGE_D1 -eq 1 && ",${KF// /}," != *",storage-d1,"* ]]; then
  KF="${KF:+$KF,}storage-d1"   # create-disk.ps1 -StorageD1 auto-append
fi
if [[ -z "$QEMU_TIMEOUT" ]]; then
  if [[ $SCRIPTED -eq 1 ]]; then QEMU_TIMEOUT=480
  elif [[ "$PROFILE" != default ]]; then QEMU_TIMEOUT=600
  else QEMU_TIMEOUT=240; fi
fi

export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
LOG_DIR="${LOG_DIR:-$ROOT/target/ci-linux}"
mkdir -p "$LOG_DIR"
LOG_DIR="$(cd "$LOG_DIR" && pwd)"
BUILD_LOG="$LOG_DIR/boot-smoke.build.log"
SERIAL_LOG="$LOG_DIR/boot-smoke.serial.log"
QEMU_OUT="$LOG_DIR/boot-smoke.qemu-out.log"
CMDS_LOG="$LOG_DIR/boot-smoke.commands.txt"
RESULT_FILE="$LOG_DIR/boot-smoke.result.txt"

ci() { echo "[CI-BOOT-SMOKE] $*"; }
finish() { # code reason
  local tip; tip="$(git -C "$ROOT" rev-parse --short=9 HEAD 2>/dev/null || echo '?')"
  echo "tip=$tip exit=$1 reason=$2" > "$RESULT_FILE"
  ci "exit=$1 tip=$tip ($2)"; exit "$1"
}

cd "$ROOT" || finish 1 "INFRA: cannot cd $ROOT"
ci "worktree: $ROOT @ $(git rev-parse --short=9 HEAD 2>/dev/null) mode=$BUILD_MODE smp=$SMP scripted=$SCRIPTED profile=$PROFILE kf='$KF' storage-d1=$STORAGE_D1"

# ---------------------------------------------------------------- build ----
UF="-C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
REL=(); [[ "$BUILD_MODE" == release ]] && REL=(--release)
T=target/x86_64-unknown-none

# Release-mode helper ELFs: stage exactly the ones the TARGET tree's own
# create-disk.ps1 builds (older trees predate memhog/deeprec/...), so the
# script can gate/bisect historical commits faithfully.
EXTRA_BINS=()
for b in hello spawn_exit fault_probe memhog memhog2 deeprec; do
  grep -q "\"$b\\\\Cargo.toml\"" tools/create-disk.ps1 2>/dev/null && [[ -f "$b/Cargo.toml" ]] && EXTRA_BINS+=("$b")
done
STAGE_HELLO_TXT=0; grep -q '"hello.txt"' tools/create-disk.ps1 2>/dev/null && STAGE_HELLO_TXT=1
# -StorageD1 ELFs: again only the ones the target tree's create-disk.ps1 builds.
D1_ELFS=()
if [[ $STORAGE_D1 -eq 1 ]]; then
  grep -q 'StorageD1' tools/create-disk.ps1 2>/dev/null || finish 1 "INFRA: profile '$PROFILE' not wired on this tree - create-disk.ps1 has no -StorageD1"
  grep -q 'virtio-blk-driver' tools/create-disk.ps1 && D1_ELFS+=(virtio_blk_driver)
  grep -q 'vfs_server.elf' tools/create-disk.ps1 && D1_ELFS+=(vfs_server)
  grep -q 'virtio-net-claimer' tools/create-disk.ps1 && D1_ELFS+=(virtio_net_claimer)
fi

build_all() {
  set -e
  has_kf() { [[ ",${KF// /}," == *",$1,"* ]]; }
  echo "[BUILD] bootloader ($BUILD_MODE)"
  RUSTFLAGS="-C link-arg=/Brepro" cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${REL[@]}"
  echo "[BUILD] kernel ($BUILD_MODE) features='$KF'"
  if [[ -n "$KF" ]]; then
    env -u RUSTFLAGS cargo build -p veridian-kernel --target x86_64-unknown-none "${REL[@]}" --features "$KF"
  else
    env -u RUSTFLAGS cargo build -p veridian-kernel --target x86_64-unknown-none "${REL[@]}"
  fi
  local initf=()
  [[ -n "$IF" ]] && initf+=(--features "$IF")
  has_kf r01c2-smp-migration && initf+=(--features r01c2-runtime)
  has_kf lane09-spawn-rollback-probe && initf+=(--features lane09-spawn-rollback-probe)
  has_kf lane09-untyped-drain-probe && initf+=(--features lane09-untyped-drain-probe)
  echo "[BUILD] init ($BUILD_MODE, default features = experimental-multiprocess) ${initf[*]}"
  RUSTFLAGS="-C link-arg=-Tinit/linker.ld $UF" cargo build -p init --target x86_64-unknown-none "${REL[@]}" "${initf[@]}"
  export RUSTFLAGS="-C link-arg=-Tagent.ld $UF"
  echo "[BUILD] registry ($BUILD_MODE)"
  cargo build -p registry --target x86_64-unknown-none "${REL[@]}"
  local llmf=(); has_kf lane09-heap-oom-probe && llmf+=(--features lane09-heap-oom-probe)
  echo "[BUILD] llm_agent ($BUILD_MODE)"
  cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none "${REL[@]}" "${llmf[@]}"
  echo "[BUILD] vision_agent ($BUILD_MODE)"
  cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none "${REL[@]}"
  for b in "${EXTRA_BINS[@]}"; do
    echo "[BUILD] $b (release, as create-disk.ps1)"
    cargo build --release --bin "$b" --manifest-path "$b/Cargo.toml" --target x86_64-unknown-none
  done
  for d in "${D1_ELFS[@]}"; do   # release regardless of mode, as create-disk.ps1
    case "$d" in
      virtio_blk_driver) echo "[BUILD] virtio-blk driver (storage-d1, release)"
        cargo build --bin virtio-blk-driver --manifest-path crates/virtio-blk-driver/Cargo.toml --target x86_64-unknown-none --release --features storage-d1
        cp "$T/release/virtio-blk-driver" target/virtio_blk_driver.elf;;
      vfs_server) echo "[BUILD] vfs_server (release)"
        cargo build -p vfs_server --target x86_64-unknown-none --release
        cp "$T/release/vfs_server" target/vfs_server.elf;;
      virtio_net_claimer) echo "[BUILD] virtio-net claimer (release)"
        cargo build --bin virtio-net-claimer --manifest-path crates/virtio-net-claimer/Cargo.toml --target x86_64-unknown-none --release
        cp "$T/release/virtio-net-claimer" target/virtio_net_claimer.elf;;
    esac
  done
  unset RUSTFLAGS
  echo "[BUILD] dummy.safetensors"
  python3 tools/generate_dummy.py
  cp "$T/$BUILD_MODE/llm_agent" target/llm_agent.elf
  for b in "${EXTRA_BINS[@]}"; do cp "$T/release/$b" "target/$b.elf"; done
  cp "$T/$BUILD_MODE/registry" target/registry.elf
  cp "$T/$BUILD_MODE/vision_agent" target/vision_agent.elf
  printf "Hello from the VeridianOS initramfs!\nThis file is served by 'cat' through the spawn service.\n" > target/hello.txt
  local entries=(registry.elf llm_agent.elf vision_agent.elf)
  for b in hello spawn_exit fault_probe deeprec memhog memhog2; do
    [[ " ${EXTRA_BINS[*]} " == *" $b "* ]] && entries+=("$b.elf")
  done
  entries+=(dummy.safetensors)
  [[ $STAGE_HELLO_TXT -eq 1 ]] && entries+=(hello.txt)
  for d in "${D1_ELFS[@]}"; do entries+=("$d.elf"); done
  echo "[IMAGE] initramfs entries: ${entries[*]}"
  (cd target && tar --format=ustar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf initramfs.tar "${entries[@]}")
  local objcopy; objcopy="$(find "$(rustc --print sysroot)/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n1)"
  [[ -n "$objcopy" ]] || { echo "[ERROR] llvm-objcopy not found (rustup component add llvm-tools-preview)"; return 1; }
  "$objcopy" -O binary "$T/$BUILD_MODE/veridian-kernel" "$T/$BUILD_MODE/veridian-kernel.bin"
  rm -rf target/esp
  mkdir -p target/esp/EFI/BOOT target/esp/EFI/veridian
  cp "target/x86_64-unknown-uefi/$BUILD_MODE/veridian-bootloader.efi" target/esp/EFI/BOOT/BOOTX64.EFI
  printf 'fs0:\\EFI\\BOOT\\BOOTX64.EFI\r\n' > target/esp/startup.nsh
  cp "$T/$BUILD_MODE/veridian-kernel.bin" target/esp/EFI/veridian/kernel.bin
  cp "$T/$BUILD_MODE/init" target/esp/EFI/veridian/init.elf
  cp target/initramfs.tar target/esp/EFI/veridian/initramfs.tar
  echo "[IMAGE] staged:"; find target/esp -type f -printf '        %P (%s bytes)\n'
  tar -tvf target/initramfs.tar
  if [[ $STORAGE_D1 -eq 1 ]]; then
    echo "[BUILD] deterministic D1 storage image (create-disk.ps1 parity)"
    python3 tools/build_d1_disk.py target/d1/storage-d1.img
  fi
}

if [[ $SKIP_BUILD -eq 0 ]]; then
  ci "build: create-disk recipe, mode=$BUILD_MODE (log: $BUILD_LOG)"
  SECONDS=0; rm -f "$LOG_DIR/.build-timeout"
  ( build_all ) > "$BUILD_LOG" 2>&1 &
  bpid=$!; wpid=""
  if [[ "$BUILD_TIMEOUT" -gt 0 ]]; then
    ( sleep "$BUILD_TIMEOUT"; touch "$LOG_DIR/.build-timeout"; pkill -TERM -P "$bpid"; kill -TERM "$bpid" ) 2>/dev/null &
    wpid=$!
  fi
  wait "$bpid"; rc=$?
  [[ -n "$wpid" ]] && { kill "$wpid" 2>/dev/null; wait "$wpid" 2>/dev/null; }
  [[ -f "$LOG_DIR/.build-timeout" ]] && { rm -f "$LOG_DIR/.build-timeout"; finish 1 "BUILD_TIMEOUT: exceeded ${BUILD_TIMEOUT}s (log: $BUILD_LOG)"; }
  [[ $rc -eq 0 ]] || { tail -n 30 "$BUILD_LOG"; finish 1 "BUILD_FAIL: exit=$rc (log: $BUILD_LOG)"; }
  ci "build: OK in ${SECONDS}s"
fi
[[ -f target/esp/EFI/BOOT/BOOTX64.EFI ]] || finish 1 "INFRA: ESP image missing ($ROOT/target/esp); run without --skip-build"

# ----------------------------------------------------------------- qemu ----
CODE=/usr/share/OVMF/OVMF_CODE_4M.fd; VARS_SRC=/usr/share/OVMF/OVMF_VARS_4M.fd
[[ -f $CODE ]] || { CODE=/usr/share/OVMF/OVMF_CODE.fd; VARS_SRC=/usr/share/OVMF/OVMF_VARS.fd; }
[[ -f $CODE && -f $VARS_SRC ]] || finish 1 "INFRA: OVMF not found (sudo apt install ovmf)"
command -v qemu-system-x86_64 >/dev/null || finish 1 "INFRA: qemu-system-x86_64 not found"
cp "$VARS_SRC" "$LOG_DIR/ovmf_vars.fd"
rm -f "$SERIAL_LOG" "$QEMU_OUT"

BLKIMG=""
if [[ $SCRATCH_BLK -eq 1 ]]; then   # $GateProfiles ScratchBlkImg
  BLKIMG="$LOG_DIR/storage-d1.scratch.img"; rm -f "$BLKIMG"
  if [[ -f tools/build_d1_disk.py ]] && python3 tools/build_d1_disk.py "$BLKIMG" | sed 's/^/[CI-BOOT-SMOKE]   /' && [[ -f "$BLKIMG" ]]; then
    ci "scratch blk img: build_d1_disk.py -> $BLKIMG"
  else
    ci "scratch blk img: builder unavailable; writing zeroed 8 MiB fallback"
    truncate -s 8M "$BLKIMG" || finish 1 "INFRA: scratch virtio-blk image creation failed at $BLKIMG"
  fi
  trap 'rm -f "$BLKIMG"' EXIT
  for i in "${!PROFILE_QARGS[@]}"; do PROFILE_QARGS[$i]="${PROFILE_QARGS[$i]//\{BLKIMG\}/$BLKIMG}"; done
fi

QARGS=(qemu-system-x86_64 -m 256M -monitor none -no-reboot -no-shutdown)
DRV=(--serial-log "$SERIAL_LOG" --commands-log "$CMDS_LOG" --qemu-out "$QEMU_OUT" --timeout "$QEMU_TIMEOUT" "${EXTRA_DRV[@]}")
for m in "${CHAIN[@]}"; do DRV+=(--chain-marker "$m"); done
if [[ $SCRIPTED -eq 1 ]]; then
  PORT="$(python3 -c 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])')"
  QARGS+=(-chardev "socket,id=ci_serial,host=127.0.0.1,port=$PORT,server=on,wait=on,logfile=${SERIAL_LOG//,/,,}" -serial chardev:ci_serial)
  DRV+=(--scripted-shell --serial-port "$PORT" "${EXTRA_STEPS[@]}")
else
  QARGS+=(-serial "file:$SERIAL_LOG")
fi
QARGS+=(-drive "if=pflash,format=raw,readonly=on,file=$CODE" -drive "if=pflash,format=raw,file=$LOG_DIR/ovmf_vars.fd"
        -drive "format=raw,file=fat:rw:$ROOT/target/esp" -display none -cpu "${CI_QEMU_CPU:-$QEMU_CPU_DEFAULT}" -smp "$SMP" -accel tcg "${PROFILE_QARGS[@]}")
ci "qemu: ${QARGS[*]}"
python3 "$SCRIPT_DIR/ci_boot_smoke_serial.py" "${DRV[@]}" -- "${QARGS[@]}" | tee "$LOG_DIR/boot-smoke.driver.log"
rc=${PIPESTATUS[0]}
line="$(grep 'RESULT ' "$LOG_DIR/boot-smoke.driver.log" | tail -n1)"
finish "$rc" "${line#*RESULT }"
