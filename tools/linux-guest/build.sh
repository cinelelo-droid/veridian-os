#!/usr/bin/env bash
# tools/linux-guest/build.sh — the LDD guest image build driver
# (Phase 38.6). Fetches the pinned Buildroot release, stages the
# recipe's board files, applies veridian_ldd_defconfig, and builds
# target/linux-guest/{bzImage,initramfs.cpio} — the payload pair the
# r37-k/r38-k records named verbatim. The K-leg consumer
# (run-qemu-linux-kvm.sh --linux-guest-smoke) was retired by Phase 39.4's
# in-kernel device-model removal; the recipe stays kept-test-infrastructure.
#
# Honest boundary: building the image is host-side evidence-of-recipe
# (H). The guest booting under the LDD is K (38-K-2), never claimed
# from this box.
set -euo pipefail

# This session exports BASH_ENV=/opt/.devin/devin_bash_env so every bash -c
# make spawns sources it. That env file does `return` early when
# __COG_BASH_ENV_SOURCED=1 is already set, which makes comment-only recipe
# lines ("@# ...", "# check-package ...") exit 1 and kills the build —
# and each bash -c re-exports the marker to deeper sub-makes, so a plain
# unset cannot win. Drop BASH_ENV entirely; nothing in the build needs it.
unset BASH_ENV || true

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
recipe_dir="$project_root/tools/linux-guest"
out_dir="$project_root/target/linux-guest"

# ── the pins (a released version >7 days old) ─────────────────────────
BUILDROOT_VERSION="2026.08"          # released 2026-09-04 (Last-Modified
                                     # on buildroot.org; verified at
                                     # recipe authoring on 2026-09-22)
BUILDROOT_TARBALL="buildroot-${BUILDROOT_VERSION}.tar.xz"
BUILDROOT_URL="https://buildroot.org/downloads/${BUILDROOT_TARBALL}"
BUILDROOT_SHA256="87aaca4164ea9d5c8085854953018263f7963f07c22e73a2a2185cc98c581c34"
BUILDROOT_DIR="$out_dir/buildroot-${BUILDROOT_VERSION}"
BOARD_DIR_REL="board/veridian-ldd"

jobs="$(nproc)"
timeout_s=0                          # 0 = unbounded
stage_only=0                         # 1 = stop after defconfig apply
fetch_only=0

usage() {
    cat <<'USAGE'
Usage: tools/linux-guest/build.sh [options]

  --jobs N            parallelism for make (default: nproc)
  --timeout SECONDS   bound the make phase; on expiry the partial build
                      tree is kept and the checkpoint is reported (0 = none)
  --configured-only   fetch + stage + apply defconfig + `make` the
                      configuration only; skip the compile (the bounded
                      verification form: config applied, tree ready)
  --fetch-only        fetch + sha256-verify + extract the tarball; stop
  -h | --help         this text

Outputs (the r37-k/r38-k expected-outputs record):
  target/linux-guest/bzImage        — LDD guest kernel (linux 7.1.13 via
                                      the Buildroot-pinned LATEST)
  target/linux-guest/initramfs.cpio — /init payload: busybox + the
                                      vsock-probe tool (newc, uncompressed)
USAGE
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --jobs) jobs="${2:?missing N}"; shift 2 ;;
        --timeout) timeout_s="${2:?missing seconds}"; shift 2 ;;
        --configured-only) stage_only=1; shift ;;
        --fetch-only) fetch_only=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "[ERROR] unknown argument: $1" >&2; exit 2 ;;
    esac
done

