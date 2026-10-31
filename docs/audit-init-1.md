# AUDIT-REPORT — INIT/BOOTSTRAP 2nd pass (`audit-init-1`, wave 2)

**Engagement.** Thirty-first dedicated external audit cycle — the
userland bootstrap + syscall-bridge cluster: `init/` (init server,
component spawn table, registry wiring, driver-domain handoff),
`libveridian/` (the syscall wrapper every userland crate links — door
encoders, reply decoders, cap marshalling, error decoding),
`bootloader/` (UEFI handoff, boot-info packing, memory-map final
form), and the `user/` crate set's bootstrap/spawn/handoff legs only
(ask/shell/vfs_server/tmpfs/registry/llm_agent/vision_agent —
vfs/tmpfs/shell/assistant/toolcall carry dedicated cycles). The
first-pass lane (`docs/audits/AUDIT-REPORT-INIT-TRACK-1.md`,
`9fd94ac0`, verdict `findings-filed` 0c/1M/2m/3n) covered the
spawn-lifecycle machinery; every finding there is closed-verified at
HEAD (see §C). This pass audits what that cycle did not: the wire
the wrapper fabricates, the trust the kernel extends to the
bootloader, and the authority classes the spawn authority actually
admits.

**Audited tree.** `hoplite/parion-f1e092d0` @ `cf47d021` (merge tip —
"Merge lane fp-rev-1 into hoplite/parion-f1e092d0"). Lane branch
`audit/init-1`. Read-only on `kernel/src`, `init/`, `libveridian/`,
`bootloader/`, `shared/`, `user/`, `userland_rt/`, `registry/`,
`shell/`, `vfs_server/`, `tmpfs/`, `llm_agent/`, `vision_agent/`.

**Adversary.** Capability-graph escalation by construction, not
exploit: a marshal that mints a cap slot the caller never named, a
spawn authority wider than its named invariant, a bootloader-supplied
word the kernel trusts verbatim, a decoder that loses the typed
refusal. The failure class is authority that flows where the
capability discipline says it must not.

**Method.** Census, not sample: every `cap_transfer` decode site and
every reply decoder enumerated and re-derived against the kernel's
verbatim write set; every `as`-narrowing cast in the three surfaces
counted and judged; every `unwrap`/`expect`/`panic`/`assert` in
init+libveridian+bootloader classified by what value it panics on;
every spawn/loader door's caller binding enumerated; the 76-arm
dispatch table re-counted against the frozen manifest; every
bootstrap leg's RDI/DDENV gate verified line-by-line. Anchors are
file:line at `cf47d021`.

**Verdict.** `findings-filed` — **0c/1M/2m/4n**. The surface's
capability discipline held almost everywhere it was probed; the major
is a marshal-side silent substitution that hands a peer the most
powerful object class in the system on a reachable-but-malformed
input.

