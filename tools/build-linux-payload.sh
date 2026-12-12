#!/usr/bin/env bash
# tools/build-linux-payload.sh — L16 reproducible Linux payload builder.
#
# Builds the payload pair the L4/L5 consumers stage verbatim
# (target/linux-guest/{bzImage,initramfs.cpio} — see
# tools/run-qemu-linux-kvm.sh build_guest_carrier_disk and
# init/src/loader.rs DomainPayload members "bzImage"/"initramfs.cpio"):
#
#   assemble (default, offline, ~1 min)
#     kernel   — pinned committed bzImage (kernel/payloads/linux/bzImage,
#                sha256 verified against PINNED_KERNEL_SHA256 below;
#                --kernel PATH overrides and is recorded as such)
#     initramfs — deterministic uncompressed newc built from:
#                tools/linux-guest/payload-init        -> /init
#                static busybox (host, verified static) -> /bin/busybox
#                tools/linux-guest/src/payload-test.c  -> /usr/bin/payload-test
#                (compiled here with gcc -static)
#     plus a SHA256SUMS + payload-manifest.txt hash record in --out.
#     Two consecutive assemble runs on the same inputs must produce
#     byte-identical initramfs.cpio, payload-test and manifest.
#
#   --buildroot   full from-source rebuild via tools/linux-guest/build.sh
#                 (Buildroot 2026.08 pin; needs bison/flex + network,
#                 ~30-60 min), then the same hash manifest over its outputs.
#
#   --check       behavioral validation of an existing --out dir: bzImage
#                 boot-protocol header, newc structure/members, static
#                 busybox + payload-test, payload-test host run (rc 0,
#                 and rc 3 for `--fail`), SHA256SUMS agreement.
#
#   --boot        after assemble, direct QEMU -kernel/-initrd boot of the
#                 payload (proves the payload boots on a PC; the Veridian
#                 LDD carrier boot remains L4's leg). Runs in QEMU slot 2:
#                 tools/with-qemu-slot.sh when present in this tree, else
#                 flock /tmp/veridian-qemu-2.lock (identical lock file).
#                 Evidence is labelled KVM-local-direct or TCG-direct.
#
# Environment:
#   RUN_ROOT        boot-test log dir (default: <out>/boot-test)
#   BOOT_TIMEOUT    QEMU boot timeout seconds (default: 120)
#   ACCEL           kvm|tcg (default: kvm when /dev/kvm is writable, else tcg)
#   SOURCE_DATE_EPOCH  reproducibility epoch (default: 0)
#
# No cargo is involved: this lane changes no runtime code, so no cargo
# build runs and the group target dir is untouched.
set -euo pipefail
unset BASH_ENV || true

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
recipe_dir="$project_root/tools/linux-guest"

# The committed kernel pin. Re-aim deliberately: if the committed
# payload is refreshed, update this constant in the same commit and
# say so (plano R2 realign note).
PINNED_KERNEL_SHA256="255b9bcfd69050aa86f780c64349bfb8b95749c5d869cc67f41809241286f001"
PINNED_KERNEL_REL="kernel/payloads/linux/bzImage"

mode="assemble"
out_dir="$project_root/target/linux-guest"
kernel_override="${PAYLOAD_KERNEL:-}"
busybox_override="${PAYLOAD_BUSYBOX:-}"
run_root="${RUN_ROOT:-}"
boot_timeout="${BOOT_TIMEOUT:-120}"
accel="${ACCEL:-auto}"
source_date_epoch="${SOURCE_DATE_EPOCH:-0}"
buildroot_args=()

