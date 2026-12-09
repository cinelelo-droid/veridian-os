#!/usr/bin/env bash
# check-cspace-slots.sh — Lane 9 CPtr slot-convention gate (Wave-4, option a;
# Wave-5 ad-hoc child-slot audit folded in, see S3/E1 below).
#
# SCOPE: registry/loader/init-spawned-child CPtr slot conventions. The kernel
# bootstrap CSpace layout, the child-CSpace slot map, the ADR-0005
# agent-memory grant pool, and the legacy init-spawned server-child
# notification slots are a static cross-crate contract with no runtime
# check: a renumbering in one file silently mis-delivers caps in another.
# This gate pins the canon and enforces sync, mechanically and without
# cargo/QEMU. Needs bash+python3.
#
# SLOT CONVENTION (audited at solo-integration tip 0b4001c50):
#
#   Canon S1 — shared/src/syscall_abi.rs owns the kernel bootstrap CSpace:
#     CSPACE_SELF_SLOT=0, CSPACE_BOOTSTRAP_UNTYPED_SLOT=1,
#     CSPACE_IOPORT_SLOT=2, CSPACE_INTERRUPT_SLOT=3, CSPACE_POLICY_SLOT=30;
#     AGENT_MEM_UNTYPED_SLOTS=[24,25,26,27,28] (ADR-0005 grant pool, five
#     buddy-safe 4 MiB untypeds living in the ROOT cnode).
#   Canon S2 — libveridian/src/types.rs owns the child-CSpace slot map:
#     CHILD_CSPACE_SELF_SLOT=0, CHILD_CSPACE_REGISTRY_SLOT=1,
#     CHILD_CSPACE_SCRATCH_FRAME_SLOT=2, CHILD_CSPACE_SELF_ENDPOINT_SLOT=3,
#     CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT=256,
#     CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT=272,
#     CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT=288,
#     CHILD_CSPACE_VIRTIO_DEVICE_SLOT=320; LLM_WORKER_COUNT=3.
#     (libveridian re-exports AGENT_MEM_UNTYPED_SLOTS from shared, so the
#     grant pool has a single value source by construction.)
#   Mirror K1 — kernel/src/cap/space.rs keeps private ROOT_*_SLOT consts that
#     must equal the S1 values (ROOT_SELF=0, ROOT_UNTYPED=1, ROOT_IOPORT=2,
#     ROOT_INTERRUPT=3, ROOT_POLICY=30). ROOT_FRAME_UNTYPED_SLOT=23 is
#     kernel-internal (no shared twin) and must stay disjoint from the
#     AGENT_MEM pool (same root cnode).
#   Alias L2 — init/src/registry_srv.rs keeps ONE pinned local alias
#     (CHILD_CSPACE_REGISTRY_SLOT) because the registry payload link section
#     (.registry_srv.text) cannot link libveridian; its value must equal S2.
#   Canon S3 (Wave-5 audit, CANON verdict) — init/src/runtime.rs:80-81 owns
#     the legacy init-spawned server-child notification pair:
#     CHILD_SRV_WAIT_NOTIF_SLOT=10, CHILD_SRV_SIGNAL_NOTIF_SLOT=11.
#     Covers the shmem, console, and shell children, which predate the
#     loader agent map: every such child waits on slot 10 and signals slot
#     11. Per-child occupants differ (shmem: P2C/C2P; console:
#     CON_NOTIF/SHELL_NOTIF; shell: SHELL_NOTIF/CON_NOTIF) but the
#     wait-10/signal-11 direction is uniform. Before Wave-5 these were raw
#     10/11 literals on BOTH the spawn side (cnode_copy dest: main.rs:3909,
#     :3912, :5277, :5280, :5295, :5298) and the payload side (*_wait/
#     *_signal arg: main.rs:1143, :1162, :4436, :4451, :4618, :4924),
#     linked only by comments — including two stale comments naming
#     SHMEM_NOTIF_P2C_SLOT / SHMEM_NOTIF_C2P_SLOT symbols that never
#     existed (removed).
#   Carve-out E1 (Wave-5 audit, CARVE-OUT verdict) — init/src/runtime.rs
#     ECHO_SERVICE_ENDPOINT_SLOT=2 / ECHO_SENDONLY_ENDPOINT_SLOT=3 are
#     deliberately NOT in S2 and need no gate pin. WHY: the echo child is a
#     legacy init-spawned test service whose cspace aligns with S2 only at
#     slots 0/1 (self via CHILD_CSPACE_SELF_SLOT, registry via
#     CHILD_CSPACE_REGISTRY_SLOT); its slots 2/3 carry endpoint caps, not
#     the S2 scratch-frame/self-endpoint, because the echo service has no
#     loader-provided scratch frame. Both consts are single-sourced in
#     runtime.rs:44-45 and used symbolically at every site — spawn
#     (main.rs:1415-1430 cnode_copy/cnode_mint, main.rs:1596-1606 R01B3
#     echo CSpace setup) and payload (main.rs:878 caps array, :903 recv,
#     :922/:933/:946 replies) — so parent and child cannot drift apart;
#     a value pin would only restate the single source. Verified 2026-12-09:
#     no raw 2/3 cspace literals exist (remaining `, 2)`/`, 3)` hits are CPU
#     ids in tcb_migrate/tcb_create and string lengths in shell_write_str/
#     raw_eq, not slots).
#   Lookalikes examined and EXCLUDED (not child slots, must stay raw):
#     main.rs:369 cnode_move root-cnode move-test scratch slot;
#     main.rs:5264 retype_cnode_into radix-bits 11 (not a slot);
#     main.rs:4907/:4939 shell_write_str length 10; main.rs:5283
#     framebuffer untyped slot 21.
#   Exclusion X3 (Wave-8 audit, EXCLUDE verdict) — the raw 1000-wide console
#     framebuffer range `dest_slot = 100 + page_idx` (slots 100..1099) in
#     init/src/main.rs console_server_main is payload-local scratch in the
#     CONSOLE-child cspace, NOT root and NOT the S2 child map: the retype
#     dest, the vspace-map cap, and the vaddr stride (`0x9000_0000 +
#     page_idx * 4096`) are load-bearing as one page_idx trio (single
#     `dest_slot` variable by construction). Numeric overlaps are
#     namespace-disjoint: S2 worker slots 256-258/272-274/288/320 govern
#     LLM-worker children (consumed only by llm_agent + the loader worker
#     path; the console child has a bespoke layout with zero CHILD_CSPACE_*
#     refs), S3 notif slots 10/11 are owned by item 8 above, root-cnode
#     CPTR_CON_* 1000..1030 and loader frame windows from 500 live in init's
#     own cnode, and kernel deposits (20/21/MMIO/fb) plus the X1 raw-11 /
#     X2 slot-22 scratch all sit below slot 100 in the root cnode. The range
#     stays raw: the payload link section (.console_srv.text) cannot link
#     libveridian (same reason as L2), and a canon symbol on the base would
#     obscure the page_idx agreement. The source `ut_slot = 21` line is
#     S4-owned (pending Wave-6 promotion) and outside X3 scope, so the X3
#     scan skips that one line.
#
# What the gate enforces:
#   1. all canon sources exist (fail-closed);
#   2. S1/S2 values equal the pinned convention above (no silent renumbering);
#   3. K1 mirrors S1 exactly; kernel-internal slot 23 stays disjoint from S1
#      bootstrap slots and the AGENT_MEM pool;
#   4. the L2 alias equals S2 and is the ONLY slot const in that file;
#   5. no other `const (CHILD_)CSPACE_*` definitions and no literal
#      AGENT_MEM_UNTYPED_SLOTS copies exist outside the canon files;
#   6. every CHILD_CSPACE_* reference in init/agents resolves to an S2 name;
#   7. child worker ranges (base + LLM_WORKER_COUNT) are pairwise disjoint
#      and disjoint from base slots 0..3; the AGENT_MEM pool is disjoint from
#      the root-cnode bootstrap slots;
#   8. S3 values equal the pinned convention above; init/src/main.rs uses
#      the S3 symbols at all 12 wait/signal sites (6 each) and keeps no raw
#      10/11 in cnode_copy dest position or *_wait/*_signal arg position;
#   9. (documents E1) no check: ECHO_* slots stay single-sourced symbols in
#      init/src/runtime.rs by construction (see carve-out above);
#   10. (X3 enforced exclusion) console_server_main keeps its exact raw fb
#      range shape (`fb_pages = 1000`, `dest_slot = 100 + page_idx`, retype
#      + map + vaddr-stride trio agreeing via page_idx) and takes no
#      canon-slot (CSPACE_*/CHILD_CSPACE_*/AGENT_MEM*) symbols except on the
#      S4-owned `ut_slot` source line — the dest range stays raw (S3 notif
#      symbols on the wait/signal lines are owned by item 8, not X3).
#
# Standalone: run from anywhere, no arguments (optional argv[1] = repo root,
# used by negative-probe fixtures). Exit 0 = pass, 1 = violation.
set -u

