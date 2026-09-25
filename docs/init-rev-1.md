# init-rev-1 — adversarial review of the a-init-corr corrective

- **Lane:** `init-rev-1` (`rev/init-1`) — ADVERSARIAL REVIEW, not a corrective.
- **Subject:** the `a-init-corr` corrective (`bd6bf7b8`, ×7) as merged at `8db2c563` onto `hoplite/parion-f1e092d0`.
- **Method:** mechanism-level verification at merged HEAD — every claim re-derived from source, the wire, and the kernel's own gates; never the lane's own pin text.
- **Verdict:** `findings-filed` — **0c/0M/0m/1n**.

## R-INIT-REV-1-1 (nit) — `calculate_total_physical` unchecked sum

`kernel/src/mm/mod.rs:352` still computes `let end = region.start + region.size;` unchecked inside `calculate_total_physical`, and `kernel/src/mm/mod.rs:358` rounds `max_addr + (1 << 30) - 1` unchecked. This is the same crafted-input class F-INIT-1-3 closed for the pmm region-end sites and `fb_size` — a BootInfo memory-map region whose `start + size` wraps produces an `end` that lands low, so `max_addr` under-reports and the direct physical map is built narrower than installed RAM (an over-large wrap on `max_addr + (1<<30) - 1` collapses `gib << 30` to 0 in the extreme).

Reach bound: `boot_info.memory_map.regions()` is bootloader-delivered — the same trust boundary the F-INIT-1-3 `is_valid` fb arm now guards. Ordering is the mechanism that matters: `calculate_total_physical` runs at `kernel/src/mm/mod.rs:57`, BEFORE `pmm.init_with_reservations` (:138) where the four checked-adds now live — a crafted wrap lands in the total-physical computation before any pmm checked site can refuse. The wrap cannot re-enter on the same arm: `calculate_total_physical` is a single pass over the map, called once.

Severity: **nit** — availability-bounded (under-mapped direct map / absent map at the `gib == 0` wrap extreme), never privilege or integrity; mirrors the original finding's severity band and is filed as a documented residual, not fixed (review lane).

## Verified claims (mechanism-reproduced)

### F-INIT-1-1 — root-CNode mint closed; census holds (VERIFIED)

One shared `pub fn decode_cap_transfer_window(msg: &MessageRegisters, cptrs: &mut [u64; 3]) -> bool` at `libveridian/src/syscalls.rs:86` walks `0..msg.info.extra_caps.min(3)` and returns `false` on the first `None`. Six encoders ride it: `ipc_send`/`ipc_call`/`ipc_reply_recv` (syscalls.rs:116/:196/:296), `call_deadline_us` (userland_rt/src/lib.rs:290), `call_deadline` (vfs_server/src/main.rs:1080), storage-d1 `call_deadline` (crates/virtio-blk-driver/src/main.rs:2547). Ten `decode_cap_transfer_window` refs total = 1 def + 3 ulib calls + 3 imports + 3 encoder calls.

