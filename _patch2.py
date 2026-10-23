import io, sys

def patch(path, subs):
    with io.open(path, 'r', encoding='utf-8', newline='') as f:
        src = f.read()
    for i, (old, new) in enumerate(subs):
        old2, new2 = old.replace('\n', '\r\n'), new.replace('\n', '\r\n')
        if old2 not in src:
            print(f"FAIL {path} sub#{i}: anchor missing"); print(repr(old[:140])); sys.exit(1)
        if src.count(old2) != 1:
            print(f"FAIL {path} sub#{i}: not unique ({src.count(old2)}x)"); sys.exit(1)
        src = src.replace(old2, new2)
    with io.open(path, 'w', encoding='utf-8', newline='') as f:
        f.write(src)
    print(f"OK {path} ({len(subs)} subs)")

# ── kernel/src/syscall/abi.rs ──
patch('kernel/src/syscall/abi.rs', [
    ("""///   `GUEST_RUN_OP_FRESH` (2) — attach with the park already retired:
///     `guest new` semantics — a parked session is torn down first
///     (same doorbell path as KILL), then a fresh guest boots.
""",
     """///   `GUEST_RUN_OP_FRESH` (2) — attach with the park already retired:
///     `guest new` semantics — a parked session is torn down first
///     (same doorbell path as KILL), then a fresh guest boots.
///   `GUEST_RUN_OP_EXEC` (3) — scripted exec (`guest exec <cmd>`):
///     RSI = user VA of the command line, RDX = its byte length
///     (<= `GUEST_EXEC_CMD_MAX`, no CR/LF). Resumes the parked session —
///     or boots a fresh one — then types `<cmd>` + the
///     `echo __VGX_$?__` marker line into the guest's emulated COM2
///     (the same ttyS1 an attached operator types on). Guest TX still
///     mirrors verbatim onto the operator's COM1, so the echo + the
///     command's real output are seen live on the wire — nothing is
///     fabricated or buffered for replay. The run ends when the guest
///     prints `__VGX_<status>__` (end reason `GUEST_RUN_END_EXEC`,
///     status packed per the layout below) and the session parks —
///     exactly like a `~.` detach — so `guest`/`guest exec` keep
///     working against the same shell. SVM backend only; a marker
///     never seen (e.g. a stdin-swallowing command such as
///     `guest exec cat`) ends on the session's normal quiet/cap bounds
///     with the honest non-EXEC end reason.
"""),
    ("""pub const GUEST_RUN_OP_ATTACH: u64 = 0;
pub const GUEST_RUN_OP_KILL: u64 = 1;
pub const GUEST_RUN_OP_FRESH: u64 = 2;
""",
     """pub const GUEST_RUN_OP_ATTACH: u64 = 0;
pub const GUEST_RUN_OP_KILL: u64 = 1;
pub const GUEST_RUN_OP_FRESH: u64 = 2;
pub const GUEST_RUN_OP_EXEC: u64 = 3;
/// Longest command line `GUEST_RUN_OP_EXEC` accepts (the injected
/// script — `<cmd>` + newline + marker echo — must fit the COM2
/// transport ring's headroom under one push budget). Mirror of
/// `uart16550_com2::GUEST_EXEC_CMD_MAX`.
pub const GUEST_EXEC_CMD_MAX: u64 = 240;
"""),
    ("""///   bits  [8:31] — COM2 TX bytes mirrored to host (guest→host).
///   bits [32:55] — COM2 RX bytes the guest consumed (host→guest).""",
     """///   bits  [8:31] — COM2 TX bytes mirrored to host (guest→host).
///                  When `end_reason == GUEST_RUN_END_EXEC` the field is
///                  repurposed: bits [8:15] carry the guest command's
///                  exit status (`$?` decoded from the
///                  `__VGX_<status>__` marker, saturated at 255) and
///                  bits [16:31] carry TX bytes saturated at 0xFFFF.
///   bits [32:55] — COM2 RX bytes the guest consumed (host→guest)."""),
    ("""pub const GUEST_RUN_END_CAP: u64 = 3;
pub const GUEST_RUN_END_FAULT: u64 = 4;
""",
     """pub const GUEST_RUN_END_CAP: u64 = 3;
pub const GUEST_RUN_END_FAULT: u64 = 4;
/// `GUEST_RUN_OP_EXEC` completed: the guest echoed back the
/// `__VGX_<status>__` marker — bits [8:15] carry `$?` and the session
/// parks (same resume contract as a `~.` detach).
pub const GUEST_RUN_END_EXEC: u64 = 5;
"""),
    ("""/// `SYS_ERR_GUEST_OP`: the RDI op selector is not one of
/// `GUEST_RUN_OP_ATTACH`/`_KILL`/`_FRESH` — refused without touching
/// any parked or armed state.
pub const SYS_ERR_GUEST_OP: u64 = u64::MAX - 24;""",
     """/// `SYS_ERR_GUEST_OP`: the RDI op selector is not one of
/// `GUEST_RUN_OP_ATTACH`/`_KILL`/`_FRESH`/`_EXEC` — refused without
/// touching any parked or armed state.
pub const SYS_ERR_GUEST_OP: u64 = u64::MAX - 24;
/// `SYS_ERR_GUEST_ARG`: `GUEST_RUN_OP_EXEC`'s command line is not a
/// valid typed line — RSI unmapped or not user-range, RDX zero or over
/// `GUEST_EXEC_CMD_MAX`, or the line contains CR/LF (a newline would
/// split the injection and detach the marker's `$?` from the
/// command's real status). Refused before the arming gate — nothing
/// ran, nothing parked differently.
pub const SYS_ERR_GUEST_ARG: u64 = u64::MAX - 25;"""),
])