ROOT="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
SHARED_ABI="$ROOT/shared/src/syscall_abi.rs"
USERLAND_TYPES="$ROOT/libveridian/src/types.rs"
KERNEL_SPACE="$ROOT/kernel/src/cap/space.rs"
REGISTRY_SRV="$ROOT/init/src/registry_srv.rs"
LOADER="$ROOT/init/src/loader.rs"
INIT_MAIN="$ROOT/init/src/main.rs"
RUNTIME="$ROOT/init/src/runtime.rs"
AGENT_DIRS="llm_agent/src vision_agent registry/src crates/virtio-blk-driver/src"

fail() { echo "FAIL: $1"; exit 1; }

[ -f "$SHARED_ABI" ] || fail "shared slot canon missing: $SHARED_ABI"
[ -f "$USERLAND_TYPES" ] || fail "child slot canon missing: $USERLAND_TYPES"
[ -f "$KERNEL_SPACE" ] || fail "kernel cap space missing: $KERNEL_SPACE"
[ -f "$REGISTRY_SRV" ] || fail "registry payload missing: $REGISTRY_SRV"
[ -f "$LOADER" ] || fail "loader missing: $LOADER"
[ -f "$RUNTIME" ] || fail "init runtime slot canon missing: $RUNTIME"
command -v python3 >/dev/null 2>&1 || fail "python3 not found"

