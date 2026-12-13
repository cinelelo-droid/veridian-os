# Lane 3 (Proc/IPC) — wave47 summary (freeze)

Branch `orch47/lane3`, base `b7e0cbf0c` (wave46 tip). Two production
commits, then this doc. Status: **TESTED only, nothing BOOTED.** All
runtime legs below are code-proven + host-pinned; none has executed in a
guest. First TCG boot remains Lane 6's.

## Commits

| Commit | What |
|---|---|
| `1914e67f6` | Pin F1 spawn headroom/refusal; roll back retype watermark on refusal |
| `329a4e1b6` | Roll back leak-on-refusal in root cspace, frame map, copy/mint/move, deposit, map-anon, stack reconfigure |

Diff vs base: 6 files, +986/−244. Production: `kernel/src/cap/space.rs`,
`kernel/src/syscall/mod.rs`, `kernel/src/syscall/helpers.rs`. Pins:
`vfs_boot_wiring_tests.rs` (+7 wave47 tests), `spawn_validation_tests.rs`
and `lane8_wave12_pins.rs` updated for the new stack-helper shape.

## Six leak-on-refusal classes fixed

The common pattern: a fallible step ran *after* an irreversible
consumption/installation, so a refusal leaked a resource with no
capability published; repeated refusals drained the pool admission
depends on.

1. **Retype watermark** (`retype_into_slot`, commit 1). The
   bootstrap-untyped watermark was consumed before registry/slot-pool
   allocation and the CDT-root-assigning insert. A refusal there leaked
   untyped bytes permanently, and an allocated registry object whose
   insert refused stayed as a dead entry aliasing the leaked range.
   Fix: snapshot watermark before consumption; on any post-retype
   refusal restore it and free the registry object
   (`free_retyped_object`: endpoint/notification/cnode/tcb/frame;
   dropping a CNode returns its slot block). Success path unchanged.
2. **Root cspace creation** (`create_root_cspace`). A mid-sequence
   refusal (pool/registry/CDT exhausted, PMM OOM) orphaned the root
   CNode, up to seven 4 MiB PMM blocks, untyped registry entries and
   CDT roots. Fix: track every allocation, full rollback (clear slots
   + revoke CDT → registry → PMM → root). Bonus: MMIO/framebuffer
   insert refusals (slots 20/21) leaked registry entries even on the
   success path — now freed immediately; reserved phys never returns
   to the PMM.
3. **Frame map, both doors** (`SYS_FRAME_MAP`,
   `SYS_VSPACE_MAP_FRAME`). The PTE was installed before metadata
   registration, and `add_mapping` silently dropped the record when
   the 4-slot table was full: a mapping invisible to unmap/teardown,
   unreclaimable. Fix: `add_mapping` returns `bool`,
   `has_free_mapping_slot()` precheck before the PTE with typed
   refusal, PTE rollback if registration still fails.
4. **Copy/mint/move/deposit.** Copy/mint leaked the derived CDT node on
   insert refusal; move discarded the removed cap if the destination
   vanished; IPC deposit leaked derived nodes on a mid-loop refusal
   (`?`). Prechecks under CAP_SPACE made these unreachable; rollback is
   now structural (revoke node, restore cap to source slot, revoke
   partial nodes).
5. **`SYS_VSPACE_MAP_ANON`.** A mid-range refusal left partial pages
   mapped with frames lacking metadata. Fix: rollback unmap+free of
   the whole partial range, free only after proven unmap (shootdown
   rule preserved).
6. **TCB_CONFIGURE reconfigure.** Provisioning overwrote the previous
   stack's live mapping at the deterministic VA; freeing the old stack
   then unmapped the *new* one and leaked its frame; a commit refusal
   after the overwrite also destroyed the previous mapping; any other
   live mapping at that VA was overwritten unchecked. Fix: read the
   previous stack before provisioning, reuse in place (zero +
   ownership kept, refusal cleanup does not free it), refuse overwrite
   of a foreign mapping, `release_provisioned_user_stack` verifies the
   unmapped phys before freeing. Provisioning extracted to
   `provision_stack_frame` in `helpers.rs`.

## Also pinned (commit 1)

- F1 spawn chain: 8 legs in order (reply retype → root retype → recv
  mint → send mint → TCB retype → create → configure → start), 7 `&&`
  joins, 8 `!= u64::MAX` checks, fail-closed to terminal Fallback;
  shell grant never runs on refusal. No init-side blind revoke (the
  chain does not track landed legs; revoking an occupied-slot refusal
  would destroy a pre-existing cap — partial objects stay inert,
  reclamation is the kernel rollback above).
- F1 headroom arithmetic over all watermark residues: worst-case spawn
  untyped delta **4223 B** (64 endpoint + 64 root + alignment + 2048
  TCB), ~0.101% of the 4 MiB bootstrap untyped; 64/65536 slot-pool,
  1 entry each in endpoint/CNode/TCB registries (256), 7 CDT nodes
  spawn+grant of 2048. Untyped admission failure therefore requires
  earlier boot legs to have consumed all but ~4 KiB — runtime state,
  not F1 cost.

## Clean dispositions (audited, no change, with evidence)

- Endpoint/notification retype variants share the now-rollback-safe
  `retype_into_slot`.
- Component consumer rolls back CSpace/VSpace/stack on every refusal.
- `SYS_TCB_START` allocates nothing.
- Intermediate page-table growth on `map_page` OOM stays linked and
  reusable by the owning VSpace.

## Evidence (exact, as run)

- Commit 1: r01a-host filtered (`wave47 wave46_spawn
  lane8_wave42_sec_revoke_cascade_chain_pin wave39_grant`): **7 passed,
  0 failed**, 2357 filtered out.
- Commit 2: r01a-host filtered (`wave47 lane8_wave12 lane8_wave25
  lane8_wave27 tcb_configure_door_validates provisioned_stack`, via
  `tools/run-r01a-host.sh`, `CARGO_BUILD_JOBS=2`, lane-local target):
  **40 passed, 0 failed**, 2328 filtered out.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`:
  rc=0, 556 pre-existing warnings.
- Full r01a suite not run — integrator gate. Shared
  `CARGO_TARGET_DIR` is unusable for the host harness (build-std
  `core` artifacts → `E0152 duplicate lang item`, plus lock
  contention); use lane-local or serial target, CWD outside the repo.

## Integrator notes

- **Watermark doc is stale:** the `UntypedMemory::watermark` doc
  ("monotonically increasing; never decreases until full revoke") no
  longer holds — it now decreases on retype refusal (class 1). Update
  the doc on integration. (Lane 8 verification ressalva.)
- **Kernel ELF will change** (cap/space + syscall changes in both
  commits); the wave46 kernel size/hash pins do not carry over.
  Init is untouched by this lane.
- `free_retyped_object` is a silent no-op for id 0 / out-of-range /
  unknown type — defensive, but would mask a future bug; ids come
  from `alloc_*`, valid by construction. (Lane 8 ressalva.)
- Watermark restore depends on `untyped_mut(source)` re-resolving —
  guaranteed under `&mut self` with no reentrancy, but if it failed
  the leak would return silently. (Lane 8 ressalva.)
- Only `retype_into_slot` got the watermark rollback; other watermark
  consumers (bootstrap/root cspace) were handled by their own
  rollback (class 2) or are outside the claim.
- **Runtime unobserved:** F1 runtime legs (untyped/pool headroom at
  the actual boot instant, refusal paths) and every rollback path
  above are code-proven + host-pinned only. Nothing here is BOOTED or
  INTERACTIVELY VALIDATED.