| surface | axis | verdict |
|---|---|---|
| libveridian door encoders (`ipc_send`/`ipc_call`/`ipc_reply_recv` syscalls.rs:82-313) + `call_deadline_us` (userland_rt lib.rs:281-286) | 1. cap marshalling | **F-INIT-1-1** — a `None` `cap_transfer` hole under a declared `extra_caps` window encodes cptr 0 = `BOOTSTRAP_ROOT_SELF_SLOT` → the SENDER's root-CNode cap (CNode, ALL incl. GRANT) delivered to the peer |
| libveridian reply decoders (all of syscalls.rs) vs the 76-arm/80-member dispatch census (kernel/src/syscall/mod.rs) | 2. decoder drift | CLOSED — every decoder's read set matches the kernel's verbatim write set; badge/sender_tid consumed only where the kernel writes them |
| init spawn table (`spawn_agent` mint sets :899-1419, `DRIVER_DOMAINS` :1875-2507, spawned-program spec spawn_door.rs:410-426) | 3. spawn authority | CLOSED — per-mint attenuation verified (WRITE-only TCB, rights-split registry EP, claims-free minimal spec for spawned programs; no verbatim forwarding) |
| pm spawn door (spawn_door.rs:547-805) + loader/ELF manifest legs | 4. R-U-3 caller binding | **F-INIT-1-4** — "init-only" is "non-spawned-class": epoch binds kernel-written `sender_tid` (unforgeable) but every non-spawned domain resolves `pm` and may RUN (bounded by 4 bands + minimal spec) |
| `BootInfo` trust edge (shared/src/boot_info.rs `is_valid`, kernel/src/mm/{mod,pmm}.rs) + bootloader writer | 5. boot-info trust | **F-INIT-1-2** — `PendingReservedSink`/`PT_FRAMES` silently drop the 25th+ reservation/PT frame (a live boot page-table frame can miss `reserved_ranges` → PMM imports it); **F-INIT-1-3** — `fb.size` unvalidated + unchecked `region.start + region.size` |
| libveridian error decode census (all Result-returning wrappers) | 6. typed error band | CLOSED — typed `SYS_ERR_*` band preserved verbatim; the two `ret as u8` sites verified u8-only kernel returns |
| vision/llm/registry/ask/vfs/tmpfs/shell bootstrap legs | 7. RDI/DDENV provenance | CLOSED — dual check on every domain leg (`entry_rdi == DDENV_MAP_VADDR` + `corroborate_ddenv_zero`); agents get arg0=agent_idx by construction (they read no RDI) |
| `as u8`/`as u16`/`as u32`/`as u64` census (init+libveridian+bootloader) | 8. truncation casts | **F-INIT-1-7** — `ask`'s `sid as u32` narrows a provider-supplied word silently; every other survivor bounded-then-cast or kernel-width-exact |
| spawn/D3 pull wire words | 9. sentinel collisions | **F-INIT-1-5** — proc-table data words with low32 ∈ {0x77,0x78} alias SPAWN_ERR/DONE; surfaced as `Ambiguous` typed (in-band structurally) |
| `unwrap`/`expect`/`panic`/`assert` census (init+libveridian+bootloader, non-test) | 10. fail-open enumeration | **F-INIT-1-6** — init's panic handler is `loop {}` (silent, CPU-burning, no marker); `resolved[i].unwrap()`/`u32::try_from(generation).expect()` recorded |

## A. Cap marshalling — the `cptrs = [0; 3]` decay (F-INIT-1-1, major)

All four IPC door encoders share one decode pattern:

```rust
let mut cptrs = [0u64; 3];
for i in 0..msg.info.extra_caps.min(3) {
    if let Some(ref cap) = msg.cap_transfer[i] {
        cptrs[i] = cap.object_ref;
    }
}
```

Sites: `libveridian/src/syscalls.rs:92-97` (`ipc_send`), `:174-179`
(`ipc_call`), `:272-277` (`ipc_reply_recv`), and the byte-identical
twin inside `userland_rt/src/lib.rs:281-286` (`call_deadline_us` —
the encoder every D3/assist/spawn door call in the tree rides).

A `cap_transfer[i] = None` under a declared `info.extra_caps > i`
window leaves `cptrs[i] = 0`, and `extra_caps` is handed to the
kernel raw (`inout("r9") extra_caps`). Kernel-side the encode is
honest — `resolve_ipc_send_caps` (kernel/src/cap/space.rs:1742-1767)
resolves each cptr in the SENDER's root CNode: cptr 0 is
`BOOTSTRAP_ROOT_SELF_SLOT` (shared/src/slot_layout.rs:27), the slot
every root CNode populates with its own CNode cap at creation
(`Capability::for_object(CapType::CNode, CapRights::ALL, root)`
installed at space.rs:1858). The lookup passes `cap_names_live_object`
+ `cap_edge_valid` (space.rs:1654-1737), the cap is non-Null, and
`CapRights::ALL` satisfies the GRANT gate — so the declared-but-None
position resolves to **the sender's own root-CNode cap** and is
deposited verbatim on the send leg (`deposit_ipc_caps_leg`,
space.rs:7262+; the reply leg narrows only Endpoint/Notification —
space.rs:7216-7223 — a CNode cap crosses verbatim there too).