for d in $AGENT_DIRS; do
    [ -d "$ROOT/$d" ] || fail "agent dir missing: $ROOT/$d"
done

python3 - "$SHARED_ABI" "$USERLAND_TYPES" "$KERNEL_SPACE" "$REGISTRY_SRV" "$LOADER" "$INIT_MAIN" "$ROOT" "$AGENT_DIRS" "$RUNTIME" <<'EOF'
import re, sys, os

shared_p, types_p, space_p, regsrv_p, loader_p, main_p, root, agent_dirs, runtime_p = sys.argv[1:10]

def read(p):
    try:
        with open(p) as f:
            return f.read()
    except OSError as e:
        print(f"FAIL: cannot read {p}: {e}")
        sys.exit(1)

def consts(src):
    """name -> raw value for `const NAME: ty = value;` lines (comments stripped)."""
    out = {}
    for line in src.splitlines():
        code = line.split("//")[0]
        m = re.match(r"\s*(pub(\(crate\))?\s+)?const\s+([A-Za-z0-9_]+)\s*:[^=]+=\s*(.+?)\s*;\s*$", code)
        if m:
            out[m.group(3)] = m.group(4).strip()
    return out

def num(v):
    v = v.strip()
    if re.fullmatch(r"0[xX][0-9a-fA-F_]+", v):
        return int(v.replace("_", ""), 16)
    if re.fullmatch(r"\d+", v):
        return int(v)
    return None

def arr(v):
    m = re.fullmatch(r"\[(.*)\]", v.strip())
    if not m:
        return None
    try:
        return [int(x.strip()) for x in m.group(1).split(",")]
    except ValueError:
        return None

errors = []
def bad(msg):
    errors.append(msg)
    print(f"FAIL: {msg}")

shared = consts(read(shared_p))
types = consts(read(types_p))
space = consts(read(space_p))
regsrv = consts(read(regsrv_p))

# --- 2. pinned S1 convention -------------------------------------------
PIN_S1 = {"CSPACE_SELF_SLOT": 0, "CSPACE_BOOTSTRAP_UNTYPED_SLOT": 1,
          "CSPACE_IOPORT_SLOT": 2, "CSPACE_INTERRUPT_SLOT": 3,
          "CSPACE_POLICY_SLOT": 30}
for name, want in PIN_S1.items():
    if name not in shared:
        bad(f"{name} missing from shared canon {shared_p}")
    elif num(shared[name]) != want:
        bad(f"{name} = {shared[name]} in shared canon, convention pins {want}")
POOL_WANT = [24, 25, 26, 27, 28]
pool = arr(shared.get("AGENT_MEM_UNTYPED_SLOTS", ""))
if pool is None:
    bad("AGENT_MEM_UNTYPED_SLOTS missing/unparsable in shared canon")
