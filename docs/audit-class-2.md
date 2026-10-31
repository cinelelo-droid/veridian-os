# audit-class-2 — second class-scoped audit cycle

Lane `audit/class-2`, cut from `hoplite/parion-f1e092d0` @ `5697bb55` (merge mtcore-rev-1).
Read-only adversarial audit: findings are filed, nothing in production code is fixed.
Verdict **findings-filed — 0c/0M/2m/5n** (7 findings).

## Scope

Whole tree: `kernel/src shared shell userland_rt init vfs_server tmpfs llm_agent registry
vision_agent crates assistant user libveridian assist_engine console ipc_copyout
ipc_timeout provider_svc read_elf roottask roottask_exit tcg_driver vmm_smoke`
(all `.rs`, `target/` excluded). Delta window for the C1–C13 re-census:
`git diff af8f300f..5697bb55 -- '*.rs'` — 310 files, 52,709 `+` lines
(~30k of it host-pin modules in `kernel/tests/`; production-code additions 8,738 lines).

## Method

- C7/C9/C14 made **exhaustive**: every site enumerated by recorded patterns and counts,
  each classified conformant / violation / latent.
- New classes: **C15** (check-then-use windows across lock drops) and
  **C16** (ReadOnly-posture escape), each censused tree-wide.
- C1–C6, C8, C10–C13 re-censused **only on the af8f300f..5697bb55 delta**.
- Findings already open in `TRACK-U-NATIVE-USERLAND.md` / `docs/*rev*.md` are cited,
  never re-filed.

## Class census

### C1 — fastpath/slowpath parity (delta only)
- Pattern: new syscall dispatch arms + separate fastpath legs in the delta.
- Delta adds no new fast/slow split: syscall/mod.rs hunks are the
  `SYS_SET_THREAD_PRIORITY` routes (`:1581`, `:1703`) and `SYS_IOPORT_GRANT`
  (`:6860`..), all single-path door arms sharing `scheduler::` revalidation.
- **conformant** (0 divergent pairs added).

### C2 — census-incomplete admit lists (delta only)
- New admit tables added since af8f300f: `TOOL_VERBS [&str; 23]`,
  `TOOL_RUN_VERBS [&str; 9]`, `TOOL_SYSINFO_SVC [&str; 6]`,
  `TOOL_REPAIR_SNAP [&str; 25]`, `SCRIPT_RO_VERBS [&str; 46]`
  (shared/src/assist_toolcall.rs), `U21_CONSUME [&[u8]; 21]`,
  `U21_PRODUCE_ONLY [&[u8]; 35]` (shell/src/main.rs).
- Membership-vs-usage invariants are pinned by the lanes' own host mods
  (`r_shell_ro_gate_rev1`, `r_u40`, conformance `cases.rs` asserting
  `TOOL_VERBS ∖ TOOL_RUN_VERBS` disjointness) and the RO gate fails closed on
  unlisted heads — **conformant**.

### C3 — staged-vs-dispatch drift (delta only)
- Delta "staged" occurrences are shell tmpfs staging windows
  (`sed`/`diff`/`fmt` line staging), not syscall staged-then-dispatch pairs.
- **conformant** — with the C9 drift exception folded into F-CLASS-2-1
  (the `spawn_agent` staging loop is the unfixed sibling of the A-I1-2 /
  F-MEM-1-7 validator family — see Findings).

### C4 — sentinel packing (delta only)
- `u64::MAX` added sites: 25 production lines — all the standard refusal-code /
  endpoint-sentinel idiom (`let mut ep = u64::MAX` + `!= u64::MAX` guards,
  `u64::MAX` wire refusals, `mock_transport` test handles). `usize::MAX`
  added sites: 21 — all kv-cache `pos_head` refusal-horizon semantics
  (documented, pinned by `r_kvcache_*`).
- **conformant**.