Attack census — all closed:
- **7th encoder / inlined twin:** no `match msg.cap_transfer[i]` Option-decode exists outside the helper (whole non-test tree grep). Every other `cap_transfer[i]` touch is an honest `cap_transfer[0] = Some(Capability { .. })` marshal paired with `info.extra_caps = 1` — the REGISTER/door-hello marshals at spawn_door:627, registry:230 (conditional on `reply_cap.is_some()`, else `extra_caps = 0` with no write), llm_agent:777, vision_agent:99, userland_rt:676, vfs_server:399, virtio-blk-driver:1299, blk-tcg-client:260 — eight sites, eight `extra_caps = 1` declarations, one per Some entry; no hole. `init/src/main.rs:651` `validate_ipc_cap_transfer` is a self-test validator, not an encoder. The kernel-side `cap_transfer` references (`kernel/src/arch/x86_64/syscall.rs`, `kernel/src/syscall/mod.rs`, `kernel/src/ipc/message.rs`) are the wire receiver — the decode target, not an encoder.
- **`extra_caps > 3`:** the helper's window is `min(3)`, but positions ≥3 are unreachable anyway — `resolve_send_caps` (kernel/src/syscall/helpers.rs:473) refuses `num_caps > MAX_EXTRA_CAPS` (`"too many extra caps (max 3)"`) before the cptrs array is consulted. A caller declaring 5 with a `None` at position 4 never reaches a mint — the kernel rejects the send outright.
- **Under-declared `extra_caps` (count < actual `Some` entries):** the helper walks only the declared window; a caller that under-declares simply doesn't send its own caps — caller's own loss, honest. Verified: the walk bound is `extra_caps.min(3)`, not the array's Some-count.
- **`None` at i with a later `Some` (the audit's lie case):** refused, not stripped — the loop `return`s `false` on the first `None`, so the caller's IPC door returns `u64::MAX`/zeroed-`RecvOutput` and no cap reaches the wire.
- **Receive-side twin checked:** `spawn_door.rs:397` `revoke_deposits` walks `out.extra_caps_count.min(3)` over kernel-deposited `cap_slots` — a different field (the receive surface), out of the send-window class; surveyed and out of scope of F-INIT-1-1.

### F-INIT-1-2 — both stashes panic at the drop point (VERIFIED)

`PendingReservedSink::push` (bootloader/src/main.rs:77-93) sweeps all 24 `(*base).len()` slots for an empty (`end <= start`) and panics `"[BOOT] pending-reserved stash capacity exceeded — refusing to boot (F-INIT-1-2 fail-closed)"` on the 25th record — the panic fires at the drop point, not on `count > 24` after a drop already happened. `bootloader/src/paging.rs:31-42` `else` arm panics `"[BOOT] PT_FRAMES stash capacity exceeded — refusing to boot (F-INIT-1-2 fail-closed)"` when `*count == (*frames).len()` — the 25th PT-frame, same shape. Both drains' `assert!(boot_info.add_reserved(...))` (main.rs:292, :328) stand.

### F-INIT-1-3 — checked-adds fire; one residual filed (VERIFIED + R-INIT-REV-1-1)

`mm::init`'s `fb_size.checked_add(4095).expect("[MM] framebuffer size overflow — refusing to boot (F-INIT-1-3 fail-closed)")` (mm/mod.rs:188); the four in-scope pmm region-end sites (pmm.rs:299, :395, :434, :443) are checked-adds on the crafted-input path; `is_valid`'s fb arm (shared/src/boot_info.rs:218-230) carries `fb.size != 0`, `address.checked_add(size) <= 2^47`, `stride*height*bpp <= size`, consumed at kernel/src/main.rs:1506 → `Invalid BootInfo from bootloader` panic (:1511). Residual pmm `start + size` adds at pmm.rs:545/:555 are bounded by `window_hi + 4MiB` (documented upstream bound — not the crafted-input class). The one undocumented residual is R-INIT-REV-1-1 above.

### F-INIT-1-4 — the spawn-door class gate (VERIFIED)

`BOOT_DOMAIN_TIDS: [(u64, &'static str); 16]` (init/src/spawn_door.rs:145) records `boot_tid → spec.service.name` (or `elf_name` for service-less rows) at init/src/main.rs:2743 inside the DRIVER_DOMAINS loop, BEFORE `arm_spawn_door` (:2787) — write-before-publish, read-only after. `PM_SPAWN_CLIENTS = &["shell"]` (:186); `is_pm_spawn_client` is `name.is_some_and(|n| PM_SPAWN_CLIENTS.contains(&n))` (:188) — an unrecorded tid resolves `None` and fails closed out of the class. The gate (spawn_door.rs:786-788) refuses `SPAWN_OP_RUN | SPAWN_OP_KILL | SPAWN_OP_BUDGET` when `pool.tid_is_spawned(sender) || !is_pm_spawn_client(bound_name)`.

Attacks probed:
- **Non-DRIVER_DOMAINS service calling RUN:** its tid was never recorded → `bound_name = None` → `!is_pm_spawn_client(None)` = true → FORBIDDEN. Refused.
- **Missing-name arm:** same path — `is_some_and` makes `None` fail closed; verified at :719 `bound_name = domain_name_of(sender)` sampled at HELLO.
- **Name-record ordering vs epoch bind:** records land in the DRIVER_DOMAINS spawn loop (:2743) before `arm_spawn_door` publishes the door (:2787) — no window where an epoch binds before its name is recorded.
- **Tid recycling:** dead — `NEXT_TID` is a monotonic `AtomicU64` `fetch_add` (kernel/src/sched/tcb.rs:439,481); a tid never binds twice, so a recorded `"shell"` tid can't be recycled onto a non-shell. Reclaim (:709-710) and CLOSE (:735-736) reset the records.
- **Overflow:** a 17th record drops with `"[SPAWN] boot-domain tid table full — pm-class membership dropped (F-INIT-1-4 fail-closed)"` — fail-closed, never admitted by accident.

### F-INIT-1-5 — Ambiguous arms verbatim (VERIFIED, census broader than documented)

`PullDrain::Ambiguous` counts at every pull consumer: `userland_rt/src/toolcall.rs` ×13, `shell/src/main.rs` ×12, `userland_rt/src/lib.rs` ×2, `assistant/src/main.rs` ×2, `user/bulkread/src/main.rs` ×1. The report enumerates only the first three files — assistant and bulkread also consume `PullDrain` and carry the arm; coverage is broader than documented, the substance holds.

### F-INIT-1-6 — `[init] PANIC` before halt; loader refusals typed (VERIFIED)

The panic handler (init/src/main.rs:6134-6155) emits `print("[init] PANIC")` + ` loc.file():line:col` + payload on SYS_PRINT then `recovery_spin()` — the yield-loop halt (init/src/runtime.rs:120) keeps halt semantics, kills CPU-burn. The loader's two unwraps are typed refusals at init/src/loader.rs:3080/:3092 (`"claim generation exceeds the DDENV u32 field; spawn denied"`, `"claim resolve slot empty — internal mismatch; spawn denied"`), each running `spawn_unwind(spec, stage, claimed + 1, true)` — `claimed + 1` covers the half-staged claim, so the unwind cannot under-claim.

### F-INIT-1-7 — `sid32` bound once at the mint edge (VERIFIED)

`user/ask/src/main.rs:558` `let sid32: u32 = match u32::try_from(sid)` → `[ASK] sid-overflow` + `process_exit()` on overflow. `sid32` has 49 references (1 declaration + 48 narrowing-site consumers); `sid as u32` count is 0 — no surviving 49th narrowing escape; the only `sid as` cast left is the non-narrowing `sid as u64` at :514.

### Zero-wire census (VERIFIED)

The zero wire census holds at merge HEAD: `pub const SYS_` count in shared/src/syscall_abi.rs = **105** (unchanged); `asm!` count in libveridian/src/syscalls.rs = **15** (unchanged); kernel/src recount = **246 files / 147,824 LoC** (unchanged by the merge). No new `SYS_*` door, no new mint, no new wire word.

## Artifacts

- Report: `docs/init-rev-1.md` (this file)
- Host pins: `kernel/tests/r01a-host/src/r_init_rev1.rs` (+ `pub mod r_init_rev1;` at lib.rs END)
- Sidecar: `kernel/logs/solo-integration/init-rev-1.cmd.txt`
- Ledger row: `| init-rev-1 |` at END of `## U-ledger` in `TRACK-U-NATIVE-USERLAND.md`
- Commit: `rev init-1: ×1` on `rev/init-1` (push only — the architect merges; no PR)