Consequence: a sender that declares `extra_caps = N` but leaves
positions `None` hands the receiver a cap over its **entire CSpace
root, ALL rights including GRANT** — the receiver can mint, copy,
move, or revoke every slot in the sender's capability space. This is
the axis-1 question answered affirmatively: the marshal fabricates a
cap slot the caller never granted, and it fabricates the single most
powerful object in the sender's space as the substitute. The kernel
cannot distinguish "intended cptr 0" from "None-hole" — the
distinction is the wrapper's contract, and the wrapper substitutes
instead of refusing (or stripping the declared count). Reach: any
domain that can assemble a `MessageRegisters` — i.e., every userland
caller — and any endpoint peer it names. A colluding producer can
exfiltrate a domain's complete authority through an otherwise-legal
door call; an accidental `None` (e.g., a partially-populated
cap_transfer under a nonzero `extra_caps`) silently leaks the root.

**Owner suggestion.** Refuse `None` inside the declared window at
encode time (return `u64::MAX` pre-syscall, mirroring the
`length > 1` refuse `ipc_reply_recv` already runs at :261), or clamp
`extra_caps` to the count of `Some` entries — never encode a hole as
cptr 0. The four sites are identical; a shared decode helper closes
all of them at once.

## B. Boot-info trust — the two silent stashes (F-INIT-1-2/-1-3)

The kernel does NOT trust the map verbatim — `BootInfo::is_valid()`
bounds the record (magic, `entry_count ≤ 256`, `reserved_count ≤ 24`,
nonzero kernel/stack fields, Option-pair agreement, fb checks), the
PMM derives the kernel range from `__kernel_end` + `0x200000` not the
boot_info fields, the reservation set is sorted + deduped, and the
Usable-overlap assert panics if a reservation lands on RAM the PMM
would import (mm/pmm.rs:300-304). The residual trust edges:

**F-INIT-1-2 (minor)** — the two bounded stashes are fail-open while
their drains are fail-closed. `PendingReservedSink::push`
(bootloader/src/main.rs:77-88) iterates the 24 slots and **returns
silently when all are full** — the 25th+ pending reservation is
dropped without abort or marker. `alloc_page_table`
(bootloader/src/paging.rs:33-36) does the same for `PT_FRAMES`
(`if *count < 24` else skip silently). Either class of dropped record
means a bootloader-owned frame never lands in
`boot_info.reserved_ranges` → the kernel PMM imports it as free → the
first consumer's frame write corrupts a live boot page-table frame
(the PML4 the kernel runs under until it builds its own), or a live
stash frame. The drains ARE fail-closed (`assert!(boot_info.add_reserved(...))`
at main.rs:286-290 and :322-325 refuse to boot on the 24-record
capacity) — the stashes feeding them are fail-open. Bounded today: 9
PT frames + 16 pending records vs cap 24; latent on growth — the same
C-7 "refuse to boot rather than truncate" class the file itself
follows elsewhere.

**F-INIT-1-3 (nit)** — `fb.size` is never validated by the kernel:
`mm::init`'s `(fb.size + 4095) / 4096` unchecked add feeds the
reservation loop bound — a crafted huge size → boot-time OOM panic
(fail-closed at worst); `region.start + region.size` unchecked adds
in `collect_reservations`/`import_region_window` wrap-clip
conservatively (a wrapped end reads tiny → less PMM coverage —
harmless direction). And `kernel_phys_start`/`kernel_phys_end`/
`kernel_size` fields are informational — never cross-checked against
`__kernel_end` (the authoritative source is the symbol), so a lying
value changes nothing the kernel computes. Recorded as the trust-edge
map, not a hole.

## C. First-pass closure (A-I1-1..6 at HEAD)

Every finding of `AUDIT-REPORT-INIT-TRACK-1.md` re-verified:

- **A-I1-1 (major) — CLOSED.** `delete_thread` now captures ALL bound
  TCB objects (`tcb_objects_bound_to_thread`, scheduler.rs:4036-4048)
  and clears them identity-exact + generation-exact post-erase
  (`unbind_all_tcb_objects_bound_to`, scheduler.rs:4229 →
  space.rs:8407) — the multi-binding sibling is dead; `SYS_TCB_BIND_THREAD`
  refuses a `dying`/gone target inside the CAP_SPACE hold
  (mod.rs:1632+).