### C5 — try_lock drops / non-atomic lifecycle (delta only)
- `rg ".try_lock\()"` on added production lines → **4**:
  serial.rs `UART_HELD.try_lock()` (panic-path ring dump — contended-lock
  skip is the documented best-effort), two comment mentions, and
  vm.rs:1634 `v.latch.try_lock()` kick-dying probe — now carries the
  `dying_mirror.load(Ordering::Acquire)` fallback (F-CLASS-1-3 fix shape).
- **conformant**. Tree-wide `try_lock` stays 30.

### C6 — partial install on Err (delta only)
- Delta mutations-then-`?` sites reviewed: `vmm.rs:303/314`, `ecam.rs:341`
  (best-effort `unmap_page_no_flush` teardown legs), `syscall/mod.rs:7191`
  (dma_map_and_record retention unwind — F-CLASS-1-2 fix shape),
  `veridian-vfs-core/server.rs:4123` (`open_files.close` discard),
  `toolcall.rs:2961` (`cnode_revoke` cleanup). All deliberate by-design
  discards in unwind paths.
- **conformant** — with the spawn_agent unwind-absence folded into
  F-CLASS-2-1.

### C7 — magic literals (EXHAUSTIVE)
- `rg "\[[^\];]+;\s*\d+\]"` array-width decls tree-wide → **1,129** sites
  (width histogram: `;4]`×189, `;8]`×161, `;16]`×100, `;2]`×96, `;3]`×95,
  `;32]`×63, `;512]`×51, `;64]`×46, `;1024]`×28, `;256]`×24 …).
- Named-width `[T; CONST]` decls → **681** sites.
- Cross-site divergence scripts run: (a) every decl-named var compared or
  bounded against a bare literal → 163 raw hits, all name-collision noise or
  same-literal (`idxs: [usize::MAX; 8]` + `n < 8` — consistent but literal);
  (b) ALL_CAPS static bounds vs divergent literals → **0**; (c) `NAME[idx]`
  with literal loop bounds ≠ decl width → **0**.
- Sentinel widths `words[8]`/`cap_slots[3]`: one literal site each (defs only;
  `MAX_MSG_WORDS`/`MAX_EXTRA_CAPS` now name both — F-CLASS-1-5 closure leg).
- `u64::MAX` ×1,362 tree-wide / ×1,193 on the pinned 10-dir scope (C4
  alphabet), `4096`×143 / `0xFFF`×180 vs `PAGE_SIZE`×197 — page literals
  survive where no module alias is in scope.
- Latent literal-shadows (page-width redeclared): `cap/space.rs:4255`
  local `const PAGE_SIZE: u64 = 4096` shadows `mm/address.rs:13`'s canonical
  `pub const PAGE_SIZE`; `mm/mod.rs:191-194` framebuffer `4095`/`4096` math;
  `vmm.rs:2099` `MAP_BASE + i*4096` selftest stride; `syscall/mod.rs:2216`
  SYS_PRINT `len > 4096` semantic cap.
- **Violations**: F-CLASS-2-4 (refusal-message count literals `"(16 vars)"` /
  `"<= 7"`), F-CLASS-2-5 (ecam `hops >= 32` diverging from
  `capchain::MAX_STANDARD_CAP_HOPS = 48`).

### C8 — missing bounds on wire/boot input (delta only)
- New wire-input parsers in delta: `pci/capchain.rs` standard-walk
  (`standard_cap_link_valid` bound `0x40..=0xFC`+alignment +
  `MAX_STANDARD_CAP_HOPS` hop cap) and extended-walk (range+alignment +
  visited-array cycle detect + `MAX_EXT_CAP_HOPS`, malformed→`None` never
  fabricated-absence); `pointer+4`/`+8` over-reads refused by
  `config_phys`'s `offset <= 0x0ffc` — verified. `userland_rt` diff/search/
  sysinfo execs bound windows by `TOOL_WIN_MAX = D3_BULK_MAX = 4096`.
- **conformant**.