elif pool != POOL_WANT:
    bad(f"AGENT_MEM_UNTYPED_SLOTS = {pool} in shared canon, convention pins {POOL_WANT}")

# --- 2. pinned S2 convention -------------------------------------------
PIN_S2 = {"CHILD_CSPACE_SELF_SLOT": 0, "CHILD_CSPACE_REGISTRY_SLOT": 1,
          "CHILD_CSPACE_SCRATCH_FRAME_SLOT": 2, "CHILD_CSPACE_SELF_ENDPOINT_SLOT": 3,
          "CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT": 256,
          "CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT": 272,
          "CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT": 288,
          "CHILD_CSPACE_VIRTIO_DEVICE_SLOT": 320}
for name, want in PIN_S2.items():
    if name not in types:
        bad(f"{name} missing from child canon {types_p}")
    elif num(types[name]) != want:
        bad(f"{name} = {types[name]} in child canon, convention pins {want}")
workers = num(types.get("LLM_WORKER_COUNT", ""))
if workers is None or workers <= 0:
    bad("LLM_WORKER_COUNT missing/not positive in child canon")
    workers = 3

# --- 3. K1 kernel mirror -------------------------------------------------
MIRROR = [("ROOT_SELF_SLOT", "CSPACE_SELF_SLOT"),
          ("ROOT_UNTYPED_SLOT", "CSPACE_BOOTSTRAP_UNTYPED_SLOT"),
          ("ROOT_IOPORT_SLOT", "CSPACE_IOPORT_SLOT"),
          ("ROOT_INTERRUPT_SLOT", "CSPACE_INTERRUPT_SLOT"),
          ("ROOT_POLICY_SLOT", "CSPACE_POLICY_SLOT")]
for kname, sname in MIRROR:
    if kname not in space:
        bad(f"{kname} missing from {space_p}")
    elif sname in shared and num(space[kname]) != num(shared[sname]):
        bad(f"kernel {kname} = {space[kname]} != shared {sname} = {shared[sname]} (mirror drift)")
frame_ut = num(space.get("ROOT_FRAME_UNTYPED_SLOT", ""))
if frame_ut is None:
    bad("ROOT_FRAME_UNTYPED_SLOT missing from kernel cap space")
elif frame_ut != 23:
    bad(f"ROOT_FRAME_UNTYPED_SLOT = {frame_ut}, convention pins 23 (kernel-internal)")
if frame_ut is not None and pool is not None:
    if frame_ut in pool:
        bad(f"ROOT_FRAME_UNTYPED_SLOT {frame_ut} collides with AGENT_MEM pool {pool}")
    if frame_ut in PIN_S1.values():
        bad(f"ROOT_FRAME_UNTYPED_SLOT {frame_ut} collides with bootstrap slots")

# --- 4. L2 registry payload alias ----------------------------------------
alias = num(regsrv.get("CHILD_CSPACE_REGISTRY_SLOT", ""))
canon_reg = num(types.get("CHILD_CSPACE_REGISTRY_SLOT", ""))
if alias is None:
    bad("registry payload alias CHILD_CSPACE_REGISTRY_SLOT missing")
elif canon_reg is not None and alias != canon_reg:
    bad(f"registry payload alias = {alias} != child canon {canon_reg} (alias drift)")
slot_consts = sorted(n for n in regsrv if re.search(r"_SLOTS?$", n))
if slot_consts != ["CHILD_CSPACE_REGISTRY_SLOT"]:
    bad(f"registry payload must define only the pinned alias, found: {slot_consts}")

# --- 5. no duplicate definitions / literal copies -------------------------
all_src = {"shared": shared, "types": types, "space": space, "regsrv": regsrv}
for label, table in all_src.items():
    if label == "shared":
        continue
    for n in table:
        if n.startswith("CSPACE_") and label != "shared":
            bad(f"{n} redefined outside shared canon (in {label})")
for fpath, label in [(loader_p, "loader"), (main_p, "init main")]:
    t = consts(read(fpath))
    for n in t:
        if n.startswith("CHILD_CSPACE_") or n.startswith("CSPACE_"):
            bad(f"{n} redefined in {label} ({fpath})")
        if n == "AGENT_MEM_UNTYPED_SLOTS":
            bad(f"AGENT_MEM_UNTYPED_SLOTS copied in {label} ({fpath}) — import it")
