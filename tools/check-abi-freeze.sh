#!/usr/bin/env bash
# check-abi-freeze.sh — Lane 9 ABI gate for the solo-integration lineage.
#
# SCOPE (scaffold era): on this lineage there is deliberately NO frozen
# manifest yet. `docs/ring0/ABI_POLICY.md` is the R0.0 scaffold policy: it
# names the surface (kernel/src/syscall/abi.rs + user-space twin) but
# closes no syscall numbers, and the ABI is explicitly UNSTABLE
# (ARCH-DECISION-2 §5, restated in both ABI sources' module docs).
# The Wave-1 amendment-gated freeze (freeze_manifest.py +
# conformance/abi-freeze-1.0.manifest.txt + ABI-FREEZE-1.0.md, as on
# wave1-integration c1c46da607a1) is therefore NOT portable here: its
# watched sources (R0_E1 contract, §7 wire files, decisions/ amendments)
# do not exist on this SHA, and its committed manifest freezes a
# different (VM/DMA/device, syscalls 0-77) surface. Porting it verbatim
# fails closed at "committed manifest missing" — that is the exact
# blocker for the full freeze, not this gate.
#
# What this gate DOES enforce, mechanically and without cargo/QEMU, is
# the whole automatable content of the scaffold policy plus the
# in-repo drift tests (kernel/tests/r01a-host/src/abi_gates.rs):
#   1. both ABI sources of truth exist (fail-closed otherwise);
#   2. the SYS_* name sets are IDENTICAL (no twin drift);
#   3. shared values are IDENTICAL (no silent renumbering);
#   4. kernel numeric numbering is dense from 0 (append-only, never insert);
#   5. INV-POSIX: no POSIX process/fd-model verb is a kernel SYS_* number;
#   6. wrapper↔number sync: every SYS_* referenced by
#      libveridian/src/syscalls.rs exists in the twin (see convention below).
#
# WRAPPER↔NUMBER CONVENTION (Wave-3, Lane 9): wrappers map to numbers by
# SYMBOL, never by literal. Each concrete wrapper passes exactly one SYS_*
# constant — imported via `use veridian_shared::syscall_abi::*` (the shared
# twin of the frozen pair), so wrapper values cannot drift independently —
# as RAX, either directly in inline asm (`inout("rax") SYS_*`) or as the
# first argument to the generic trampolines `syscall`/`syscall7` (which take
# `num: u64` and carry no mapping themselves). Many-to-one is allowed
# (SYS_RECV serves ipc_receive + ipc_receive_zero_copy; vspace_map_anon
# aliases request_heap), so the gate checks ⊆, not bijection. Partial
# coverage is expected in the scaffold era (26 of 50 numbers wrapped);
# unwrapped numbers need no wrapper.
#
# Standalone: run from anywhere, no arguments. Needs python3.
# Exit 0 = pass, 1 = violation.
set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
KERNEL_ABI="$ROOT/kernel/src/syscall/abi.rs"
SHARED_ABI="$ROOT/shared/src/syscall_abi.rs"
WRAPPERS="$ROOT/libveridian/src/syscalls.rs"

fail() { echo "FAIL: $1"; exit 1; }

[ -f "$KERNEL_ABI" ] || fail "kernel ABI source missing: $KERNEL_ABI"
[ -f "$SHARED_ABI" ] || fail "shared ABI twin missing: $SHARED_ABI"
[ -f "$WRAPPERS" ] || fail "libveridian wrappers missing: $WRAPPERS"
command -v python3 >/dev/null 2>&1 || fail "python3 not found"

python3 - "$KERNEL_ABI" "$SHARED_ABI" "$WRAPPERS" <<'EOF'
import re, sys

BANNED = ("OPEN OPENAT CREAT FORK VFORK CLONE DUP DUP2 DUP3 PIPE PIPE2 "
    "CLOSE FCNTL IOCTL EXEC EXECVE EXECV KILL TKILL GETPID GETPPID "
    "WAITPID WAIT4 MMAP MUNMAP MMAP2 BRK SBRK LSEEK SEEK STAT FSTAT "
    "LSTAT READ PREAD WRITE PWRITE READV WRITEV CHDIR FCHDIR GETCWD "
    "MKDIR RMDIR UNLINK RENAME LINK SYMLINK READLINK CHMOD FCHMOD UMASK "
    "SOCKET BIND_SOCK CONNECT ACCEPT SENDTO RECVFROM SETUID SETGID "
    "GETUID GETGID").split()
