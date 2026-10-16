#!/usr/bin/env bash
# build-linux-initramfs.sh — build the lane05 VGCP guest agent and pack
# the Linux guest initramfs (newc cpio) the phase-11.5 payload embeds.
#
# The guest agent (kernel/payloads/linux/agent/vgcp_agent.c) is a
# freestanding static x86-64 binary — no libc, raw syscalls — so it is
# compiled inside the WSL2 Ubuntu distro (the same toolchain lane04/05
# already use for the WSL2-KVM QEMU path) and packed with plain python3.
#
# Usage (Git Bash, repo root):
#   tools/build-linux-initramfs.sh [--mode exec|noexec|late|silent] \
#       [--out PATH] [--distro Ubuntu] [--fixture-dir DIR]
#
# Defaults: --mode noexec --out kernel/payloads/linux/initramfs.cpio
#   noexec is the checked-in default: it advertises only ratified feature
#   bits, so a plain `guest-control` host (gcp-exec OFF) can negotiate it —
#   an unknown HELLO feature bit fails closed on the host seam.
#   Use --mode exec only for hosts built WITH `gcp-exec`.
#
# --fixture-dir DIR additionally compiles a hosted variant of the agent
#   (-DVGCP_FIXTURE_MAIN) and emits the exact guest HELLO frame bytes for
#   each interesting mode as DIR/vgcp-hello-<mode>.bin — the r01a-host
#   tests feed those bytes into GuestChannel::feed_rx to prove the C
#   encoder and the Rust decoder agree bit-for-bit.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

mode="noexec"
out="kernel/payloads/linux/initramfs.cpio"
distro="Ubuntu"
fixture_dir=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --mode)   mode="${2:?missing mode}"; shift 2 ;;
        --out)    out="${2:?missing path}"; shift 2 ;;
        --distro) distro="${2:?missing distro}"; shift 2 ;;
        --fixture-dir) fixture_dir="${2:?missing dir}"; shift 2 ;;
        -h|--help) sed -n '2,22p' "${BASH_SOURCE[0]}"; exit 0 ;;
        *) echo "[ERROR] unknown argument: $1" >&2; exit 1 ;;
    esac
done

case "$mode" in
    exec|noexec|late|silent) ;;
    *) echo "[ERROR] --mode must be exec|noexec|late|silent" >&2; exit 1 ;;
esac

src="kernel/payloads/linux/agent/vgcp_agent.c"
[[ -f "$src" ]] || { echo "[ERROR] missing $src" >&2; exit 1; }

work="target/linux-guest-agent"
mkdir -p "$work"

# --- compile inside WSL2 (static, freestanding) -------------------------
win_root="$(pwd -W 2>/dev/null || pwd)"
wsl_src="$(wsl -d "$distro" -- wslpath -u "$win_root/$src" | tr -d '\r')"
wsl_out_dir="$(wsl -d "$distro" -- wslpath -u "$win_root/$work" | tr -d '\r')"

# MSYS2_ARG_CONV_EXCL=* keeps drvfs paths (/mnt/c/...) un-mangled on argv.
MSYS2_ARG_CONV_EXCL='*' wsl -d "$distro" -- bash -s -- "$wsl_src" "$wsl_out_dir" <<'EOF'
    set -e
    wsl_src="$1"; wsl_out_dir="$2"
    gcc -static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie \
        -O2 -Wall -Wextra -o "$wsl_out_dir/init" "$wsl_src"
    file "$wsl_out_dir/init" || true
EOF

[[ -s "$work/init" ]] || { echo "[ERROR] WSL build produced no $work/init" >&2; exit 1; }
echo "[BUILD] agent: $work/init ($(stat -c%s "$work/init" 2>/dev/null || wc -c < "$work/init") bytes)"

# --- optional byte-exact HELLO fixtures for host tests -----------------
if [[ -n "$fixture_dir" ]]; then
    mkdir -p "$fixture_dir"
    wsl_fixture_dir="$(wsl -d "$distro" -- wslpath -u "$win_root/$fixture_dir" | tr -d '\r')"
    MSYS2_ARG_CONV_EXCL='*' wsl -d "$distro" -- bash -s -- "$wsl_src" "$wsl_out_dir" "$wsl_fixture_dir" <<'EOF'
        set -e
        wsl_src="$1"; wsl_out_dir="$2"; wsl_fixture_dir="$3"
        gcc -O2 -Wall -Wextra -DVGCP_FIXTURE_MAIN -o "$wsl_out_dir/gen-hello" "$wsl_src"
        for m in exec noexec; do
            "$wsl_out_dir/gen-hello" "$m" > "$wsl_fixture_dir/vgcp-hello-$m.bin"
        done
        "$wsl_out_dir/gen-hello" exec exec-cmd > "$wsl_fixture_dir/vgcp-exec-command.bin"
EOF
    for m in exec noexec; do
        echo "[FIXTURE] $fixture_dir/vgcp-hello-$m.bin ($(wc -c < "$fixture_dir/vgcp-hello-$m.bin") bytes)"
    done
fi

# --- pack newc initramfs ------------------------------------------------
printf '%s\n' "$mode" > "$work/vgcp-mode"

python3 - "$work" "$out" <<'PY'
import os, stat, sys, time

work, out = sys.argv[1], sys.argv[2]

def hdr(ino, mode, nlink, size, rdev, name):
    fields = [ino, mode, 0, 0, nlink, int(time.time()), size,
              0, 0, rdev[0], rdev[1], len(name) + 1, 0]
    h = b"070701" + b"".join(f"{f & 0xffffffff:08x}".encode() for f in fields)
    return h + name.encode() + b"\0"

def pad4(blob):
    return blob + b"\0" * ((4 - len(blob) % 4) % 4)

entries = []
ino = 1
def add(name, mode, data=b"", rdev=(0, 0), nlink=1):
    global ino
    entries.append(pad4(hdr(ino, mode, nlink, len(data), rdev, name)) + pad4(data))
    ino += 1

F = stat.S_IFREG
D = stat.S_IFDIR
C = stat.S_IFCHR

add("dev",            D | 0o755, nlink=2)
add("dev/console",    C | 0o644, rdev=(5, 1))
add("dev/ttyS0",      C | 0o644, rdev=(4, 64))
add("dev/null",       C | 0o644, rdev=(1, 3))
add("vgcp-mode",      F | 0o644, open(os.path.join(work, "vgcp-mode"), "rb").read())
add("init",           F | 0o755, open(os.path.join(work, "init"), "rb").read())
entries.append(pad4(hdr(ino, 0, 1, 0, (0, 0), "TRAILER!!!")))
entries.append(b"\0" * 512)

blob = b"".join(entries)
os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
with open(out, "wb") as f:
    f.write(blob)
print(f"[PACK] {out}: {len(blob)} bytes, {len(entries)-1} entries")
PY