lit_pool = re.compile(r"\[\s*24\s*,\s*25\s*,\s*26\s*,\s*27\s*,\s*28\s*\]")
for fpath, label in [(types_p, "child canon"), (space_p, "kernel"),
                     (loader_p, "loader"), (main_p, "init main")]:
    src = read(fpath)
    if label != "child canon" and "AGENT_MEM_UNTYPED_SLOTS" not in src:
        # kernel/loader/main must consume the pool by symbol, not at all
        if label in ("kernel", "loader"):
            bad(f"{label} does not reference AGENT_MEM_UNTYPED_SLOTS by symbol")
for fpath in [loader_p, main_p]:
    for i, line in enumerate(read(fpath).splitlines(), 1):
        code = line.split("//")[0]
        if lit_pool.search(code) and "AGENT_MEM_UNTYPED_SLOTS" not in code:
            bad(f"literal grant-pool copy at {fpath}:{i}")

# --- 6. references resolve to canon --------------------------------------
canon_names = set(PIN_S2)
scan_files = [loader_p, main_p, regsrv_p]
for d in agent_dirs.split():
    dd = os.path.join(root, d)
    for fn in sorted(os.listdir(dd)):
        if fn.endswith(".rs"):
            scan_files.append(os.path.join(dd, fn))
ref_pat = re.compile(r"CHILD_CSPACE_[A-Za-z0-9_]+")
nrefs = 0
for fpath in scan_files:
    for i, line in enumerate(read(fpath).splitlines(), 1):
        code = line.split("//")[0]
        for tok in ref_pat.findall(code):
            nrefs += 1
            if tok not in canon_names:
                bad(f"{tok} at {fpath}:{i} resolves to no child-canon slot")
if nrefs == 0:
    bad("no CHILD_CSPACE_* references found — gate vacuous")

# --- 7. disjointness ------------------------------------------------------
if pool is not None:
    if sorted(pool) != sorted(set(pool)) or pool != POOL_WANT:
        bad(f"AGENT_MEM pool must be exactly {POOL_WANT}")
    if set(pool) & set(PIN_S1.values()):
        bad(f"AGENT_MEM pool {pool} overlaps bootstrap slots")
tcb = {num(types["CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT"]) + i for i in range(workers)}
notif = {num(types["CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT"]) + i for i in range(workers)}
base = {0, 1, 2, 3}
done = {num(types["CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT"])}
virtio = {num(types["CHILD_CSPACE_VIRTIO_DEVICE_SLOT"])}
fams = [("base 0..3", base), ("worker TCB", tcb), ("worker notif", notif),
        ("done notif", done), ("virtio-blk", virtio)]
for ai, (an, a) in enumerate(fams):
    for bn, b in fams[ai + 1:]:
        if a & b:
            bad(f"child-cspace overlap: {an} {sorted(a)} vs {bn} {sorted(b)}")

# --- 8. S3 legacy server-child notification pair -----------------------------
runtime = consts(read(runtime_p))
PIN_S3 = {"CHILD_SRV_WAIT_NOTIF_SLOT": 10, "CHILD_SRV_SIGNAL_NOTIF_SLOT": 11}
for name, want in PIN_S3.items():
    if name not in runtime:
        bad(f"{name} missing from init runtime canon {runtime_p}")
    elif num(runtime[name]) != want:
        bad(f"{name} = {runtime[name]} in init runtime canon, convention pins {want}")
for fpath, label in [(loader_p, "loader"), (regsrv_p, "registry payload")]:
    for n in consts(read(fpath)):
        if n.startswith("CHILD_SRV_"):
            bad(f"{n} redefined in {label} ({fpath}) — import it from init runtime")
main_src = read(main_p)
nwait = len(re.findall(r"CHILD_SRV_WAIT_NOTIF_SLOT", main_src))
nsig = len(re.findall(r"CHILD_SRV_SIGNAL_NOTIF_SLOT", main_src))
if nwait < 6:
    bad(f"CHILD_SRV_WAIT_NOTIF_SLOT used {nwait}x in init main, want >= 6 (3 spawn + 3 payload)")
if nsig < 6:
    bad(f"CHILD_SRV_SIGNAL_NOTIF_SLOT used {nsig}x in init main, want >= 6 (3 spawn + 3 payload)")