- **A-I1-2 (minor) — CLOSED.** The PT_LOAD validator exists in BOTH
  `elf_load_pages` (:1704-1721) and the staging loop (:2904-2916,
  :2952-2956 belt): `p_filesz ≤ p_memsz`, `p_offset + p_filesz` inside
  the member, `p_vaddr + p_memsz` no-wrap, checked arithmetic →
  `malformed`.
- **A-I1-3 (minor) — CLOSED.** Staged stack + DDENV pages zeroed via
  SCRATCH `write_bytes(…, 0, 4096)` arms (:2997, :3149).
- **A-I1-4 (note) — dispositioned.** `SPAWNED_DOMAIN_PRIORITY = 128`
  contract line (spawn_door.rs:108-123) — the probe-priority write is
  the bound itself.
- **A-I1-5 (note) — CLOSED.** Registry LOOKUP reply_cap mints
  `rights: WRITE` (registry/src/main.rs:230-260); the kernel narrows
  Endpoint → WRITE-only on the reply leg (F-CAP-REV-1-1).
- **A-I1-6 (note) — standing residual**, documented: a live spawned
  program holding the pm epoch starves other clients for its lifetime
  (sanctioned, gated by the tid-class gate).

## D. Spawn authority — what "init-only" actually binds (F-INIT-1-4, minor)

The first pass recorded "spawn init-only by CONSTRUCTION"; the
mechanism at HEAD is **caller-class, not init-identity**:

- The pm endpoint retypes inside init's root and registers `pm` into
  the embedded registry (spawn_door.rs:567-573) — but the registry
  LOOKUP is open: **every domain spec carries the registry door**, so
  every domain can resolve `pm` to a WRITE-only cap and call it.
- HELLO binds the epoch to `sender` = the kernel-written
  `sender_tid` (:640-660) — unforgeable (not a wire word; the M-U2-3
  reasoning rejecting badges is correct at anchor).
- The authority gate (`RUN|KILL|BUDGET`) refuses only
  `pool.tid_is_spawned(sender)` (:709-714) — i.e., spawned programs.
  Every other caller class (shell — the designed client — but also
  vfs_server, llm_agent, vision_agent, console, tmpfs, assistant,
  registry itself) may RUN.
- RUN is bounded: `user-<name>.elf` manifest members only
  (`decode_name` [alnum_-] ≤ 32B → `user-<name>.elf`), 4 pool bands,
  and the spawned spec is the claims-free minimal
  (`requests: &[]`, `grant_untyped: false`, `claim_span: EMPTY`,
  `registry_door: true`, everything else None — :410-426) — a spawned
  program inherits only the badged WRITE registry EP at child slot
  96 (M-U-2a) and cannot mint authority.

So the R-U-3 invariant's *implementation* admits spawn authority to
any non-spawned domain — wider than the name "init-only" and wider
than the first pass's wording. Consequence is bounded (pool
exhaustion is a 4-band DoS class; no authority moves through the
spawn product itself), which is why this is m not M — but the
capability-graph class the invariant names is not the class the code
enforces.

**Owner suggestion.** If "init-only" is the intent, gate RUN/KILL on
the epoch-bound tid's *domain identity* (e.g., record which
registered service requested the HELLO and admit only the pm-door
designated class), or record in the contract doc that the invariant
is "non-spawned-class spawn" and rename R-U-3 to match.

## E. Wire-word sentinel census (F-INIT-1-5, nit)

The spawn pull stream is structurally in-band: `spawn_reply_split`
separates `class = word & 0xFFFFFFFF` from `payload = word >> 32`, so
any proc-table/budget data word whose low 32 bits equal `0x77`
(SPAWN_ERR) or `0x78` (SPAWN_DONE) aliases a sentinel class.
`spawn_pull_word`/`pull_bounded` (userland_rt lib.rs:453-546) surface
the aliased word as `Ambiguous` — typed and honest, never silently
swallowed — and `d3_pull_word` runs the same shape on the D3 side.
The class mirrors the vfs cycle's: sentinels can be minted from raw
data words, and every consumer classifies honestly rather than
treating the low32 pattern as reserved. Recorded so the next lane
inherits the census, not as a hole.

