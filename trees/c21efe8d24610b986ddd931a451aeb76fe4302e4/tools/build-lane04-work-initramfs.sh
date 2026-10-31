#!/usr/bin/env bash
# build-lane04-work-initramfs.sh — compile the lane04 work payload and
# pack its initramfs (newc cpio) for the linux-guest-embedded-payload
# kernel build.
#
# Payload (kernel/payloads/linux-lane04work/):
#   init            — interactive COM2 shell + GCP-responder spawner
#                     (same contract markers as linux-lane04shell)
#   sbin/vgcp-child — slim GCP responder bound to /dev/ttyS0 (COM1);
#                     drives the host guest_control channel to Ready
#   bin/lane04-workload — "guest does real work" proof binary
#   bin/spinsleep   — HLT-bound scheduling-latency probe
#   bin/busybox     — reused from kernel/payloads/linux-lane04shell
#                     (checked in there; not duplicated)
#
# Compiles inside the WSL2 Ubuntu distro (same toolchain as
# build-linux-initramfs.sh / the WSL2-KVM QEMU path) and packs with
# python3. Deterministic: cpio mtimes are 0.
#
# Usage (Git Bash, repo root):
#   tools/build-lane04-work-initramfs.sh [--distro Ubuntu] [--out PATH]
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

distro="Ubuntu"
out="kernel/payloads/linux-lane04work/initramfs.cpio"
payload="kernel/payloads/linux-lane04work"
busybox_src="kernel/payloads/linux-lane04shell/busybox"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --distro) distro="${2:?missing distro}"; shift 2 ;;
        --out)    out="${2:?missing path}"; shift 2 ;;
        -h|--help) sed -n '2,30p' "${BASH_SOURCE[0]}"; exit 0 ;;
        *) echo "[ERROR] unknown argument: $1" >&2; exit 1 ;;
    esac
done

for f in "$payload/init.c" "$payload/workload.c" "$payload/spinsleep.c" "$payload/vgcp_child.c" "$busybox_src"; do
    [[ -f "$f" ]] || { echo "[ERROR] missing $f"; exit 1; }
done

work="target/lane04-work-initramfs"
mkdir -p "$work/bin" "$work/sbin"

win_root="$(pwd -W 2>/dev/null || pwd)"
wsl_work="$(wsl -d "$distro" -- wslpath -u "$win_root/$work" | tr -d '\r')"
wsl_payload="$(wsl -d "$distro" -- wslpath -u "$win_root/$payload" | tr -d '\r')"
wsl_busybox="$(wsl -d "$distro" -- wslpath -u "$win_root/$busybox_src" | tr -d '\r')"

MSYS2_ARG_CONV_EXCL='*' wsl -d "$distro" -- bash -s -- "$wsl_work" "$wsl_payload" "$wsl_busybox" <<'EOF'
    set -e
    wsl_work="$1"; wsl_payload="$2"; wsl_busybox="$3"
    gcc -O2 -static -o "$wsl_work/init"          "$wsl_payload/init.c"
    gcc -O2 -static -o "$wsl_work/bin/lane04-workload" "$wsl_payload/workload.c"
    gcc -O2 -static -o "$wsl_work/bin/spinsleep" "$wsl_payload/spinsleep.c"
    gcc -O2 -static -o "$wsl_work/sbin/vgcp-child"   "$wsl_payload/vgcp_child.c"
    cp "$wsl_busybox" "$wsl_work/bin/busybox"
    for b in init bin/lane04-workload bin/spinsleep sbin/vgcp-child bin/busybox; do
        chmod 755 "$wsl_work/$b"
        file "$wsl_work/$b" | sed 's/^/[BUILD] /'
    done
EOF

[[ -s "$work/init" ]] || { echo "[ERROR] WSL build produced no $work/init"; exit 1; }

# --- pack newc initramfs (deterministic: mtime=0, fixed inode order) --
python3 - "$work" "$out" <<'PY'
import os, stat, sys

work, out = sys.argv[1], sys.argv[2]

def hdr(ino, mode, nlink, size, rdev, name):
    fields = [ino, mode, 0, 0, nlink, 0, size,
              0, 0, rdev[0], rdev[1], len(name) + 1, 0]
    return b"070701" + b"".join(f"{f & 0xffffffff:08x}".encode() for f in fields) \
        + name.encode() + b"\0"

def pad4(blob):
    return blob + b"\0" * ((4 - len(blob) % 4) % 4)

entries = []
ino = 1
def add(name, mode, data=b"", rdev=(0, 0), nlink=1):
    global ino
    entries.append(pad4(hdr(ino, mode, nlink, len(data), rdev, name)) + pad4(data))
    ino += 1

def add_file(path, name, mode=0o100755):
    add(name, stat.S_IFREG | mode, open(path, "rb").read())

def add_link(name, target):
    add(name, stat.S_IFLNK | 0o777, target.encode())

F = stat.S_IFREG
D = stat.S_IFDIR
C = stat.S_IFCHR

add("dev", D | 0o755, nlink=2)
add("dev/console", C | 0o644, rdev=(5, 1))
add("dev/ttyS0",  C | 0o644, rdev=(4, 64))
add("dev/null",   C | 0o644, rdev=(1, 3))
add("bin",  D | 0o755, nlink=2)
add("sbin", D | 0o755, nlink=2)
add("proc", D | 0o755, nlink=2)
add("sys",  D | 0o755, nlink=2)
add("tmp",  D | 0o777, nlink=2)

add_file(os.path.join(work, "init"), "init")
add_file(os.path.join(work, "sbin/vgcp-child"), "sbin/vgcp-child")
add_file(os.path.join(work, "bin/busybox"), "bin/busybox")
add_file(os.path.join(work, "bin/lane04-workload"), "bin/lane04-workload")
add_file(os.path.join(work, "bin/spinsleep"), "bin/spinsleep")

# busybox applet links — proven shell set plus the work extras.
applets = ("sh uname cat ls id whoami hostname pwd setsid cttyhack getty "
           "stty sleep mount env dmesg true echo printf free ps tty "
           "basename date df mkdir kill head wc sync umount").split()
for a in applets:
    add_link(f"bin/{a}", "busybox")

entries.append(pad4(hdr(ino, 0, 1, 0, (0, 0), "TRAILER!!!")))
entries.append(b"\0" * 512)

blob = b"".join(entries)
os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
with open(out, "wb") as f:
    f.write(blob)
print(f"[PACK] {out}: {len(blob)} bytes, {len(entries)-1} entries")
PY