### C9 — unchecked arithmetic on external input (EXHAUSTIVE)
- `rg` over the whole tree for `+ - * <<` on values derived from syscall
  registers (`frame.rX`), wire words (`out[]`, `w[]`), boot info, ELF/file/
  tmpfs bytes, and model/tool input → raw-hit file `/tmp` census then
  per-site classification:
  - register-direct `frame.rX <op>`: **0** (unchanged since class-1).
  - wire/boot/file once-removed: 617 raw arithmetic lines reviewed; all but
    the findings below are bounds-first, `checked_*`, or on internally-bounded
    values (validated domains `{12,21,30}` size_bits, `≤ MAX_FDS` gates before
    `out[5]+1`, `size*8 ≤ 32` match arms, buddy-order shifts).
- **Violations**: F-CLASS-2-1 (spawn_agent staging loop), F-CLASS-2-3
  (`is_address_in_usable_ram` `region.start + region.size`).
- **Latent**: F-CLASS-2-7 (`stage_lines` `as u16` narrowing rides
  `TOOL_WIN_MAX = 4096` with no compile-time tie).

### C10 — dead/vacuous host-pin evidence (delta only)
- 30+ new `r_*.rs` pin modules in delta; largest spot-checked
  (`r_kvcache_r1_rev` 1,091 lines, `r_g26` 986, `r_g27` 967, `r_u40` 612,
  `r_wave5_rev` 599): `assert` counts 32–90 per mod, `count_in` +
  verbatim-needle + recount-tuple conventions, zero `assert!(true)` /
  self-equality vacuities.
- **conformant** at sample granularity (the pin-mods are uniform in shape;
  the five largest plus the RO-gate mod were read).

### C11 — Option/None minting authority (delta only)
- Delta `None`/`Some` minting sites: `tcb.rs:518/593` (`allowed_io_ranges`
  cleared on root swap — the R-CLASS-REV-1-1 fix), `syscall/mod.rs:6867-6878`
  (first-empty `Some((start,end))` install, deterministic truncation),
  `:7497-7501` (root rebind clears derived ranges), serial ring
  `holder: Option` mechanics. No `None => root` / `unwrap_or(root)` decodes
  added (census stays 0).
- **conformant**.