# ── shared/src/syscall_abi.rs ──
patch('shared/src/syscall_abi.rs', [
    ("""pub const GUEST_RUN_OP_KILL: u64 = 1;
pub const GUEST_RUN_OP_FRESH: u64 = 2;""",
     """pub const GUEST_RUN_OP_KILL: u64 = 1;
pub const GUEST_RUN_OP_FRESH: u64 = 2;
/// `GUEST_RUN_OP_EXEC` (3) — `guest exec <cmd>`: RSI = user VA of the
/// command line, RDX = byte length (<= `GUEST_EXEC_CMD_MAX`, no CR/LF).
/// Resumes the parked session (or boots fresh), types `<cmd>` +
/// `echo __VGX_$?__` into the guest's emulated COM2, mirrors guest
/// TX verbatim onto the operator's COM1, and ends when the guest
/// prints `__VGX_<status>__` — end reason `GUEST_RUN_END_EXEC` with
/// `$?` in report bits [8:15] (bits [16:31] then carry TX bytes
/// saturated at 0xFFFF). The session parks afterwards exactly like a
/// `~.` detach. SVM backend only.
pub const GUEST_RUN_OP_EXEC: u64 = 3;
/// Longest `GUEST_RUN_OP_EXEC` command line.
pub const GUEST_EXEC_CMD_MAX: u64 = 240;"""),
    ("""pub const GUEST_RUN_END_CAP: u64 = 3;
pub const GUEST_RUN_END_FAULT: u64 = 4;""",
     """pub const GUEST_RUN_END_CAP: u64 = 3;
pub const GUEST_RUN_END_FAULT: u64 = 4;
/// `GUEST_RUN_OP_EXEC` completed: the `__VGX_<status>__` marker came
/// back — bits [8:15] carry the command's `$?`, session parked.
pub const GUEST_RUN_END_EXEC: u64 = 5;"""),
    ("""/// The RDI op selector is not one of `GUEST_RUN_OP_ATTACH`/`_KILL`/
/// `_FRESH` — refused without touching any parked or armed state.
pub const SYS_ERR_GUEST_OP: u64 = u64::MAX - 24;""",
     """/// The RDI op selector is not one of `GUEST_RUN_OP_ATTACH`/`_KILL`/
/// `_FRESH`/`_EXEC` — refused without touching any parked or armed
/// state.
pub const SYS_ERR_GUEST_OP: u64 = u64::MAX - 24;
/// `GUEST_RUN_OP_EXEC`'s command line is invalid — unmapped/non-user
/// RSI, zero/over-`GUEST_EXEC_CMD_MAX` RDX, or a CR/LF in the line.
pub const SYS_ERR_GUEST_ARG: u64 = u64::MAX - 25;"""),
])

# ── kernel/src/syscall/mod.rs ──
patch('kernel/src/syscall/mod.rs', [
    ("""        crate::syscall::abi::SYS_GUEST_RUN => {
            // Lane-04 host-console bridge: RDI selects the op
            // (`GUEST_RUN_OP_ATTACH` resumes a `~.`-parked session or
            // boots fresh, `GUEST_RUN_OP_FRESH` retires the park then
            // boots, `GUEST_RUN_OP_KILL` tears the parked session down
            // through the §9.5 doorbell flush). An attach parks this
            // thread in kernel for the session — same critical-section
            // discipline as the boot-time smoke — and returns a packed
            // report; KILL returns a `GUEST_KILL_*` code.
            crate::guest_console::sys_guest_run(frame.rdi)
        }""",
     """        crate::syscall::abi::SYS_GUEST_RUN => {
            // Lane-04 host-console bridge: RDI selects the op
            // (`GUEST_RUN_OP_ATTACH` resumes a `~.`-parked session or
            // boots fresh, `GUEST_RUN_OP_FRESH` retires the park then
            // boots, `GUEST_RUN_OP_KILL` tears the parked session down
            // through the §9.5 doorbell flush, `GUEST_RUN_OP_EXEC`
            // types RSI/RDX's command line + a status marker into the
            // guest's ttyS1 and ends when `__VGX_<status>__` lands).
            // An attach/exec parks this thread in kernel for the
            // session — same critical-section discipline as the
            // boot-time smoke — and returns a packed report; KILL
            // returns a `GUEST_KILL_*` code.
            crate::guest_console::sys_guest_run(frame.rdi, frame.rsi, frame.rdx)
        }"""),
])