## F. Panic census + the silent spin (F-INIT-1-6, nit)

Non-test `unwrap`/`expect`/`panic!`/`assert!` in the three surfaces:

- **init (2 sites):** `loader.rs:3074-3075` —
  `u32::try_from(generation).expect("claim generation exceeds the
  DDENV u32 field")` panics on a kernel-supplied bound (a claim
  generation > u32::MAX — unreachable under real claim counts);
  `loader.rs:3079` — `resolved[i].unwrap()` on an Option the same
  function just proved `Some` (internal invariant).
- **libveridian (4 sites):** `ipc.rs:20` `assert!(bytes.len() <= 32)`
  — ServiceName refuse-at-construction (documented F-ULIB-1-7);
  `syscalls.rs:866-867` two asserts on `device_claim_target`
  arguments (pack-time refuse on caller values); `allocator.rs:15`
  the alloc-error handler (domain-local OOM).
- **bootloader (12 sites):** all boot-time fail-closed aborts
  (UEFI init, file load, page/stack/BootInfo/stub allocation, the
  two fail-closed reserved drains, FS discovery).

The filed item is the *handler*, not a site: `init/src/main.rs:6123`
`#[panic_handler] fn panic(_info: &PanicInfo) -> ! { loop {} }` —
a panic anywhere in init (registry server, spawn door, choreo
threads) spins the CPU silently with **no serial marker**; every user
domain prints a named failure before halting, init alone is
diagnostically invisible. Note-class: it lies about liveness (the
machine looks busy, not dead).

## G. Verified-CONFORMANT list (the closed census)

