# REVIEW-W2_SHAREDFRAME_D1 — hostile independent review of lane `sharedframe-d1`

Date: 2026-09-28. Branch `rev/w2-sharedframe-d1` off
`feat/w2-sharedframe-d1` (head `bc0e1fab`, base `wave1/integration`
@ `a6ddd2b5`; PR #33). Review lane — findings filed, no code fixed
(pin file + this report + ledger row + sidecar only). Read-only on
production files and on the lane's own files.

Lane under review: `feat/w2-sharedframe-d1` — amendment A-D1-1
activates `CapType::SharedFrame = 12` as a GPA-scoped delegated window;
new syscalls `SYS_SHAREDFRAME_DERIVE=81`, `SYS_SHAREDFRAME_MAP=82`,
`SYS_SHAREDFRAME_UNMAP=83`; CDT ancestry/revocation, EXECUTE funnel,
reclaim arm, IPC lift (foreign-owner delivery only on REVOKE); §8
amendment artifacts; host suite 6943 green; host-model-only evidence.

Verdict: **REVISE** — `0c/0M/2m/1n` (0 critical / 0 major / 2 minor /
1 note).

Every headline claim was independently re-derived at source and the
mechanisms are real, wired, and enforced — the IPC-lift gate is a live
conditional in `deposit_ipc_caps_leg`, not a comment. Both ABI twins
carry rows 81–83 with matching dispatch arms and libveridian wrappers;
the §8 amendment is complete and the manifest rebake verifies under an
independent `tools/check-abi-freeze.sh` run. The host suite re-run
reproduces the lane's 6943/0/19 exactly. Evidence labels are honest —
host-model only, no hardware/TCG claim anywhere. What remains are two
minor door-discipline defects inside `sharedframe_derive` and one
bookkeeping asymmetry in `DestroyCspaceReport`.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W2-sharedframe-d1-1 | **minor** | `kernel/src/cap/space.rs:6948-6971` (the gmem-cap gate sequence stops at `require_valid_cdt`; no live-object check) vs `kernel/src/cap/space.rs:7052` (`sharedframe_map` *does* call `cap_names_live_object(&sf_cap)`) | **Derive accepts a stale GuestMemory cap.** `sharedframe_derive` gates the source on `lookup_slot_cap` + type + `GRANT` + `require_valid_cdt` — but never `cap_names_live_object(&gmem_cap)`. A cap whose slot was recycled under it (object freed, generation bumped, possibly a different gmem occupying the id) still passes the door: the coverage loop at :6972-6983 then consults the *new* object's `mappings` (whatever intervals it happens to commit) while `SharedFrameObject::new` at :6991-6999 binds `gmem_cap.object_gen` — the *dead* generation. The minted window is live-cap-backed but permanently inert: every `sharedframe_map` hits `slot_matches_handle(CapType::GuestMemory, gmem_handle)` at :7088 and refuses (`GmemNotFound`), while the object holds a `shared_frames` registry slot and a CDT node until the cap is deleted. Fail-closed and bounded — no privilege flows — but it mints zombie state through a door that could refuse at entry, and it is asymmetric with the map door's own stale-cap gate two hundred lines away. Repro in the host model: `gmem_derive` a cap, free+realloc the gmem (generation bump), derive a window through the stale cap — succeeds today; every map errors forever. | Add `if !self.cap_names_live_object(&gmem_cap) { return Err(…) }` beside the `require_valid_cdt` line — mirroring the map door. Expected-red pin `defect_m_w2sf1_derive_skips_live_object_gate`. |
| F-W2-sharedframe-d1-2 | **minor** | `kernel/src/cap/space.rs:6991-7002` (`alloc_sharedframe` precedes `derive_cdt_node` inside `sharedframe_derive`) | **Derive allocates the registry object before deriving the CDT edge.** The door stamps the `SharedFrameObject` at :6991 and only then calls `derive_cdt_node` at :7001. When the edge derive fails — CDT capacity, or the parent revoked inside the TOCTOU window that `derive_cdt_node` itself re-checks under the CDT lock (`cdt.is_valid_at` at :1927) — the function returns `Err` with the object already allocated and unreferenced: a bounded orphan-sweep-reclaimed leak through a failure path that did not need to exist. The derived node is not object-bound (`derive_cdt_node(parent, parent_gen)` names the parent cap's edge only), so the edge can be derived *before* the alloc with no semantic change — the codebase's own refuse-before-commit discipline (F-20-5's "refuse BEFORE committing the PTE" comment at the map door). | Reorder: derive the CDT edge before `alloc_sharedframe` (or free the stamped object on edge-derive failure). Expected-red pin `defect_m_w2sf2_derive_allocates_before_cdt_edge`. |
| F-W2-sharedframe-d1-3 | note | `kernel/src/cap/space.rs:9828-9875` (`DestroyCspaceReport` fields) + `free_sharedframe` (:11863+) | **No `shared_frames_freed` typed counter.** The report carries per-family counters for every registry family — `cnodes`, `untypeds`, `endpoints`, `notifications`, `tcbs`, `frames`, `vcpus_freed`, `vms_freed`, `gmems_freed`, `dma_domains_freed`, `iomems` — every family except SharedFrame, whose frees are visible only in `report.events` (the rank-5 tuple `events.push((CapType::SharedFrame, id, 5))`). Ordering is still observable via the event log, so this is bookkeeping completeness, not a lost free — but it is asymmetric with the two most recent families (Gmem, DmaDomain) that the lane's own sweep sits beside. | Add `shared_frames_freed: usize` to the report and bump it in `free_sharedframe`. Expected-red pin `defect_n_w2sf3_no_sharedframes_freed_counter`. |

## Axis dispositions (verified, not findings)

1. **ABI rows 81–83 — real on both twins, with real dispatch and real
   wrappers.** `kernel/src/syscall/abi.rs` and `shared/src/syscall_abi.rs`
   carry `SYS_SHAREDFRAME_DERIVE = 81`, `SYS_SHAREDFRAME_MAP = 82`,
   `SYS_SHAREDFRAME_UNMAP = 83`; `syscall/mod.rs` has three dispatch
   arms calling `sharedframe_derive`/`_map`/`_unmap` with argument
   order matching the documented columns (`syscall7` register order
   rdi,rsi,rdx,r10,r8,r9,r12 confirmed at
   `libveridian/src/syscalls.rs:38` — `gpa_base` lands r10,
   `len_pages` r9; MAP puts `page_index` in r9, `map_flags` in r10,
   consistent on both sides).
2. **`CapType::SharedFrame = 12` is genuinely activated.** Registry-
   backed via `TableId::SharedFrame`; `SHARED_FRAME_FAMILY` is exactly
   `READ|WRITE|GRANT|REVOKE` (`capability.rs:113`); `is_shared_frame`,
   `family_mask`, `registry_table`, and `cap_names_live_object` arms
   all present; `created_cap_rights` gives every derived cap `REVOKE`
   (family ∩ (authority | !{R|W|G})) | (family & REVOKE) — which is
   also why the non-owner unmap REVOKE gate is defense-in-depth rather
   than the sole guarantee.
3. **The IPC lift is enforced code, not commentary.**
   `deposit_ipc_caps_leg` (`space.rs:8494-8502`) checks
   `cap.cap_type == CapType::SharedFrame`, resolves the live owner via
   `sharedframe_owner_cspace_root`, and refuses
   `owner_root != receiver_root && !cap.has_right(CapRights::REVOKE)`
   with a typed Err — covering both deposit legs before the live-object
   check. Same-shape as the Frame family's rule
   (`owner != receiver → REVOKE required`).
4. **EXECUTE is refused at three independent layers.** The family mask
   excludes `EXECUTE`, so the `insert_cap_slot` funnel can never mint
   it; `sharedframe_map` refuses `FRAME_MAP_EXEC` outright before any
   work; and every installed PTE is `PRESENT|USER|NO_EXECUTE`
   (+`WRITABLE` only when the cap holds `WRITE` and the flag asks) —
   the unconditional NO_EXECUTE sits at the PTE, not the flags.
5. **Revocation + ancestry semantics verified.** The sf cap is a CDT
   child of the *specific* gmem cap it was derived from
   (`derive_cdt_node(gmem_cap.cdt_node, …)` at :7001) — revoking that
   cap cascades and `require_valid_cdt` blocks every door; a different
   cap to the same gmem does not (correct: the window names one
   delegation act). `is_cdt_scoped_object`,
   `object_referenced_valid`, `free_orphan`
   (`SharedFrame => self.free_sharedframe`), and the rank-5 residual
   destroy arm are wired; `teardown_rank` correctly returns `None` for
   SharedFrame (residual rank 5). The pending-reclaim queue can never
   carry a SharedFrame handle — the only enqueued pin is
   `DomainNotEligible` and `reclaim_pins` has no SharedFrame arm, so
   `free_sharedframe` rightly does not call `purge_pending_reclaim`
   (checked against `free_dma_domain`'s call).
6. **Sweep discipline mirrors `unmap_frame_translations` verbatim.**
   `sweep_shared_installs` consults `vspace_registration_state_at`
   per install — `Destroyed` → drop records; `NeverRegistered` →
   refuse; `Registered` → generation-exact `vmm_for_vspace` translate
   + phys-match + unmap, `pending_shootdown` retried, commit bounded —
   the same consult shape the frame sweep carries, over installs that
   record `(vspace_root, vspace_generation)` so a recycled root phys
   can never alias. Foreign sweeps are mapper-filtered
   (`mapper_cspace_root == caller`); frame-side records drop by exact
   tuple so another path's mapping can never be removed.
7. **GPA scoping holds at both doors.** Derive demands per-page
   committed *non-UC* coverage across the whole window (alignment,
   1..=1024 pages, `gpa_range_within_limit`); map re-resolves each
   page through the gmem's *current* interval table and demands the
   HPA be the `phys_base` of a live 4KiB `FrameObject` — 2MiB/UC/IoMem
   and stale backing all refuse. Capacity is pre-checked before the
   PTE commit (frame records + install records) with unwind on failure
   — the F-20-5 discipline the family set.
8. **§8 amendment completeness verified.** `A-D1-1-SHAREDFRAME-
   DELEGATED-WINDOW.md` is RECORDED with semantics + surface + rows +
   out-of-scope; §13 carries the `w2-sharedframe-d1` row; §2's
   `_`-arm bound is `≥84` with the 89 names/83 rows/84 members cells;
   §7 has the wire row; §10 carries the F-40-1-2 supersession note;
   the manifest holds all three consts on both twin sections, three
   arm rows with body sha256s (`DERIVE:72528598530267a8`,
   `MAP:5a45a3b21a15941d`, `UNMAP:00e8f57ce1385360`), arms 80,
   members 84, and the decision hash. `bash
   tools/check-abi-freeze.sh` re-run on this head: **PASS**.
9. **Host suite reproduced.** Independently run on this head:
   `6943 passed; 0 failed; 19 ignored` — matches the lane's claim
   byte-for-byte.
10. **Honest bounds.** The lane doc, row, and sidecar claim
    host-model-only evidence; no hardware/TCG leg is asserted
    anywhere — consistent with what was actually run.
11. **Non-findings checked and cleared.** The non-owner unmap leg
    drops WRITE vs `SYS_FRAME_UNMAP`'s unconditional WRITE door — a
    deliberate documented shape (REVOKE *is* the sweep right), not an
    oversight; `frame.rdx` returning the installed HPA matches the
    declared ABI contract; `created_cap_rights` makes the
    cross-CSpace REVOKE requirement self-satisfying for delivered
    caps, which matches ADR-0002's provisional rule; vaddr validation
    at the dispatch door is verbatim-equivalent to
    `validate_user_page_vaddr`.
12. **Lane conventions landed.** Pin file at
    `kernel/tests/r01a-host/src/r_w2_sharedframe_d1.rs` (7 tests);
    `pub mod r_w2_sharedframe_d1;` at lib.rs END; TRACK-U END row;
    sidecar carries TIMESTAMP/BASE/BRANCH/VERDICT/SCOPE/GATES; lane
    doc `docs/tracku/W2_SHAREDFRAME_D1.md` names A-D1-1, the out-of-
    scope list, and the host-model evidence bound.

## Corrective addendum — `corr/w2-sharedframe-d1`

Per-finding closure on this corrective head:

| Finding | Closure |
|---|---|
| F-W2-sharedframe-d1-1 (m) | **Closed at source.** `sharedframe_derive` now calls `cap_names_live_object(&gmem_cap)` beside `require_valid_cdt` (space.rs:6949) — a slot recycled under the source cap refuses `CapSpace("guest-memory cap is stale")` at the door instead of minting a window bound to a dead generation. Same gate shape the map door carries for the sf cap at :7053. Expected-red pin `defect_m_w2sf1_derive_skips_live_object_gate` goes green. |
| F-W2-sharedframe-d1-2 (m) | **Closed at source.** Inside `sharedframe_derive` the `derive_cdt_node` edge derive now precedes `alloc_sharedframe` (space.rs:6994-7009) — the edge names the parent cap only, so a CDT-capacity or parent-revoked-mid-window derive failure refuses before the registry object is stamped (the vcpu door's own edge-first discipline). The stranded-object path the orphan sweep had to collect is gone. Expected-red pin `defect_m_w2sf2_derive_allocates_before_cdt_edge` goes green. |
| F-W2-sharedframe-d1-3 (n) | **Closed at source.** `DestroyCspaceReport` gains typed `shared_frames_freed: usize` — field on the report, zero-init in `empty()`, bump inside `free_sharedframe` ahead of the rank-5 event push — symmetric with `gmems_freed`/`dma_domains_freed`. Expected-red pin `defect_n_w2sf3_no_sharedframes_freed_counter` goes green. |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w2_sharedframe_d1.rs` (5 tests); `pub mod r_corr_w2_sharedframe_d1;` at lib.rs END; MODS/ROWS sorted inserts; TRACK-U END row (census 453→454); sidecar `kernel/logs/solo-integration/corr-w2-sharedframe-d1.cmd.txt`; lane doc `docs/tracku/CORR_W2_SHAREDFRAME_D1.md`. Kernel diff is `kernel/src/cap/space.rs` only (+live-object gate, derive order, counter — ~20 LoC); no ABI drift (`tools/check-abi-freeze.sh` PASS).
