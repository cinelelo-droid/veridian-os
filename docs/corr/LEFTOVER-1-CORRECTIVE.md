# LEFTOVER-1 Corrective — AUDIT-REPORT-LEFTOVER-1 findings

Lane: `a-lo-corr` · branch `corr/leftover-1` · cut from
`hoplite/parion-f1e092d0` tip `ebf6a905` (the merge that landed the
audit). Anchors re-derived at that tip.

Convention: one commit `corr a-lo-corr: ×1`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every
refusal reuses the loader's existing `Option<…>`/`return None` shape;
no new error types, no wire change — the registry's `sender_tid` field
is a kernel-written delivery field the wire already carries);
host pins re-aimed at equal-or-greater strength in `r_lo_audit1.rs`
plus 13 new post-fix pins in `r_lo_corr.rs` (wired at the END of
lib.rs) + one collateral re-aim in `r_comp_audit1.rs` (the load_elf
signature needle). TCG-only evidence; every loader/vmm claim below is
the compile-verified twin — nothing here claims hardware.

## Dispositions

| finding | verdict | pre anchor (audit tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-LO-1-1 (M) | **FIXED** | `USER_SPACE_LIMIT = 0x8000_0000_0000_0000` ×2 (elf.rs:165/:299); start-only check; abi.rs:480 sibling literal | elf.rs `const USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1;` + `end_vaddr = start_vaddr.checked_add(phdr.p_memsz)?` + `end_vaddr > USER_SPACE_LIMIT`; abi.rs `pub(crate) const USER_CANONICAL_TOP = crate::mm::user_range::USER_CANONICAL_TOP`; vmm.rs belt in `map_page_no_flush` + `map_huge_page` | The sanctioned fix verbatim: the loader bound is a mechanical derivation of the paging layer's single authoritative constant (`mm::user_range::USER_CANONICAL_TOP = 0x0000_7FFF_FFFF_FFFF`) — never a second literal. The whole phdr extent (`vaddr + memsz`) is checked under `checked_add`, so a segment crossing the user-half boundary refuses. The kernel-wide sibling census found abi.rs's duplicate literal — now an alias — and no other `1<<63`/`0x8000…` user-half bound remains (the other large-shift literals are NPT/EPT/IOMMU hardware bitfields, unrelated). Because the shared upper-half copy in `VSpace::new` is a legitimate mechanism, the belt lands where the hazard actually lives: both map paths refuse `PageFlags::USER` at `pml4_index() >= 256` before the leaf walk — kernel-half maps (LAPIC/IOAPIC/direct-map legs, all non-USER) pass untouched; a crafted `p_vaddr` can never index a kernel-half slot even if a future caller forgets the loader bound. Invariant held: a vaddr the loader accepts can never index a kernel-half slot. |
| F-LO-1-2 (m) | **FIXED** (report's fail-closed option) | `segment_page_flags` minted `WRITABLE`-without-`NO_EXECUTE` for `PF_W|PF_X` → `map_page` `panic!` | `fn segment_page_flags(p_flags) -> Option<PageFlags>` with `if (p_flags & PF_W) != 0 && (p_flags & PF_X) != 0 { return None; }`; `load_elf` propagates `let seg_flags = segment_page_flags(phdr.p_flags)?;` | The report offered refuse-at-mint vs. refuse-at-map; the fail-closed mint refusal matches the sibling `merge_page_flags` Option discipline already in the same file. The `panic!` arm remains for non-loader callers — unreachable from the loader. |
| F-LO-1-3 (m) | **FIXED** | reserved VA literals scattered at use sites; no exclusion of `p_vaddr` | `pub(crate) const` windows on `loader/mod.rs` (`TELEMETRY_USER_VA`, `INITRAMFS_USER_VA`, `USER_STACK_TOPS`, `USER_STACK_PAGES`) + `STACK_TOP`/`STACK_PAGES` on `component/consumer.rs` root; `vaddr_overlaps_reserved` + cfg-split `component_stack_overlaps` in elf.rs; `initramfs_size` param | The fail-closed option over a PTE-occupancy check in `map_page_no_flush`: legitimate remaps exist in-tree (the R01D TLB fixture maps frame_b over frame_a at the same VA; the ELF dedup arm merges flags onto an installed leaf) — an occupancy refusal would have broken both. Instead the loader refuses any PT_LOAD overlapping the reserved windows, computed once from the hoisted constants: telemetry page, initramfs window (sized by the post-load `initramfs_size` param), every `USER_STACK_TOPS` band, the shared `INVENTORY_MAP_VADDR` window (FROZEN shared/ — the const itself is the single truth), and the consumer's `STACK_TOP` band consulted under `#[cfg(feature = "component-manifest")]` (off by default; a no-op otherwise — the reserved VA never exists in a build without the consumer). `vmm.rs`'s `TELEMETRY_USER_VA` is now `crate::loader::TELEMETRY_USER_VA` — the literal was already drifting into a second site at :1104. The `map_huge_page` `already mapped` refusal stays a sibling shape, not a template. |
| F-LO-1-4 (n) | **FIXED** | `loaded_pages_count >= MAX_LOADED_PAGES` after alloc+zero+map | same arm moved BEFORE `allocate_with_color` | The cumulative arm now consults before any side effect — the 513th page is refused clean, not allocated-then-refused. The per-segment `num_pages > MAX_LOADED_PAGES` bound is untouched. |
| F-LO-1-5 (n) | **FIXED** | `e_entry` checked vs `USER_SPACE_LIMIT` only | `entry_mapped` consult over `loaded_pages[..loaded_pages_count]` before `Some(header.e_entry)` | The entry must land inside a page a PT_LOAD actually mapped (`e_entry >= vaddr_page && < vaddr_page + PAGE_SIZE`, saturating) — an entry into unmapped VA refuses instead of returning `Some` over a guaranteed #PF RIP. |
| F-LO-1-6 (n) | **FIXED** | `p_memsz < p_filesz` accepted | `phdr.p_filesz > phdr.p_memsz` → refuse, ahead of the `p_memsz == 0` skip | ELF requires `memsz >= filesz`; the refusal sits before the `memsz == 0` continue so `memsz==0 && filesz>0` refuses rather than silently dropping — file bytes can never land past the mapped footprint. |
| F-LO-1-7 (n) | **FIXED** | EI_CLASS/EI_DATA/EI_VERSION/e_type/e_version never read | header gate: `e_ident[4] != 2 \|\| e_ident[5] != 1 \|\| e_ident[6] != 1 \|\| e_version != 1 \|\| (e_type != 2 && e_type != 3)` → refuse | Non-ELF64 (≠2), big-endian (≠1), bad version (≠1), or non-EXEC/DYN (2/3 only) files refuse after magic, before the phdr walk. |
| F-LO-1-8 (m) | **FIXED** | append-only `(name, cap)` rows; no delete/sweep/generation | 3-tuple rows `(name, cap, owner_tid)`; `sweep_dead()` + `release(i)`; `probe_armed` gate; admission sweep before `REGISTRY_FULL` | Per the report's smallest-shape option: no wire change — each row records the registrar's kernel-written `out.sender_tid` (unforgeable — kernel assigns it on delivery; every current registrar registers from its own thread). The sweep probes each holder's tid via `tcb_bind_thread` on the init-minted scratch TCB at `REGISTRY_PROBE_TCB_SLOT = 11` (slot 10 collided with `CHILD_CSPACE_MBX_FRAME_SLOT`; `spawn_agent` mints it WRITE\|REVOKE under `AgentKind::Registry` — registry holds no untyped of its own, so init provisions the probe). A proven-dead tid → `release`: `cnode_revoke` the deposited copy + swap-remove — the name frees, the stale endpoint dies. Lookup-hit probes serve the same release before answering; `count >= MAX_SERVICES` sweeps before `REGISTRY_FULL` refuses. Fail-closed: an unarmed probe (mint refused at spawn) is verified once by self-bind at boot — `probe_armed == false` → no sweep, no destructive guess (the audit's own conservative shape, matching tmpfs's HELLO-sweep discipline). Rebind safety: `ensure_tcb_target_isolation` refuses a rebind to a different tid without REVOKE — the minted grant carries it deliberately; re-binding to the same tid is idempotent (stored priority re-apply is a no-op at the retype default). |
| F-LO-1-9 (n) | **FIXED** | `kernel/src/object/` 153 LoC dead shadow module | `mod object;` removed from main.rs; `git rm -rf kernel/src/object/` | The zero-reference `#[allow(dead_code)]` vocabulary (ObjectHeader/Endpoint/Notification/VSpace/FrameObject + `next_object_id`, fixed `[u64; 16]` queues) is deleted outright — the live equivalents in `kernel/src/ipc/` + `cap/space.rs` are the only object vocabulary. |
| F-LO-1-10 (n) | **FIXED** | unbounded `loop { ipc_call … yield_now() }` | `for _ in 0..LOOKUP_RETRIES (4096)` + exhaustion refusal | The bound is the tmpfs-class convention (attempt count, no deadline machinery — `ipc_call` itself has none). On exhaustion: print + `loop { yield_now(); }` park — a typed refusal, never a silent forever-spin; a missing `llm_endpoint` (`u64::MAX`) still can't be dereferenced. |

## Note dispositions (verbatim)

| note | verdict | reason / what landed |
| --- | --- | --- |
| A-LO-1-1 | **WON'T FIX** (reason) | `load_elf`'s resource legs (frame alloc, map) panic rather than return `Err` — the loader runs before any recovery surface exists and both callers already treat `None` as fatal (init `.expect`s; consumer `unwind_spawn`s). Panic-on-OOM is the honest disposition at boot; the arms are pinned as the documented shape. |
| A-LO-1-2 | **WON'T FIX** (reason) | tmpfs `DELETE` leaves arena bytes allocated — unreachable per the audit (DELETE isn't on a commissioned op). Scrubbing is a real change for a leg that can't run. |
| A-LO-1-3 | **WON'T FIX** (reason) | `fd_alloc` writes the TFd before the fallible `add_fd` — unreachable under the mirrored bound (the same capacity consult gates both). Reordering would appease a path that can't be taken. |
| A-LO-1-4 | **FIXED** | The dead `msg.info.extra_caps = out.extra_caps_count as usize;` bookkeeping copy is removed — the decoders read `msg.info.length` and gate cap presence on `out.extra_caps_count` directly; the copy wrote a field nothing read. |
| A-LO-1-5 | **WON'T FIX** (reason) | REGISTER accepts any deposited cap type — the door's contract is "a cap the caller can name", and a badged/mismatched cap is already refused downstream at use time. Type-narrowing the deposit is a wire-semantics change. |
| A-LO-1-6 | **VERIFIED** (informational) | The commissioned pixel-dims surface does not exist — the leg is a fixed 23-byte payload into a bounded 32-byte read; `v.push(99)` stays a dead store (pinned as its own anchor — other lanes' pins reference it); `SHARED_VADDR`'s textual collision is a reserved-window entry, discharged under F-LO-1-3's exclusion. |
| A-LO-1-7 | **WON'T FIX** (reason) | The `seg_end_file` bound still refuses `filesz == 0` + `p_offset`-past-EOF segments — the audit's own verdict was fail-closed over-strict; loosening it buys spec-legality for a segment that maps nothing. The F-LO-1-6 refusal lands ahead of it without disturbing the order. |
| A-LO-1-8 | **WON'T FIX** (reason) | The `.expect` vs `unwind_spawn` asymmetry is load-bearing: init's spawn path is boot-critical with nothing to recover into; the consumer's is restartable. Both arms remain pinned as the intentional shape (init's expect call-site re-aimed to the new `load_elf` signature). |
| A-LO-1-9 | **FIXED** | `inventory.rs`'s `as_u64() + DIRECT_MAP_OFFSET` is now `checked_add(DIRECT_MAP_OFFSET).expect("[INVENTORY] frame direct-map overflow")` — the elf.rs checked-add discipline, no style drift. |

## Censuses (post-fix)

User-half boundary census (F-LO-1-1) — the literal must occur at
exactly one authoritative site kernel-wide:

| site | role |
| --- | --- |
| `kernel/src/mm/user_range.rs` `pub const USER_CANONICAL_TOP = 0x0000_7FFF_FFFF_FFFF` | the ONE literal |
| `kernel/src/loader/elf.rs` `USER_SPACE_LIMIT = USER_CANONICAL_TOP + 1` | mechanical derivation |
| `kernel/src/syscall/abi.rs` `pub(crate) const USER_CANONICAL_TOP = crate::mm::user_range::USER_CANONICAL_TOP` | mechanical alias (was a second `0x8000…` literal) |
| `0x8000_0000_0000_0000` / `0x0000_7FFF_FFFF_FFFF` elsewhere in kernel/src | **zero** — pinned `<= 1` authoritative site |

Reserved-window census (F-LO-1-3) — each VA is a single-truth const
consulted by `vaddr_overlaps_reserved`:

| window | const (site) |
| --- | --- |
| telemetry `0x7FFF_FF00_0000` | `loader::TELEMETRY_USER_VA` (aliased by vmm's `TELEMETRY_USER_VA`) |
| initramfs `0x6000_0000_0000..` | `loader::INITRAMFS_USER_VA` + `initramfs_size` extent |
| user stacks `0x7000_000*_0000` | `loader::USER_STACK_TOPS` × `USER_STACK_PAGES` |
| inventory `0x7FFF_FE00_0000` | `veridian_shared::inventory::INVENTORY_MAP_VADDR` (FROZEN shared/) |
| consumer stack `0x7FFF_FFFF_F000` | `component::consumer::{STACK_TOP, STACK_PAGES}` — cfg `component-manifest` |

Registry liveness census (F-LO-1-8): sweep consult = lookup-hit probe
+ admission sweep before `REGISTRY_FULL`; release = deposit revoke +
swap-remove; probe arm = init-minted `REGISTRY_PROBE_TCB_SLOT` TCB,
WRITE|REVOKE, self-bind verified once at boot.

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (audit-leftover-1 merged) | after |
| --- | ---: | ---: |
| `.rs` files | 248 | 246 |
| LoC | 146,422 | **146,434** (+12) |
| lexical unsafe | 570 | 570 (±0) |
| `asm!` (lines containing) | 135 | 135 (±0) |

Delta: `loader/elf.rs` +116 (bound derivation, extent check,
`Option` mint, reserved-window exclusion, span/capacity/class gates);
`loader/mod.rs` +21 (hoisted window consts + `initramfs_size`
threading); `loader/inventory.rs` +6 (checked_add); `mm/vmm.rs` +16
(USER-kernel-half belt ×2 + telemetry const alias); `syscall/abi.rs`
+3 (mechanical alias); `component/consumer.rs` +4 (module-root
consts); `main.rs` −1 (`mod object;`); `object/` −153 (deleted).

Recount commands (verbatim): `find kernel/src -name '*.rs' | wc -l` →
246; `find kernel/src -name '*.rs' -exec cat {} + | wc -l` → 146,434;
`rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src` sums → 570;
`grep -rhc 'asm!' kernel/src --include='*.rs'` sums → 135.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-lo-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (prior suite + 13 `r_lo_corr` pins + re-aimed audit cells; `| a-` family whitelisted → zero expected fallout).
- `tools/check-abi-freeze.sh` — PASS (`shared/` byte-identical; no new wire types — `sender_tid` rides the existing RecvOutput field).
- `cargo check -p veridian-kernel` — PASS (warnings only).
- TCG leg — **run**: `tools/run-phase4-virtio.sh --accel tcg --features "" --iommu none --virtio-blk 0 --smp 1 --timeout 90 --run-root /tmp/lo-corr-tcg` built+staged the stock image (the spawn-a-custom-image convention is the ESP/initramfs staging in `tools/run-*.sh`: `EFI/veridian/init.elf` is parsed by `elf::load_elf` at spawn), then `--skip-build` re-runs against ESP-patched `init.elf` phdrs — **craft A** (phdr `p_vaddr = 0x0000_8000_0000_0000`, the hole start): `[ELF] PT_LOAD vaddr in kernel space` → `Failed to load ELF binary` panic → `[FATAL] System halted`; **craft B** (`p_vaddr = 0x0000_7FFF_FFFF_F000`, `p_memsz = 0x3000` — extent crosses 2^47): `[ELF] PT_LOAD segment extends into kernel space` → same panic chain. Both bound arms TCG-observable; a filesz>memsz intermediate craft additionally confirmed F-LO-1-6's gate ordering (`[ELF] PT_LOAD filesz exceeds memsz`). The lane baseline boots identically to the base tree (`ebf6a905`) — same preexisting #PF I-FETCH-at-0 tail at the cnode negative-test point on both trees (not a lane regression); run-root artifacts `/tmp/lo-corr-tcg/` (craft-a.log, craft-b1.log, craft-b2.log, lane-baseline.log + .cmd.txt sidecars). TCG-only evidence, never hardware.

## Pre-existing observations (not lane findings)

- `cargo check -p veridian-kernel --features component-manifest` fails
  at BASE (`consume_collection_and_spawn` E0425) — verified identical
  with the lane's edits stashed; the default-features gate is the
  commissioned one and passes.
- The `r19_*`/R01D fixtures legitimately remap same-VA leaves — the
  F-LO-1-3 occupancy-check option would have refused them; the
  loader-side exclusion was the fail-closed discharge.
- `kernel/src/object/`'s deletion removes the audit's OBJ/OBJMOD
  census rows — the pins were re-aimed to assert absence at
  equal-or-greater strength (directory-exists + `mod object` +
  `kernel_object` reference census).