log()  { printf '%s\n' "$*"; }
die()  { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

need_cmd() { command -v "$1" >/dev/null 2>&1 || die "$1 not found"; }
for c in curl tar sha256sum make gcc g++ bison flex bc rsync cpio perl unzip file python3; do
    need_cmd "$c"
done

mkdir -p "$out_dir"
cd "$out_dir"

# ── 1. fetch + verify + extract ───────────────────────────────────────
if [[ ! -f "$BUILDROOT_TARBALL" ]]; then
    log "[FETCH] $BUILDROOT_URL"
    curl -fL --retry 3 -o "$BUILDROOT_TARBALL" "$BUILDROOT_URL" \
        || die "fetch failed — recipe is complete but the build is K-parked on fetch"
fi
sum="$(sha256sum "$BUILDROOT_TARBALL" | awk '{print $1}')"
[[ "$sum" == "$BUILDROOT_SHA256" ]] \
    || die "sha256 mismatch: got $sum expected $BUILDROOT_SHA256"
log "[FETCH] sha256 verified: $sum"

if [[ ! -d "$BUILDROOT_DIR" ]]; then
    tar -xf "$BUILDROOT_TARBALL"
fi
# Reproducibility pin (Phase 42.3): Buildroot's setlocalversion runs
# `git describe` inside this tree; extracted under the repo it walks up
# and emits `-g<veridian commit>-dirty` into gcc's --with-pkgversion —
# every artefact (vmlinux banner, IKCFG config.gz, busybox) then
# carries the enclosing repo's HEAD state and --verify drifts. An empty
# .git sentinel makes the walk-up fail closed: BR2_VERSION_FULL pins to
# the tarball's own BR2_VERSION. The source state is still pinned —
# separately — as source_commit in the release manifest.
: > "$BUILDROOT_DIR/.git"
log "[FETCH] tree: $BUILDROOT_DIR"
[[ "$fetch_only" -eq 0 ]] || exit 0

# ── 2. stage the recipe into the Buildroot tree ───────────────────────
board_dir="$BUILDROOT_DIR/$BOARD_DIR_REL"
mkdir -p "$board_dir" "$BUILDROOT_DIR/configs"
cp "$recipe_dir/defconfig" "$BUILDROOT_DIR/configs/veridian_ldd_defconfig"
cp "$recipe_dir/linux.fragment" "$board_dir/linux.fragment"
cp "$recipe_dir/post-build.sh" "$board_dir/post-build.sh"
chmod +x "$board_dir/post-build.sh"
rm -rf "$board_dir/rootfs-overlay" "$board_dir/src"
cp -a "$recipe_dir/rootfs-overlay" "$board_dir/rootfs-overlay"
cp -a "$recipe_dir/src" "$board_dir/src"
# a prebuilt static vbridge lands verbatim when the caller stages one
# (VBRIDGE_ELF env or --vbridge build-arg path); absent = recorded
if [[ -n "${VBRIDGE_ELF:-}" ]]; then
    mkdir -p "$board_dir/vbridge"
    cp "$VBRIDGE_ELF" "$board_dir/vbridge/vbridge"
    chmod +x "$board_dir/vbridge/vbridge"
    log "[STAGE] vbridge staged from VBRIDGE_ELF=$VBRIDGE_ELF"
else
    rm -rf "$board_dir/vbridge"
    log "[STAGE] vbridge absent — no guest crate in tree; recorded, not staged"
fi
log "[STAGE] board files at $BOARD_DIR_REL (+ configs/veridian_ldd_defconfig)"

# ── 3. configure ──────────────────────────────────────────────────────
make -C "$BUILDROOT_DIR" veridian_ldd_defconfig
log "[CONFIG] veridian_ldd_defconfig applied"

kernel_version="$(
    make -s -C "$BUILDROOT_DIR" printvars VARS=LINUX_VERSION 2>/dev/null \
        | sed -n 's/^LINUX_VERSION=//p' || true
)"
log "[CONFIG] buildroot=${BUILDROOT_VERSION} kernel=${kernel_version:-unresolved}"

if [[ "$stage_only" -eq 1 ]]; then
    log "[CONFIG] --configured-only: config applied, compile skipped"
    exit 0
fi

# ── 4. build ──────────────────────────────────────────────────────────
# MAINTAINER=touch: gcc release tarballs ship libcody/config.h.in a few
# hundred microseconds older than configure.ac, which would trigger
# maintainer-mode autotools rules. Touching is gcc's own documented
# escape (libcody Makefile: "or make MAINTAINER=touch").
log "[BUILD] make -j$jobs MAINTAINER=touch in $BUILDROOT_DIR (timeout=${timeout_s}s)"
build_rc=0
if [[ "$timeout_s" -gt 0 ]]; then
    set +e
    timeout --signal=TERM "${timeout_s}s" make -C "$BUILDROOT_DIR" -j"$jobs" MAINTAINER=touch
    build_rc=$?
    set -e
    if [[ "$build_rc" -ne 0 ]]; then
        log "[BUILD] exited rc=$build_rc — partial tree kept at $BUILDROOT_DIR/output"
        log "[BUILD] checkpoint only; rerun without --timeout to finish"
        exit "$build_rc"
    fi
