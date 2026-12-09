#!/usr/bin/env bash
# check-cspace-slots.sh — Lane 9 CPtr slot-convention gate (Wave-4, option a;
# Wave-6 lookalike registry folded in, see S4/X1 below).
#
# SCOPE: registry/loader/init-spawned-child CPtr slot conventions. The kernel
# bootstrap CSpace layout, the child-CSpace slot map, the ADR-0005
# agent-memory grant pool, and the init-owned console-child framebuffer slot
# are a static cross-crate contract with no runtime check: a renumbering in
# one file silently mis-delivers caps in another. This gate pins the canon
# and enforces sync, mechanically and without cargo/QEMU. Needs bash+python3.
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
#   Canon S4 (Wave-6 audit, PROMOTE verdict) — init/src/runtime.rs owns the
#     init-side console-child framebuffer slot:
#     CHILD_CON_FB_UNTYPED_SLOT=21. The fb route is real capability routing
#     across three sites that used to share raw `21` literals linked only by
#     comments: kernel/src/cap/space.rs deposits the UEFI framebuffer untyped
#     at ROOT slot 21; init/src/main.rs validate_console_and_shell copies
#     root-21 into the console child's slot 21; console_server_main retypes
#     IoMem frames from child slot 21 (1000 fb pages). The child-side value
#     is init's convention, so spawn dest and payload use share one symbol.
#     The root-side source stays raw: that namespace is kernel-owned.
#   Exclusion X1 (Wave-6 audit, EXCLUDE verdict) — the raw `11` dests in
#     init/src/main.rs validate_cnode_mint (:352) and validate_cnode_move
#     (:369), `cnode_mint/move(CPTR_MINT_ENDPOINT, 0, 11)`, are root-cnode
#     negative-probe scratch, NOT child slots: both probes expect failure
#     driven by the source (unmintable cap / emptied slot 8), so the dest
#     value cannot flip the verdict; nothing downstream consumes root slot
#     11 as "the moved endpoint" (that is CPTR_MOVED_ENDPOINT=9). They must
#     stay raw: root-11 and any CHILD_* slot 11 live in different cspaces,
#     and a canon symbol here would falsely imply child-cspace routing.
#     (Root slot 11 independently hosts CPTR_IPC_ENDPOINT; still unrelated
#     to any child-slot convention.)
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
#   8. S4 value equals the pinned convention above; init/src/main.rs uses the
#      S4 symbol at both fb sites (spawn-side cnode_copy dest in
#      validate_console_and_shell, payload ut_slot in console_server_main),
#      keeps no raw 21 in those fb-slot positions, and the kernel still
#      deposits the framebuffer untyped at root slot 21;
#   9. (X1 enforced exclusion) the two root-cnode negative-probe scratch
#      dests keep their exact raw shape
#      `cnode_mint/move(CPTR_MINT_ENDPOINT, 0, 11)` and take no canon-slot
#      (CSPACE_*/CHILD_CSPACE_*) or other symbolic dest — scratch stays raw.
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

# --- 8. S4 console-child framebuffer slot (promoted lookalike) ---------------
runtime = consts(read(runtime_p))
PIN_S4 = {"CHILD_CON_FB_UNTYPED_SLOT": 21}
for name, want in PIN_S4.items():
    if name not in runtime:
        bad(f"{name} missing from init runtime canon {runtime_p}")
    elif num(runtime[name]) != want:
        bad(f"{name} = {runtime[name]} in init runtime canon, convention pins {want}")
main_src = read(main_p)
s4_uses = len(re.findall(r"CHILD_CON_FB_UNTYPED_SLOT", main_src))
if s4_uses < 2:
    bad(f"CHILD_CON_FB_UNTYPED_SLOT used {s4_uses}x in init main, want >= 2 (spawn dest + payload use)")
if re.search(r"cnode_copy\(\s*21\s*,\s*CPTR_CON_CSPACE_ROOT\s*,\s*21\s*\)", main_src):
    bad("raw fb cnode_copy(21, CPTR_CON_CSPACE_ROOT, 21) still present — dest must use CHILD_CON_FB_UNTYPED_SLOT")
if re.search(r"ut_slot\s*=\s*21\s*;", main_src):
    bad("raw `ut_slot = 21` still present in console payload — must use CHILD_CON_FB_UNTYPED_SLOT")
space_src = read(space_p)
if "Framebuffer" not in space_src or not re.search(r"insert_cap_slot\(root_cnode_id,\s*21\b", space_src):
    bad("kernel framebuffer-untyped deposit at root slot 21 not found — S4 root source moved?")

# --- 9. X1 enforced exclusion: negative-probe scratch stays raw -------------
main_lines = main_src.splitlines()
def fn_body(src_lines, name):
    start = next((i for i, l in enumerate(src_lines) if re.match(rf"\s*fn\s+{name}\s*\(", l)), None)
    if start is None:
        return None
    end = next((i for i in range(start + 1, len(src_lines)) if re.match(r"\s*fn\s+\w+", src_lines[i])), len(src_lines))
    return "\n".join(src_lines[start:end])
x1_bodies = []
for fname in ("validate_cnode_mint", "validate_cnode_move"):
    b = fn_body(main_lines, fname)
    if b is None:
        bad(f"{fname} missing from init main — X1 exclusion site lost")
    else:
        x1_bodies.append((fname, "\n".join(l.split("//")[0] for l in b.splitlines())))
if x1_bodies:
    x1_hits = sum(len(re.findall(r"cnode_(?:mint|move)\(\s*CPTR_MINT_ENDPOINT\s*,\s*0\s*,\s*11\s*[,)]", b)) for _, b in x1_bodies)
    if x1_hits != 2:
        bad(f"X1 scratch shape cnode_mint/move(CPTR_MINT_ENDPOINT, 0, 11) found {x1_hits}x in mint/move fns, want exactly 2")
    for fname, b in x1_bodies:
        for tok in re.findall(r"(?:CSPACE|CHILD_CSPACE|AGENT_MEM)[A-Za-z0-9_]*", b):
            bad(f"canon slot symbol {tok} inside {fname} — root-cnode scratch fns take no canon symbols (X1)")

if errors:
    sys.exit(1)
print(f"PASS: CPtr slot convention in sync "
      f"({len(PIN_S1)} CSPACE + pool{POOL_WANT} mirrored in kernel; "
      f"{len(PIN_S2)} CHILD_CSPACE pinned; "
      f"{nrefs} CHILD refs resolve; worker ranges disjoint; "
      f"S4 fb slot pinned ({s4_uses} uses); X1 scratch raw)")
EOF