usage() {
    cat <<'USAGE'
Usage: tools/build-linux-payload.sh [options]

  --assemble            offline deterministic assemble (default)
  --buildroot [args..]  full rebuild via tools/linux-guest/build.sh
                        (remaining args pass through after `--`)
  --check               validate existing artifacts in --out (no build)
  --boot                assemble, then direct QEMU boot test (slot 2)
  --out DIR             output dir (default: target/linux-guest)
  --kernel PATH         bzImage to pin (default: committed payload)
  --busybox PATH        static busybox to stage (default: host busybox)
  --run-root DIR        boot log dir (default: $RUN_ROOT or <out>/boot-test)
  -h | --help           this text

Modes are exclusive except --boot (which implies --assemble first).
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --assemble) mode="assemble"; shift ;;
        --buildroot)
            mode="buildroot"; shift
            [[ "${1:-}" == "--" ]] && shift
            while [[ $# -gt 0 && "$1" != --out && "$1" != --kernel && "$1" != --busybox && "$1" != --run-root ]]; do
                buildroot_args+=("$1"); shift
            done
            ;;
        --check)  mode="check"; shift ;;
        --boot)   mode="boot"; shift ;;
        --out)    out_dir="${2:?missing DIR}"; shift 2 ;;
        --kernel) kernel_override="${2:?missing PATH}"; shift 2 ;;
        --busybox) busybox_override="${2:?missing PATH}"; shift 2 ;;
        --run-root) run_root="${2:?missing DIR}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1 (try --help)" ;;
    esac
done