BANNED = {"SYS_" + b for b in BANNED}

def rows(path):
    decls = {}
    try:
        src = open(path).read().splitlines()
    except OSError as e:
        print(f"FAIL: cannot read {path}: {e}")
        sys.exit(1)
    for line in src:
        m = re.match(r"pub const (SYS_[A-Za-z0-9_]+)\s*:\s*\S+\s*=\s*(.*?);",
                     line.strip())
        if m:
            decls[m.group(1)] = m.group(2).strip()
    return decls

kernel = rows(sys.argv[1])
shared = rows(sys.argv[2])
if not kernel or not shared:
    print("FAIL: ABI sources must declare SYS_* constants")
    sys.exit(1)

only_k = sorted(set(kernel) - set(shared))
only_s = sorted(set(shared) - set(kernel))
if only_k or only_s:
    for n in only_k:
        print(f"FAIL: {n} only in kernel ABI (twin drift)")
    for n in only_s:
        print(f"FAIL: {n} only in shared twin (twin drift)")
    sys.exit(1)

vdiff = sorted(n for n in kernel if kernel[n] != shared[n])
if vdiff:
    for n in vdiff:
        print(f"FAIL: {n} value drift "
              f"(kernel `{kernel[n]}` vs shared `{shared[n]}`)")
    sys.exit(1)

nums = sorted(int(v) for v in kernel.values() if v.isdigit())
if nums != list(range(len(nums))):
    print(f"FAIL: kernel numbering not dense from 0: {nums}")
    sys.exit(1)

bad = sorted((set(kernel) | set(shared)) & BANNED)
if bad:
    for n in bad:
        print(f"FAIL: INV-POSIX violation: {n} — "
              "POSIX verbs live only in user-space")
    sys.exit(1)

wpath = sys.argv[3]
try:
    with open(wpath) as f:
        wsrc = f.read()
except OSError as e:
    print(f"FAIL: cannot read {wpath}: {e}")
    sys.exit(1)
wcode = "\n".join(l.split("//")[0] for l in wsrc.splitlines())

local = sorted({l.strip() for l in wcode.splitlines()
                if re.match(r"pub const SYS_", l.strip())})
if local:
    for l in local:
        print(f"FAIL: wrapper defines local {l.split()[2]} — "
              "wrappers must import SYS_* from the shared twin only")
    sys.exit(1)

if "veridian_shared::syscall_abi" not in wsrc:
    print("FAIL: wrappers do not import veridian_shared::syscall_abi "
          "(wrapper values would not track the twin)")
    sys.exit(1)

wrefs = sorted(set(re.findall(r"SYS_[A-Za-z0-9_]+", wcode)))
if not wrefs:
    print("FAIL: no SYS_* references in wrappers — gate vacuous")
    sys.exit(1)

unknown = [n for n in wrefs if n not in kernel]
if unknown:
    for n in unknown:
        print(f"FAIL: wrapper references {n}, absent from ABI twin "
              "(wrapper↔number drift)")
    sys.exit(1)

bad_rax = re.findall(r'inout\("rax"\)\s*(\d+)\s*=>', wcode)
bad_call = re.findall(r"syscall7?\(\s*(\d+)", wcode)
if bad_rax or bad_call:
    for v in sorted(set(bad_rax + bad_call)):
        print(f"FAIL: numeric syscall number {v} in wrappers — "
              "RAX must be symbolic (SYS_* or trampoline `num`)")
    sys.exit(1)

print(f"PASS: ABI twin in sync ({len(kernel)} SYS_* rows, "
      f"numbering dense 0..{nums[-1]}, INV-POSIX clean; "
      f"{len(wrefs)} wrapper SYS_* refs resolve in twin)")
EOF