1. **Reply decoders.** Every libveridian decoder's register-read set
   matches the kernel's verbatim write set, verified arm-by-arm
   against the 76-arm dispatch census (76 arms / 80 covered numbers —
   matching the frozen manifest's 80-members/76-arms record, r40_4):
   `ipc_call` reads rax/rdx/r8/r9/r10/r12 + writes nothing to rdi/rsi
   (badge/sender_tid honestly zeroed — the reply leg delivers
   neither); `ipc_reply_recv` reads rax/rdx/r8/r9/r10/r12/r14 (+ full
   `RecvOutput` via the r14 out-ptr — F-ULIB-1-4 fixed); `ipc_receive`
   reads rdi/rsi into `_` discards while the r14 out-ptr carries the
   struct; `device_claim` rdx→generation full-word (F-ULIB-1-6);
   `device_cfg`/`device_cfg_read` rdx→dword→u32 (kernel dword is u32
   — honest); `interrupt_msi_bind` rdx→addr/r8→data (kernel writes
   `u64::from(u32 fields)` — the `as u32` decodes are honest);
   `vm_create`/`vcpu_create` `ret >= SYS_ERR_VM_INVALID` band (DENIED
   < INVALID numerically — documented); `virtio_read_isr`/
   `virtio_get_status` `ret as u8` — kernel returns u8-or-MAX only
   (mod.rs:5681-5760); `vcpu_run`/`vcpu_regs`/`gmem_map_range`/
   `dma_domain_getfault`/`tcb_fault_reply` — all read exactly the
   registers their arms write.
2. **Error decode.** Typed `SYS_ERR_*` band (`u64::MAX-1..=u64::MAX-19`
   + `u64::MAX`) preserved verbatim through every `Err(ret)`; no
   0/-1 folding, no panic-on-typed-error.
3. **init mint attenuation.** `spawn_agent` mints per-spec, not
   verbatim: TCB minted WRITE-only (:932-942, ADR-0005), registry EP
   rights-split `RW if Registry else WRITE` (:944-948), scratch frame
   ALL (:987-993 — a frame's natural mask), Registry probe TCB
   WRITE|REVOKE (:1009-1017), spawned-program spec claims-free
   minimal (:410-426).
4. **Bootstrap provenance.** Every domain leg enforces the dual
   check: `entry_rdi == DDENV_MAP_VADDR` AND
   `corroborate_ddenv_zero` (magic + VERSION=2 + device_count == 0)
   — ask (:517-554 also binds `thread_arg0`), tmpfs (:136-144),
   shell (:10999-11009), vfs (:159-182, plus the `entry_rdi==0` →
   VFS_LEGACY_MODE honest fallback for the agent path); agents
   (spawn_agent) get arg0=agent_idx — they read no RDI by
   construction.
5. **Kernel cap-deposit leg.** `resolve_ipc_send_caps` refuses Null,
   non-GRANT, dead roots; `deposit_ipc_caps_leg` refuses Authority/
   SharedFrame transfers, preflights binding capacity, narrows
   Endpoint/Notification on the reply leg, derives CDT all-or-nothing.
6. **pm door authority lattice.** Epoch binds kernel-written
   sender_tid; HELLO malformed-shape refuse (`words[2] != 0 ||
   length < 3`); dead-epoch reclaim via the 944 probe; busy vs
   negotiate arms; tid-class gate on RUN/KILL/BUDGET; typed KILL
   lattice incl. `SPAWN_ERR_STALE_BINDING`; NEXT→DONE pull.
7. **BootInfo self-validation** — `is_valid()` bounds all counts +
   Option-pair agreement; PMM: symbol-derived kernel range, sorted
   reservations, Usable-overlap panic, `verify_reservations`
   self-test panic, 1 MiB floor.
8. **Registry embedded server.** REGISTER `extra_caps ≥ 1 && count <
   16`; badged callers → `status 5` REGISTER_DENIED (M-U-2a);
   reply_cap mints WRITE-only; non-kept deposits revoked ≤3; owner_tid
   kernel-written.
9. **init-side send encoders.** `send_words_with_caps` passes
   `cap_cptrs.len()` verbatim → `> 3` refused kernel-side
   (fail-closed; no Option decode → no cptr-0 decay sibling).

## Notes (proven-inert or bounded residues)

- `num_huge_pages.min(512)` (bootloader paging.rs:96) caps the
  higher-half kernel mapping at 1 GiB — kernel images ≫ 900 MiB
  would truncate silently; unreachable at real image sizes.
- `pd_extra` PDPT slot maps phys 0..1 GiB a second time under the
  next kernel PDPT entry (paging.rs:108-116) — an intentional second
  alias for heap growth, not a hole.
- `load_file` short-read truncates honestly (F-BOOT-1-8); the
  `unclaimed` kernel-deposit warn (main.rs:121-125) relies on
  pending-reserved coverage — documented F-BOOT-1-4.
- `static mut` singletons (`PENDING_RESERVED`, `PT_FRAMES`,
  `PROC_TABLE`, `INITRAMFS_BASE/LEN`) — single-threaded contexts,
  recorded shape.
- `decode_name`'s [alnum_-] ≤ 32B bound + `user-<name>.elf` member
  resolution means a service name (e.g., `vfs`) decodes but resolves
  to an absent member — refusal, never substitution.
- The `registry_door: true` spawned-program EP arrives badged
  WRITE-only at child slot 96 (M-U-2a); the spawned program's
  `REGISTER` attempt would be `out.badge != 0` → status 5 — the
  M-U-2a gate verified load-bearing.

**Gates.** `cd /tmp && RUST_MIN_STACK=16777216 cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --lib` GREEN;
`tools/check-abi-freeze.sh` PASS; `cargo check -p veridian-kernel`
clean — all recorded verbatim in
`kernel/logs/solo-integration/audit-init-1.cmd.txt`.

**Re-aims.** Marked `Re-aim (audit-init-1)`: 14 SUCCESSORS member
admissions + size bumps, `LAST_OK` + assert bump in r_llm_audit1 /
r_fp_rev1, ~15 last-row `| audit-init-1 |` disjunctions, ~29
last-mod `pub mod r_init_audit1;` disjunctions (incl. fp_rev1's hard
assert_eq → disjunction at equal strength), the pw2r nine-file
SUCCESSORS-size census +1 + member assert, the [55..38]→[56..39]
size-table mirrors in 14 mirror pins + usize/str literal-mirror
bumps, and fp_rev1's own 14-file (path, size) census +1 — zero
`kernel/src` bytes.