# Relative --out / --run-root resolve against the project root.
[[ "$out_dir" = /* ]] || out_dir="$project_root/$out_dir"
[[ -n "$run_root" && "$run_root" != /* ]] && run_root="$project_root/$run_root"
[[ -n "$run_root" ]] || run_root="$out_dir/boot-test"

export SOURCE_DATE_EPOCH="$source_date_epoch"
export LC_ALL=C

# ── disk gate (plano-v2 §0.6: <8 GB stops builds/boots, <5 GB stops all)
free_gb() { df -P / | awk 'NR==2 {print int($4/1048576)}'; }
check_disk() {
    local free; free="$(free_gb)"
    log "[DISK] free=${free}GB (gate: builds/boots need >=8, everything needs >=5)"
    [[ "$free" -ge 5 ]] || die "disk gate: ${free}GB free (<5GB) — stopping everything"
    if [[ "$mode" != "check" ]]; then
        [[ "$free" -ge 8 ]] || die "disk gate: ${free}GB free (<8GB) — stopping build/boot (rerun with --check, or free space)"
    fi
}

need_cmd() { command -v "$1" >/dev/null 2>&1 || die "$1 not found"; }
for c in sha256sum gcc python3 tar file stat df awk; do need_cmd "$c"; done

is_static() {
    # file(1) wording is locale-stable enough for the static marker;
    # ldd is the second route ("not a dynamic executable").
    file "$1" 2>/dev/null | grep -q "statically linked" && return 0
    ldd "$1" 2>&1 | grep -qi "not a dynamic executable" && return 0
    return 1
}

sha_of() { sha256sum "$1" | awk '{print $1}'; }
size_of() { stat -c %s "$1"; }

# resolve_kernel: sets KERNEL_SRC, KERNEL_ORIGIN (pinned|override|buildroot)
resolve_kernel() {
    if [[ "$mode" == "buildroot" ]]; then
        KERNEL_SRC="$out_dir/bzImage"; KERNEL_ORIGIN="buildroot"
        return
    fi
    if [[ -n "$kernel_override" ]]; then
        KERNEL_SRC="$kernel_override"; KERNEL_ORIGIN="override"
        [[ "$KERNEL_SRC" = /* ]] || KERNEL_SRC="$project_root/$KERNEL_SRC"
    else
        KERNEL_SRC="$project_root/$PINNED_KERNEL_REL"; KERNEL_ORIGIN="pinned-committed"
    fi
    [[ -r "$KERNEL_SRC" ]] || die "kernel bzImage not readable: $KERNEL_SRC"
    if [[ "$KERNEL_ORIGIN" == "pinned-committed" ]]; then
        local got; got="$(sha_of "$KERNEL_SRC")"
        [[ "$got" == "$PINNED_KERNEL_SHA256" ]] \
            || die "pinned kernel sha256 mismatch: got $got expected $PINNED_KERNEL_SHA256 ($PINNED_KERNEL_REL) — re-aim the pin deliberately"
        log "[KERNEL] pinned sha256 verified: $got"
    fi
}

resolve_busybox() {
    if [[ -n "$busybox_override" ]]; then
        BUSYBOX_SRC="$busybox_override"
        [[ "$BUSYBOX_SRC" = /* ]] || BUSYBOX_SRC="$project_root/$BUSYBOX_SRC"
    elif command -v busybox >/dev/null 2>&1; then
        BUSYBOX_SRC="$(command -v busybox)"
    else
        die "no busybox found (pass --busybox PATH to a static binary)"
    fi
    [[ -x "$BUSYBOX_SRC" ]] || die "busybox not executable: $BUSYBOX_SRC"
    is_static "$BUSYBOX_SRC" || die "busybox is not statically linked: $BUSYBOX_SRC ($(file "$BUSYBOX_SRC"))"
    BUSYBOX_VERSION="$("$BUSYBOX_SRC" 2>&1 | head -n1 || true)"
    log "[BUSYBOX] static verified: $BUSYBOX_SRC — $BUSYBOX_VERSION"
}

compile_payload_test() {
    local dest="$1"
    gcc -static -O2 -s -Wl,--build-id=none \
        -ffile-prefix-map="$project_root=." -ffile-prefix-map="$recipe_dir=." \
        -Wdate-time -o "$dest" "$recipe_dir/src/payload-test.c"
    is_static "$dest" || die "compiled payload-test is not static: $(file "$dest")"
    log "[TESTBIN] compiled static payload-test <- tools/linux-guest/src/payload-test.c"
}

# stage_rootfs <staging-dir>: lay out the initramfs tree (files + symlinks;
# device nodes are added by the newc writer, which needs no mknod rights).
stage_rootfs() {
    local stage="$1"
    mkdir -p "$stage/bin" "$stage/usr/bin" "$stage/proc" "$stage/sys" \
             "$stage/dev" "$stage/tmp" "$stage/etc"
    install -m0755 "$recipe_dir/payload-init" "$stage/init"
    install -m0755 "$BUSYBOX_SRC" "$stage/bin/busybox"
    compile_payload_test "$stage/usr/bin/payload-test"
    ln -s busybox "$stage/bin/sh"
    ln -s busybox "$stage/bin/echo"
    ln -s busybox "$stage/bin/mount"
    ln -s busybox "$stage/bin/poweroff"
    ln -s busybox "$stage/bin/sleep"
    ln -s busybox "$stage/bin/grep"
    printf 'root:x:0:0:root:/root:/bin/sh\n' > "$stage/etc/passwd"
    printf 'veridian-l16\n' > "$stage/etc/hostname"
    # Normalize modes the writer records; mtimes are zeroed by the writer.
    chmod 0755 "$stage/init" "$stage/bin/busybox" "$stage/usr/bin/payload-test"
    chmod 0755 "$stage/bin" "$stage/usr" "$stage/usr/bin" "$stage/proc" \
               "$stage/sys" "$stage/dev" "$stage/tmp" "$stage/etc"
    chmod 1777 "$stage/tmp"
}

# write_newc <staging-dir> <out.cpio>: deterministic SVR4 newc writer.
# Entries sorted by name, ino sequential from 1, mtime/uid/gid fixed,
# device nodes encoded in the header (no privilege needed). Validated
# afterwards with `cpio -t` in --check, so a format slip fails loudly.
write_newc() {
    local stage="$1" dest="$2"
    python3 - "$stage" "$dest" <<'PY'
import os, stat, sys

stage, dest = sys.argv[1], sys.argv[2]
# name -> (kind, mode, rdevmajor, rdevminor, payload)
entries = {}
for root, dirs, files in os.walk(stage):
    for n in dirs + files:
        p = os.path.join(root, n)
        rel = os.path.relpath(p, stage)
        st = os.lstat(p)
        if stat.S_ISLNK(st.st_mode):
            entries[rel] = ("link", 0o120777, 0, 0, os.readlink(p).encode())
        elif stat.S_ISDIR(st.st_mode):
            entries[rel] = ("dir", stat.S_IMODE(st.st_mode) | 0o040000, 0, 0, b"")
        else:
            with open(p, "rb") as fh:
                entries[rel] = ("file", stat.S_IMODE(st.st_mode) | 0o100000, 0, 0, fh.read())
# device nodes the kernel console path needs (devtmpfs also provides them)
entries["dev/console"] = ("chr", 0o020620, 5, 1, b"")
entries["dev/null"] = ("chr", 0o020666, 1, 3, b"")
entries["dev/ttyS0"] = ("chr", 0o020620, 4, 64, b"")

def pad4(buf):
    return buf + b"\0" * ((4 - len(buf) % 4) % 4)

out = bytearray()
ino = 0
for name in sorted(entries):
    ino += 1
    _kind, mode, rmaj, rmin, data = entries[name]
    nlink = 2 if _kind == "dir" else 1
    hdr = "070701" + "".join("%08x" % v for v in (
        ino, mode, 0, 0, nlink, 0, len(data), 0, 0, rmaj, rmin,
        len(name) + 1, 0))
    rec = pad4(hdr.encode() + name.encode() + b"\0")
    rec += pad4(data)
    out += rec
ino += 1
hdr = "070701" + "".join("%08x" % v for v in (
    ino, 0o040755, 0, 0, 1, 0, 0, 0, 0, 0, 0, len("TRAILER!!!") + 1, 0))
out += pad4(hdr.encode() + b"TRAILER!!!\0")
out += b"\0" * ((512 - len(out) % 512) % 512)
with open(dest, "wb") as fh:
    fh.write(bytes(out))
print(f"[INITRAMFS] newc entries={len(entries)+1} bytes={len(out)}")
PY
}

publish_manifest() {
    local testbin="$1"
    mkdir -p "$out_dir"
    if [[ "$KERNEL_SRC" != "$out_dir/bzImage" ]]; then
        cp "$KERNEL_SRC" "$out_dir/bzImage"
    fi
    local bz_sha bz_size bb_sha tb_sha ir_sha ir_size gcc_ver
    bz_sha="$(sha_of "$out_dir/bzImage")"; bz_size="$(size_of "$out_dir/bzImage")"
    bb_sha="$(sha_of "$BUSYBOX_SRC")"
    tb_sha="$(sha_of "$testbin")"
    ir_sha="$(sha_of "$out_dir/initramfs.cpio")"; ir_size="$(size_of "$out_dir/initramfs.cpio")"
    gcc_ver="$(gcc --version | head -n1)"
    cp "$testbin" "$out_dir/payload-test"
    chmod 0755 "$out_dir/payload-test"
    ( cd "$out_dir" && sha256sum bzImage initramfs.cpio payload-test > SHA256SUMS )
    {
        echo "# L16 Linux payload manifest (tools/build-linux-payload.sh mode=$mode)"
        echo "kernel_origin=$KERNEL_ORIGIN kernel_source=$KERNEL_SRC"
        echo "bzImage.sha256=$bz_sha"
        echo "bzImage.bytes=$bz_size"
        echo "busybox_source=$BUSYBOX_SRC"
        echo "busybox.sha256=$bb_sha"
        echo "busybox.version=$BUSYBOX_VERSION"
        echo "payload-test.sha256=$tb_sha"
        echo "payload-test.source=tools/linux-guest/src/payload-test.c"
        echo "payload-test.compiler=$gcc_ver"
        echo "initramfs.cpio.sha256=$ir_sha"
        echo "initramfs.cpio.bytes=$ir_size"
        echo "initramfs.format=newc-uncompressed mtime=0 uid=0 gid=0 sorted-names"
        echo "source_date_epoch=$source_date_epoch"
        echo "buildroot_pin=2026.08 (tools/linux-guest/build.sh; used only in --buildroot mode)"
        echo "consumer=target/linux-guest/{bzImage,initramfs.cpio} (run-qemu-linux-kvm.sh carrier, loader.rs DomainPayload)"
    } > "$out_dir/payload-manifest.txt"
    log "[OUT] $out_dir/bzImage        sha256=$bz_sha bytes=$bz_size"
    log "[OUT] $out_dir/initramfs.cpio sha256=$ir_sha bytes=$ir_size"
    log "[OUT] $out_dir/payload-test   sha256=$tb_sha"
    log "[OUT] $out_dir/SHA256SUMS + payload-manifest.txt"
}

do_assemble() {
    resolve_kernel
    resolve_busybox
    local work stage
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' RETURN
    stage="$work/rootfs"
    stage_rootfs "$stage"
    mkdir -p "$out_dir"
    write_newc "$stage" "$out_dir/initramfs.cpio"
    publish_manifest "$stage/usr/bin/payload-test"
    log "[ASSEMBLE] done — run with --check to validate, --boot to boot-test"
}

do_buildroot() {
    local missing="" c
    for c in flex bison bc rsync cpio perl unzip curl; do
        command -v "$c" >/dev/null 2>&1 || missing="$missing $c"
    done
    [[ -z "$missing" ]] || die "buildroot prerequisites missing:$missing — install them (no payload is fabricated); the offline --assemble mode remains available"
    log "[BUILDROOT] delegating to tools/linux-guest/build.sh ${buildroot_args[*]:-}"
    "$recipe_dir/build.sh" "${buildroot_args[@]}"
    resolve_kernel
    # Buildroot publishes the pair itself; record the same manifest over
    # it. busybox/testbin here are the Buildroot rootfs members: extract
    # busybox + payload-test is not kept as standalone files, so the
    # manifest records the host busybox only when present and marks the
    # test binary by its in-archive member. For the hash record we reuse
    # a freshly compiled host payload-test for the standalone copy.
    # The manifest records a standalone busybox hash; the Buildroot
    # busybox lives inside its rootfs, so require a host static busybox
    # for the record (artifacts are already published by build.sh even
    # if this record step stops).
    resolve_busybox
    local work; work="$(mktemp -d)"; trap 'rm -rf "$work"' RETURN
    compile_payload_test "$work/payload-test"
    publish_manifest "$work/payload-test"
    log "[BUILDROOT] manifest recorded over Buildroot outputs in $out_dir"
}

do_check() {
    local bz="$out_dir/bzImage" ir="$out_dir/initramfs.cpio" tb="$out_dir/payload-test"
    [[ -r "$bz" ]] || die "check: missing $bz"
    [[ -r "$ir" ]] || die "check: missing $ir"
    [[ -x "$tb" ]] || die "check: missing/exec $tb"
    python3 - "$bz" "$ir" <<'PY'
import sys
from pathlib import Path
bz, ir = Path(sys.argv[1]), Path(sys.argv[2])
image, cpio = bz.read_bytes(), ir.read_bytes()
u16 = lambda o: int.from_bytes(image[o:o+2], "little")
u32 = lambda o: int.from_bytes(image[o:o+4], "little")
assert image, "bzImage empty"
assert len(image) >= 0x230, "bzImage header too small"
sects = image[0x1f1]; setup_sects = 4 if sects == 0 else sects
prot_off = (setup_sects + 1) * 512
assert u16(0x1fe) == 0xAA55, "bzImage missing boot flag 0xAA55"
assert image[0x202:0x206] == b"HdrS", "bzImage missing HdrS"
proto = u16(0x206); assert proto >= 0x0200, f"bzImage protocol 0x{proto:04x} < 0x0200"
assert prot_off < len(image), "bzImage missing protected-mode payload"
assert u32(0x214) != 0, "bzImage code32_start is zero"
assert cpio.startswith(b"070701"), "initramfs is not uncompressed newc"
assert b"TRAILER!!!" in cpio, "initramfs missing TRAILER!!!"
print(f"[CHECK] bzImage bytes={len(image)} magic=HdrS protocol=0x{proto:04x} protected_offset=0x{prot_off:x}")
print(f"[CHECK] initramfs bytes={len(cpio)} magic=070701")
PY
    local listing
    listing="$(cpio -t < "$ir" 2>/dev/null)" || die "check: cpio -t failed to list initramfs"
    for m in init bin/busybox bin/sh usr/bin/payload-test dev/console dev/null; do
        printf '%s\n' "$listing" | grep -qx "$m" || die "check: initramfs missing member $m"
    done
    log "[CHECK] initramfs members present: init bin/busybox bin/sh usr/bin/payload-test dev/console dev/null"
    is_static "$tb" || die "check: payload-test not static ($(file "$tb"))"
    local out rc
    out="$("$tb" 2>&1)"; rc=$?
    [[ $rc -eq 0 ]] || die "check: payload-test host run rc=$rc out=$out"
    printf '%s\n' "$out" | grep -q "\[L16-PAYLOAD-TEST\] ok" || die "check: payload-test missing ok marker: $out"
    log "[CHECK] payload-test host run rc=0 with ok marker"
    set +e; "$tb" --fail >/dev/null 2>&1; rc=$?; set -e
    [[ $rc -eq 3 ]] || die "check: payload-test --fail rc=$rc (want 3)"
    log "[CHECK] payload-test --fail rc=3 (negative path behavioral)"
    if [[ -r "$out_dir/SHA256SUMS" ]]; then
        ( cd "$out_dir" && sha256sum -c SHA256SUMS >/dev/null ) \
            || die "check: SHA256SUMS disagrees with artifacts in $out_dir"
        log "[CHECK] SHA256SUMS agrees with artifacts"
    else
        die "check: $out_dir/SHA256SUMS missing"
    fi
    log "[CHECK] PASS"
}

do_boot() {
    command -v qemu-system-x86_64 >/dev/null 2>&1 \
        || die "qemu-system-x86_64 not found"
    local bz="$out_dir/bzImage" ir="$out_dir/initramfs.cpio"
    [[ -r "$bz" && -r "$ir" ]] || die "boot: payload missing in $out_dir (assemble first)"
    mkdir -p "$run_root"
    local serial_log="$run_root/serial.log" qemu_out="$run_root/qemu.stdout"
    local accel_args cpu_args label
    if [[ "$accel" == "auto" ]]; then
        if [[ -w /dev/kvm ]]; then accel="kvm"; else accel="tcg"; fi
    fi
    case "$accel" in
        kvm)  accel_args=(-accel kvm); cpu_args=(-cpu host); label="KVM-local-direct" ;;
        tcg)  accel_args=(-accel tcg); cpu_args=(-cpu qemu64); label="TCG-direct" ;;
        *) die "unknown ACCEL: $accel (want kvm|tcg|auto)" ;;
    esac
    local qemu_cmd=(timeout "${boot_timeout}s" qemu-system-x86_64
        -m 512M -smp 1 -no-reboot -display none
        -kernel "$bz" -initrd "$ir"
        -append "console=ttyS0 panic=-1 l16payload"
        -serial "file:$serial_log"
        "${accel_args[@]}" "${cpu_args[@]}")
    log "[BOOT] evidence-label=$label accel=$accel timeout=${boot_timeout}s"
    log "[BOOT] RUN_ROOT=$run_root serial=$serial_log"
    log "[BOOT] command: ${qemu_cmd[*]}"
    : > "$serial_log"; : > "$qemu_out"
    local rc=0
    if [[ -x "$project_root/tools/with-qemu-slot.sh" ]]; then
        log "[BOOT] slot wrapper: tools/with-qemu-slot.sh 2"
        RUN_ROOT="$run_root" "$project_root/tools/with-qemu-slot.sh" 2 -- \
            "${qemu_cmd[@]}" >"$qemu_out" 2>&1 || rc=$?
    else
        log "[BOOT] slot wrapper absent on this branch; flock /tmp/veridian-qemu-2.lock (slot 2, same lock file as L9 wrapper)"
        flock /tmp/veridian-qemu-2.lock "${qemu_cmd[@]}" >"$qemu_out" 2>&1 || rc=$?
    fi
    log "[BOOT] qemu exit rc=$rc (124 = timeout; markers below decide)"
    [[ -s "$serial_log" ]] || die "boot: empty serial log $serial_log (see $qemu_out)"
    local missing=""
    for pat in "Linux version" "[L16-PAYLOAD] /init reached" \
               "[L16-PAYLOAD] busybox ok" "[L16-PAYLOAD-TEST] ok" \
               "[L16-PAYLOAD] payload-test rc=0"; do
        grep -qF "$pat" "$serial_log" || missing="$missing [$pat]"
    done
    if [[ -n "$missing" ]]; then
        log "[BOOT] FAIL ($label): missing markers:$missing"
        log "[BOOT] decisive serial tail:"
        tail -n 30 "$serial_log" || true
        die "boot test failed; serial log: $serial_log"
    fi
    log "[BOOT] PASS ($label): Linux version + /init + busybox + payload-test markers in $serial_log"
    grep -nE "Linux version|\[L16-PAYLOAD" "$serial_log" | head -n 20 || true
}

check_disk
case "$mode" in
    assemble) do_assemble ;;
    buildroot) do_buildroot ;;
    check) do_check ;;
    boot) do_assemble; do_boot ;;
    *) die "unhandled mode: $mode" ;;
esac
log "[L16] mode=$mode out=$out_dir done"