else
    make -C "$BUILDROOT_DIR" -j"$jobs" MAINTAINER=touch
fi

# ── 5. publish the expected-outputs pair ──────────────────────────────
bz="$BUILDROOT_DIR/output/images/bzImage"
cpio_img="$BUILDROOT_DIR/output/images/rootfs.cpio"
[[ -r "$bz" && -r "$cpio_img" ]] || die "expected outputs missing under output/images/"
cp "$bz" "$out_dir/bzImage"
cp "$cpio_img" "$out_dir/initramfs.cpio"
log "[OUT] target/linux-guest/bzImage        <- $bz"
log "[OUT] target/linux-guest/initramfs.cpio <- $cpio_img"

# ── 6. validate with the runner's own payload checks ──────────────────
python3 - "$out_dir/bzImage" "$out_dir/initramfs.cpio" <<'PY'
import sys
from pathlib import Path

bz, init = Path(sys.argv[1]), Path(sys.argv[2])
image, cpio = bz.read_bytes(), init.read_bytes()

def u16(o): return int.from_bytes(image[o:o+2], "little")
def u32(o): return int.from_bytes(image[o:o+4], "little")

if not image: raise SystemExit("bzImage is empty")
if len(image) < 0x230: raise SystemExit("bzImage header too small")
sects = image[0x1f1]
setup_sects = 4 if sects == 0 else sects
prot_off = (setup_sects + 1) * 512
if u16(0x1fe) != 0xAA55: raise SystemExit("bzImage missing boot flag 0xAA55")
if image[0x202:0x206] != b"HdrS": raise SystemExit("bzImage missing HdrS")
proto = u16(0x206)
if proto < 0x0200: raise SystemExit(f"unsupported bzImage protocol 0x{proto:04x}")
if prot_off >= len(image): raise SystemExit("bzImage missing protected-mode payload")
if u32(0x214) == 0: raise SystemExit("bzImage code32_start is zero")
if not cpio: raise SystemExit("initramfs is empty")
if not cpio.startswith(b"070701"): raise SystemExit("initramfs is not newc")
trailer = cpio.find(b"TRAILER!!!")
if trailer < 0: raise SystemExit("initramfs missing TRAILER!!!")
if b"vsock-probe" not in cpio: raise SystemExit("initramfs missing vsock-probe")
if b"init" not in cpio: raise SystemExit("initramfs missing /init")

print(f"[LINUX] bzImage bytes={len(image)} boot_flag=0x{u16(0x1fe):04x} magic=HdrS protocol=0x{proto:04x} setup_sects={setup_sects} protected_offset=0x{prot_off:x} protected_bytes={len(image)-prot_off} code32_start=0x{u32(0x214):08x}")
print(f"[LINUX] initramfs bytes={len(cpio)} magic=070701 trailer_offset={trailer}")
print("[LINUX] initramfs members: /init + busybox + usr/bin/vsock-probe (vbridge absent — recorded)")
PY

# ── 7. the expected-outputs record (verbatim, r37-k/r38-k shape) ──────
cat <<EOF
[LDD-GUEST] expected outputs:
  target/linux-guest/bzImage        — guest kernel, built-in cmdline carrying console=tty0 console=ttyS0 console=hvc0
  target/linux-guest/initramfs.cpio — /init payload (busybox + vsock-probe; vbridge absent — recorded)
consumer (K legs — 38-K-2; retired by Phase 39.4 — the kernel-side
  smoke mode was removed with the era; record kept for the domain-side
  surface, never re-run on this box):
  tools/run-qemu-linux-kvm.sh --linux-guest-smoke \\
      --linux-kernel-path target/linux-guest/bzImage \\
      --linux-initramfs-path target/linux-guest/initramfs.cpio
buildroot=${BUILDROOT_VERSION} kernel=${kernel_version:-unresolved} sha256=${BUILDROOT_SHA256}
EOF