for m in re.finditer(r"cnode_copy\s*\((.*?)\)", main_src, re.DOTALL):
    args = m.group(1).split(",")
    if len(args) >= 3:
        dest = re.sub(r"/\*.*?\*/", "", args[2]).strip()
        if dest in ("10", "11"):
            line = main_src.count("\n", 0, m.start()) + 1
            bad(f"raw child slot {dest} in cnode_copy dest near {main_p}:{line} — use the S3 symbol")
for i, line in enumerate(main_src.splitlines(), 1):
    code = line.split("//")[0]
    if re.search(r"(?:shmem_srv_wait|console_srv_wait|shell_wait)\s*\(\s*(10|11)\s*\)", code):
        bad(f"raw child slot in wait call at {main_p}:{i} — use the S3 symbol")
    if re.search(r"(?:shmem_srv_signal|console_srv_signal|shell_signal)\s*\(\s*(10|11)\s*,", code):
        bad(f"raw child slot in signal call at {main_p}:{i} — use the S3 symbol")
s3vals = {num(runtime[n]) for n in PIN_S3 if num(runtime.get(n, "")) is not None}
if s3vals & base:
    bad(f"S3 server-child slots {sorted(s3vals)} overlap loader-agent base slots {sorted(base)}")

# --- 9. X3 console fb range exclusion (payload-local, stays raw) ---------------
con_lines = read(main_p).splitlines()
def con_fn_body(name):
    start = next((i for i, l in enumerate(con_lines) if re.match(rf"\s*fn\s+{name}\s*\(", l)), None)
    if start is None:
        return None
    end = next((i for i in range(start + 1, len(con_lines)) if re.match(r"\s*fn\s+\w+", con_lines[i])), len(con_lines))
    return "\n".join(con_lines[start:end])
con_body = con_fn_body("console_server_main")
if con_body is None:
    bad("console_server_main missing from init main — X3 exclusion site lost")
else:
    x3code = "\n".join(l.split("//")[0] for l in con_body.splitlines())
    if len(re.findall(r"let\s+fb_pages\s*=\s*1000\s*usize\s*;", x3code)) != 1:
        bad("X3 width: `let fb_pages = 1000usize;` != 1x in console_server_main — range width moved?")
    if len(re.findall(r"let\s+dest_slot\s*=\s*100\s*\+\s*page_idx\s*;", x3code)) != 1:
        bad("X3 base: `let dest_slot = 100 + page_idx;` != 1x in console_server_main — range base moved?")
    if len(re.findall(r"console_srv_syscall\(\s*SYS_RETYPE,\s*ut_slot,\s*dest_slot\s+as\s+u64,\s*CAP_TYPE_IOMEM,\s*12,\s*1\s*,?\s*\)", x3code)) != 1:
        bad("X3 retype leg: console_srv_syscall(SYS_RETYPE, ut_slot, dest_slot as u64, CAP_TYPE_IOMEM, 12, 1) != 1x — trio dests must agree")
    if len(re.findall(r"SYS_VSPACE_MAP_FRAME,\s*dest_slot\s+as\s+u64,", x3code)) != 1:
        bad("X3 map leg: SYS_VSPACE_MAP_FRAME with dest_slot as u64 cap != 1x — trio dests must agree")
    if len(re.findall(r"0x9000_0000\s*\+\s*page_idx\s+as\s+u64\s*\*\s*4096", x3code)) != 1:
        bad("X3 vaddr leg: 0x9000_0000 + page_idx as u64 * 4096 != 1x — vaddr stride must agree with dest")
    # the `let ut_slot = ...` source line is S4-owned (pending promotion);
    # skip it so this gate passes with or without the S4 symbol there
    x3scan = "\n".join(l for l in x3code.splitlines() if not re.match(r"\s*let\s+ut_slot\s*=", l))
    for tok in re.findall(r"(?:CSPACE|CHILD_CSPACE|AGENT_MEM)[A-Za-z0-9_]*", x3scan):
        bad(f"canon slot symbol {tok} inside console_server_main — payload-local fb range takes no canon symbols (X3)")

if errors:
    sys.exit(1)
print(f"PASS: CPtr slot convention in sync "
      f"({len(PIN_S1)} CSPACE + pool{POOL_WANT} mirrored in kernel; "
      f"{len(PIN_S2)} CHILD_CSPACE pinned; "
      f"{nrefs} CHILD refs resolve; worker ranges disjoint; "
      f"S3 wait/signal x{nwait}/x{nsig} symbolic, no raw 10/11 in slot positions; "
      f"X3 console fb range raw)")
EOF