### C12 — silent-success bookkeeping (delta only)
- `let _ =` on added production lines → **19**; every site is a deliberate
  cleanup/teardown discard (`unmap_page_no_flush`×3, `unmap_domain_iova`,
  `cnode_revoke`, `open_files.close`, `with_tcb_mut` dead-entry skip in the
  ioport sweep — the sweep's discard IS the intended skip) or
  output-only `con_write` swallows in shell printers.
- **conformant** — `consumer.rs` delta actually *removed* two `let _ =
  destroy_cspace_handle` swallows (R-CLASS-REV-CORR-1-2 fix: report now
  consumed → drives `recompute_ioport_ranges`).

### C13 — stale-slot/generation gaps (delta only)
- Generation checks in delta all recheck inside a hold or carry
  `(idx, gen)` pairs to revalidating actors: `set_thread_priority(idx,
  new_pri, Some(target_gen))` at :7616, `destroy_vspace(bound_vspace,
  bound_generation)` at TCB_DELETE :1487 (documented residual at :1482-1483 —
  cited, not refiled), `tcb.set_cspace` identity-keyed invalidation.
- **conformant**; the surviving family member is filed as F-CLASS-2-2 (C15).

### C14 — doc/code drift (EXHAUSTIVE)
- In-tree `file.rs:NNNN` citations → **7**: six broker-module headers
  (`platform/broker/{error,broker,session,resource,registry,lifecycle}.rs`)
  cite the frozen external sandbox `lib.rs` provenance (archive present at
  `kernel/logs/phase2/adaptation-diffs/broker/lib-split.rs.diff` — frozen
  target, latent-by-construction), `shared/src/ddenv.rs:387` →
  `shared/src/inventory.rs:269` (verified live — the `.position()` walk).
- Same-file `:NNNN` citations → **3**, all three STALE → F-CLASS-2-6.
- Constant/count doc claims: enumerated 1,546 `//`-comment number claims
  tree-wide; the falsifiable subset (doc asserts a value code defines)
  spot-verified: `SCRIPT_RO_VERBS [&str; 46]` = 46 members ✓,
  `PENDING_EXIT_VSPACES` "8-slot" = 8 ✓, `MAX_MSG_WORDS` "8 words + 3 caps"
  ✓, `D3_BULK_MAX` "512 words" ✓, capchain "12-bit next" ✓,
  ecam "32 hops" consistent with its literal (but divergent from the shared
  48-hop bound — folded into F-CLASS-2-5).
- **Violation**: F-CLASS-2-4's message-literal counts are the doc-drift edge.

### C15 — check-then-use windows (NEW)
- `scheduler::with_tcb_mut` census → **97** call sites in kernel/src; every
  generation check either rechecks inside the hold or hands `(idx, gen)` to
  a revalidating actor (:121 `pair_pending_call`, :318/:515/:4373/:4909 T4c
  pops, :1455+:1487 TCB_DELETE captured-pair + revalidate, the a-tcb-corr
  F-TCB-1-4 probes :1944/:2083/:2127/:2545/:2608, :3159 CAP_SPACE fused —
  F-CLASS-1-1 fix, :4108 F-IPC-1-11 frame read inside hold, :7616 gen-tagged
  set_thread_priority).
- `helpers.rs` holders all revalidate inside their holds
  (`thread_cspace_root_handle` :234, `bound_tcb_thread_idx` :337-360,
  `release_provisioned_user_stack` F-MEM-REV-1-2 fused consult→walk).
- Fused multi-lock holds verified: `recompute_ioport_ranges` (CAP_SPACE held
  across whole sweep — R-CLASS-RRC-REV-C-4/5), `ipc_*_deposit_and_commit`
  (CAP_SPACE→THREADS fused), MSI bind m-36-1 dedupe inside the insert hold,
  `destroy_vspace` CAP_SPACE→PAGE_TABLE_EDIT_LOCK→CREATED_VSPACES ordering,
  `SYS_VIRTIO_DMA_MAP` authorize→drop→`dma_map_and_record` m-35-2 re-read
  under `with_entry`.
- `vm.rs` `kick()`/:1668 `Vcpu::detach`: latch-drop window bounded by the
  cap pin on the VcpuObject + fields frozen once `dying` — conformant/latent.
- **Violation**: F-CLASS-2-2 (the IRQ-sweep quiesce re-mint window).

### C16 — ReadOnly-posture escape (NEW)
- Flow: `script_gate` → `ScriptGate::ReadOnly` → `ConfirmGate::
  exec_script_ro` (userland_rt/toolcall.rs:3655) → `ScriptRoGuard::arm()`
  (shell/src/main.rs:5353-5365, Drop-restores incl. nesting) → `exec_script`
  arms `SCRIPT_CAP` → `u26_dispatch_row` → `dispatch_line` → `dispatch` gates:
  assign-shape pre-gate :13261, head-class gate :13323, RO gate :13342
  (`SCRIPT_CAP && SCRIPT_RO && !script_ro_stage_ok(...)` → `u26_refuse` `":
  read-only"`).
- `script_ro_stage_ok` = `SCRIPT_RO_VERBS` membership (46-list) ∧
  `!tail.contains(b'>')` ∧ `script_stage_class == ReadOnly`; unlisted heads
  fail closed. `script_stage_class` covers tail-dependent verbs (xargs
  consume, `history -c`, `trap` payload, `set`/`export` tail, `$`-sourced
  expansion — all → Mutating).
- Dispatch↔alphabet census: **99** dispatch verb strings; coverage =
  RO_VERBS ∪ TOOL_RUN/known-Mutating ∪ Interactive ∪ keywords ∪ `exit/quit`
  leaves only `comm fmt fold join nl paste rev sed seq tac uname yes`
  (u40 text verbs — all read-only implementations, absent from RO_VERBS →
  refused under RO by the unlisted-head rule; conservative, conformant).
- Raw state writes census (`u19_assign`/`u19_store`/`u19_unset`/
  `u32_pos_install` → 28 call sites): every one reachable only inside a
  Mutating verb arm (cmd_set/export/unset/let/read/getopts), inside
  dispatch's pre-gated assign loop (:13277), or under `u26_run_file`
  (source/eval — Mutating heads; the `rc` boot read is startup, consent-free
  by construction). The for-loop variable `u19_store` :7367 is covered by
  the `u19_var_snapshot`/`u19_var_restore` pair on EVERY exit path
  (R-SHELL-RO-GATE-REV-1-1 fix verified).
- Re-entries all funnel into the gated dispatch: `$(` inner `dispatch_line`
  (:9062 — gated at the inner dispatch even though expansion precedes the
  outer gate), `eval`/`time`/`xargs` re-dispatch (:11774, :15979), `case`-arm
  bodies. Trap delivery gated `!SCRIPT_CAP` :13586 (ERR trap cannot fire
  under script exec). `u28_record` history append only at the REPL :16573.
  `NoConfirm` refuses everything; `ConfirmGate` is the only
  assistant→shell exec path.
- **conformant** — zero escapes found.

## Findings

| ID | sev | class | site |
|----|-----|-------|------|
| F-CLASS-2-1 | minor | C9/C3/C6 | init/src/loader.rs:1157-1356 |
| F-CLASS-2-2 | minor | C15 | kernel/src/syscall/mod.rs:7543-7561 |
| F-CLASS-2-3 | nit | C9 | kernel/src/cap/space.rs:8612 |
| F-CLASS-2-4 | nit | C7/C14 | shell/src/main.rs:7368+7884, kernel/src/syscall/mod.rs:223 |
| F-CLASS-2-5 | nit | C7 | kernel/src/pci/ecam.rs:507 |
| F-CLASS-2-6 | nit | C14 | init/src/loader.rs:2988, kernel/src/sched/scheduler.rs:4110, kernel/src/cap/space.rs:6823 |
| F-CLASS-2-7 | nit | C9 | userland_rt/src/toolcall.rs:2229-2244 |

Tally **0c/0M/2m/5n**.

### F-CLASS-2-1 (minor) — `spawn_agent`'s PT_LOAD staging loop is the unfixed sibling of the A-I1-2/F-MEM-1-7 family

- **Site**: `init/src/loader.rs` — the agent-spawn staging loop at :1157-1356.
- **Mechanism**: three holes compose. (a) `:1158` `phdr_offset = phoff + i *
  size_of::<Elf64_Phdr>()` and `:1159` `phdr_offset + size_of` are raw `u64`
  adds — a member carrying `e_phoff` near `u64::MAX` wraps `phdr_offset` to a
  small in-bounds value, so the phdr read fabricates `Elf64_Phdr` fields from
  attacker-positioned bytes. (b) `:1173` `end_page = (p_vaddr + p_memsz +
  0xFFF) & !0xFFF` is unchecked — wrap makes `end_page < start_page` and
  `(end_page - start_page) / 4096` (:1174) underflows to ~2^52 pages.
  (c) The march `retype_frame_4k_into(current_frame_slot)` + `current_frame_slot
  += 1` carries **no band bound** — the sibling driver-domain loop refuses at
  `VIRTIO_DRIVER_FRAME_END`, this one mints frame caps into every unoccupied
  CNode slot past `FRAME_ALLOC_START + agent_idx*AGENT_FRAME_STRIDE` until a
  refusal lands, then `return`s with **zero unwind** — partial install of
  minted frames + mapped child pages. The downstream safetensors/stack loops
  (:1254/:1301/:1345) then continue from the poisoned slot cursor.
- **Drift evidence**: `elf_demand_pages` (:1696) and `n_driver_domain`'s loop
  (:2925) carry the `checked_add` validator + `p_filesz <= p_memsz` + band
  bound; `agent_staged_pages` (:791) has the checked end but *skips* wrapping
  phdrs via `checked_add → continue` — undercounting demand while the staging
  loop iterates the huge count (m-I1-2 filed the preflight side only — cited).
- **Reach bound**: every `spawn_agent` caller passes initramfs-member bytes
  (`archive.find_file` ×4 at main.rs:2517/:2612/:2634/:2771) — image-authored
  input today; the door band path goes through `map_init_image_into_vspace`,
  not this loop. Escalates the day a door hands caller bytes to `spawn_agent`
  (the audit-leftover-1 honest bound applies). Severity consistent with
  m-I1-2/F-MEM-1-7.
- **Suggested closure**: port the A-I1-2 validator verbatim into this loop
  (checked `phdr_offset`, checked `end_page`, `p_filesz <= p_memsz`,
  `p_offset + p_filesz <= len`), bound `current_frame_slot` against the
  agent's frame-band end per iteration, and either unwind minted slots on
  `return` or refuse pre-loop.

### F-CLASS-2-2 (minor, latent) — IRQ dead-notification sweep quiesces an IRTE index that can be re-minted under it

- **Site**: `kernel/src/syscall/mod.rs:7543-7561` — `trigger_hardware_interrupt`'s
  dead-notification eviction.
- **Mechanism**: under `BOUND_INTERRUPTS.lock()` the sweep clears every
  `same_entry` slot, `drop(registry)` at :7555, then calls
  `crate::iommu::quiesce_msi_route(&route)` on the **captured** route —
  writing `present=0` into `slots[route.irte_index*2]`. Between the drop and
  the write, a concurrent claim teardown (`release` frees the IR band slot +
  vector — "lands at claim teardown" per the in-code contract) plus a fresh
  `msi_bind_route` can re-mint the same `irte_index` for a different live
  binding; the quiesce then clobbers that binding's IRTE → the interrupt is
  silently masked. F-IOMMU-1-16 bounded `irte_index >= entries` but not
  route *ownership* — distinct hole, same family as F-CLASS-1-1 /
  R-CLASS-REV-1-2 (validate under one hold, use after drop).
- **Reach bound**: SMP + ISR-vs-teardown interleaving only; the BSP fixture
  cannot express it — latent.
- **Suggested closure**: carry a route-generation/owner tag the quiesce
  re-checks (or fold the band free into the same hold the evict takes, so a
  re-minted index cannot coexist with the captured route).

### F-CLASS-2-3 (nit) — `is_address_in_usable_ram` checks `region.start + region.size` unchecked

- **Site**: `kernel/src/cap/space.rs:8612` (`:8599-8619`).
- **Mechanism**: `window_end` is `checked_add`'d (:8607) but the region bound
  `region.start + region.size` is a raw add on BootInfo-derived fields — a
  crafted bootinfo with `start + size` wrapping past `u64::MAX` makes the
  compare vacuous-true.
- **Reach bound**: denial-only (a wrong `true` marks RAM unusable — the
  inverse of privilege; needs a crafted boot image). Nit.

### F-CLASS-2-4 (nit) — refusal-message count literals decoupled from their constants

- **Sites**: `shell/src/main.rs:7368` and `:7884` bake `": variable table
  full (16 vars)"` while `SHELL_VARS_MAX: usize = 16` is the named const;
  `kernel/src/syscall/mod.rs:223` (and the sibling SYS_SEND arm) emits
  `": extra_words must be <= 7"` while the check is `MAX_MSG_WORDS - 1`
  (F-CLASS-1-5 named the *check*; the message literal survives).
- **Mechanism**: grow the const and the refusal text lies — the C14 edge of
  C7 (a doc claim embedded in a runtime string).
- **Suggested closure**: `format`-less kernels can't interpolate, so the
  convention elsewhere is a comment tie or a pinned literal — pin the string
  next to the const, or reword without the number.

### F-CLASS-2-5 (nit) — the door's MSI-X capability walk enforces `hops >= 32` while the shared walk caps at 48

- **Site**: `kernel/src/pci/ecam.rs:507` vs
  `capchain::MAX_STANDARD_CAP_HOPS = 48`.
- **Mechanism**: two walks over the same standard-list grammar disagree on
  the hop bound (`capchain` at 48, the door's own walk at a literal 32). A
  function whose MSI-X cap sits past hop 32 is readable by the shared census
  walk but refused by the door walk — a behavior split where F-PCI-1-2's
  intent is one authority.
- **Suggested closure**: route the door's bound through
  `capchain::MAX_STANDARD_CAP_HOPS` (or name a door-specific const).

### F-CLASS-2-6 (nit) — three same-file `:NNNN` citations are stale

- **Sites**: `init/src/loader.rs:2988` cites `:1115` ("the :1115 agent loop")
  — :1115 now holds `retype_notification(root_notif_slot)`; the cited
  member-bounds clamp lives at :1159/:789. `kernel/src/sched/scheduler.rs:
  4110` cites `:1271` ("flipped the record's committed bit") — :1271 now holds
  `source_queue.staged_migration = None`; the flip is `slot.3 = true` inside
  `mark_dying_commit_pending_exit` (:4523-4535). `kernel/src/cap/space.rs:
  6823` cites `:1701` — the liveness gate it names is at :1740.
- **Suggested closure**: cite by symbol name (the F-CLASS-1-6 convention) or
  delete the line numbers.

### F-CLASS-2-7 (nit, latent) — `stage_lines` narrows window offsets via `as u16` with no bound tie

- **Site**: `userland_rt/src/toolcall.rs:2229-2244`.
- **Mechanism**: `*o = start as u16` / `len[n] = (i - start) as u16` truncate
  only if `TOOL_WIN_MAX` ever exceeds `u16::MAX`; today `TOOL_WIN_MAX =
  D3_BULK_MAX = 4096`, but nothing compile-time ties the two.
- **Suggested closure**: a `const _: () = assert!(TOOL_WIN_MAX <= u16::MAX as
  usize)` (or `u16::try_from` + overflow flag) next to the table type.

## Verified-consistent

- **C1**: no fast/slow divergent pair added in the window; the C1 chain picks
  still hold (fastpath gen+state pins unchanged).
- **C4**: every added sentinel use is the refusal-code / `pos_head`-horizon
  idiom; no new sentinel pack.
- **C8**: the delta's wire walkers (capchain standard+extended, ECAM bound,
  `read_config_dump` Result on transient refusal — R-MM-RRC-1-3) refuse
  malformed input instead of fabricating absence — the model shape.
- **C10**: no vacuous asserts in the sampled new pin mods.
- **C11**: `None`-minting deltas are revocation semantics, not authority
  mints.
- **C16**: the SCRIPT_RO gate covers every dispatch entry, fails closed on
  unlisted heads, snapshots/restores for-loop vars on every exit, and no raw
  state write bypasses dispatch — zero escapes.
- **C15 (modulo F-CLASS-2-2)**: every other check→drop→use pair rechecks
  inside a hold or rides a gen-tagged revalidation.

## Limits

- C7 divergence scripts prove *numeric* equivalence, not intent — a literal
  agreeing with a named const is conformant-but-literal (the `(16 vars)`
  pattern is filed).
- C9's reach classification treats `frame.rX`-direct sites as closed by
  class-1's enumeration; once-removed sites were classified by review of all
  617 raw hits — arithmetic two+ hops removed from external input is sampled
  at the same depth class-1 used.
- C14's doc-claim census enumerated 1,546 numeric claims; the falsifiable
  subset (claims whose referent is a code-definable quantity) was verified
  exhaustively — bit/byte layout descriptions of fixed wire structures were
  classified conformant-by-construction.
- C15's lock-drop census covers `Mutex`-family drops visible in source; a
  `drop(t)` feeding a live guard held elsewhere is only flagged when the
  guard's own scope ends — provenance through nested closures is
  human-reviewed, not mechanically complete.
- TCG-only evidence, never hardware; the IRQ re-mint (F-CLASS-2-2) needs SMP
  to fire and is mechanism-pinned at source, same class as prior lanes.
- Standing-open citations (not re-filed): m-I1-2 (preflight side of
  F-CLASS-2-1), F-IOMMU-1-16 (quiesce index bound, not ownership), R-INIT-REV-1-1
  residual `stack_top - stack_size`, the TCB_DELETE documented residual at
  syscall/mod.rs:1482-1483, M-I1-1/R-SHELL-R3-REV-1 family.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel`

(verbatim tails in `kernel/logs/solo-integration/class_audit2.cmd.txt`)
