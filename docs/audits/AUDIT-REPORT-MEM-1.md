# AUDIT-REPORT-MEM-1 — the tenth external audit (physical/virtual memory core: PMM, untyped lifecycle, vspace/TLB, direct map, pressure paths)

**Lane:** `audit/mem-1` off `hoplite/parion-f1e092d0`, anchors re-derived at `90e76d00`. Read-only audit lane — findings, pins, and report only; no source edits. Prior cycles landed A-I1-1, A-V1-1, F-39-2-A/B, M-I1-1/M-I2-1, F-CAP-1-1, F-D3-A-1, F-LLM-1-1/2. This cycle targets the machinery every prior cycle assumed but never audited: `kernel/src/mm/pmm.rs` (buddy core, the F-20-10 allocated-frame detector), `kernel/src/mm/vmm.rs` (page-table ops, the C2-N1 tombstone registry, `destroy_vspace`), `kernel/src/mm/mod.rs` + `address.rs` (boot map surgery, direct physical map, address wrapping), `kernel/src/cap/untyped.rs` + the `cap/space.rs` lifecycle arms (retype/free, `object = None` sweep), the frame-mapping record producers and consumers across `syscall/mod.rs`, `syscall/helpers.rs`, `mm/usercopy.rs`, and the spawn-time pressure machinery in `init/src/loader.rs` + `init/src/loader/{spawn_pool,claim_span}.rs` (the `stage_span` exact-fit and `free=0` arena bound).

**Verdict:** `findings-filed` — **1c/3M/3m/7n**. Host suite **3309 pass / 0 fail / 19 ignored** (+19 doctests; +23 `r_mem_audit1` pins). `tools/check-abi-freeze.sh` **PASS**. TCG-only environment — no hardware claims; every finding below carries a source trace or host-model reproducer; no-trigger candidates were demoted to notes per the lane rule.

## A. Surfaces table (anchors re-derived at `90e76d00`)

| surface | anchors (file:line) | verdict |
|---|---|---|
| 1. `kernel/src/mm/pmm.rs` — buddy allocator + F-20-10 detector | `BuddyAllocator` state :82-100; `init_with_reservations` :196-389 (RESERVATION_CAP=512 sorted clip :270-310, unchecked `region.start + region.size` :339, `(raw_end + PAGE_SIZE - 1)` wrap :362); `add_region` :393-436 (largest-fitting aligned order); `verify_reservations` :443-483 + `free_list_contains` :488-509 (hops bound `> free_frames + 1`); `mark_frames` :598-614 + `frames_marked_allocated` :618-624 (unchecked `addr - span_base` :602/:619); `unmanage_range` :630-652 (full-list split residual :643-647); `finalize_detector` :663-722 (seed 0xFF then clear free); `allocate_with_color` :725-776 (`order >= MAX_ORDER` refuse :730, color wrap :743, split buddies marked-free by invariant :771-774); `free` :796-840 (**all validation behind `if self.alloc_map != 0` :804** — misaligned/unmanaged→NotOwned :806, not-marked→DoubleFree :809, coalesce+push :818-834, documented order-mismatch residual :793-795); `deallocate_frame`/`deallocate_contiguous` discard `free` errors :926-953; `self_test` :960-1018 | **findings-filed** (F-MEM-1-3 detector fail-open; A-MEM-1-3 mark_frames sub guarded only by the NotOwned gate it lives behind; A-MEM-1-4 wrong-order free passes the bitmap by design; unchecked firmware-add residue) — alloc/free pairing is structurally sound and the detector is honest *while live*; the detector being optional-by-design is the defect |
| 2. `kernel/src/mm/vmm.rs` — page-table ops + vspace lifecycle | `map_page_no_flush` :418-493 (W^X panic :425-430, phys-alignment refuse :435, F-24.8a-4 mask :490, 2MiB-leaf split :462-480 — **no PDPT/1GiB-leaf arm**); `map_page` :499-525 (EDIT lock → write → acknowledged batched shootdown → rollback on timeout :509-523); `map_huge_page` :534-601 (2MiB align checks :546-551, absent-PDE fence :578); `retry_vspace_shootdown` :608-618 (F-20-4 re-drive); `unmap_page_no_flush` :622-666 (**has** the 1GiB-leaf arm :640-643 and 2MiB arm :651-654); `unmap_page` :672-687 (clear→acknowledged shootdown→propagate, never panic); `translate`/`inspect_page` checked leaf offsets :712-736/:776-821; `audit_active_tables_vs_free_list` :840-890 (S7 oracle); `CREATED_VSPACES` 128-slot registry + `DESTROYED_VSPACES` 64-entry ring :1140-1210 (`vspace_registration_state` tri-state :1197-1210, Registered checked first so a recycled-phys live record wins over its tombstone, eviction→NeverRegistered conservative); `destroy_vspace` :1299-1461 (registration + active-affinity refuse :1318-1327, CAP_SPACE→EDIT hold :1313-1314, mid-walk `Err` after committed frees :1349/:1360/:1382, `cap_owns_phys` consults on the held guard :1379/:1410, `let _ =` discarded frees :1413-1426, tombstone + registry release :1436-1446 — **never touches `FrameObject.mappings`**); `create_new_vspace` :931 | **findings-filed** (F-MEM-1-1 the stale-record chain; F-MEM-1-4 mid-walk Err partial teardown + attempted-not-completed counters; A-MEM-1-1 PDPT[0] survival; A-MEM-1-6 registry-cap deferral) — shootdown ordering (clear-then-acknowledge on unmap; write-then-acknowledge-then-rollback on map) is conformant on every audited path; the defect is that the page-table layer is invoked on lifecycle-unproven roots |
| 3. `kernel/src/mm/mod.rs` + `address.rs` — boot map + direct physical map | `init` :46-214 (early identity-map free-list access :64; direct-map 2MiB build :139+; LAPIC/IOAPIC/framebuffer entries :153-179; lower-half surgery clears PDPT[1..3] only, **PDPT[0] (0-1GiB identity map) persists** :184-195); boot-stack fallback :84-99 (`rsp >= DIRECT_MAP_OFFSET` → subtract — **fires on any higher-half %rsp incl. kernel-VMA**, reserving a ~128TiB garbage band and leaving the live stack unreserved); `calculate_total_physical` :295-317 (unchecked `region.start + region.size` :306, `max_addr + (1<<30) - 1` :315); `phys_to_virt`/`to_virt` `address.rs`:97 unchecked `phys + DIRECT_MAP_OFFSET` (52-bit-max phys wraps u64 — unreachable in-tree: phys ≤ boot map max); `VirtAddr → phys` unchecked `- DIRECT_MAP_OFFSET` :281-288; `copy_to_user_in_vspace` `usercopy.rs`:163-198 (stored-root translate → `phys + DIRECT_MAP_OFFSET` memcpy — **no leaf WRITABLE/USER check, no registration consult**) | **findings-filed** (F-MEM-1-2 no-leaf-check direct-map write; F-MEM-1-6 boot-stack fallback wrong arm; A-MEM-1-1, A-MEM-1-8 wrap-class residue) — `is_address_in_usable_ram` uses checked end (`space.rs`:7927); the direct map itself is bounded by `calculate_total_physical` on the boot path only |
| 4. Untyped lifecycle — `cap/untyped.rs` + `cap/space.rs` free arms | `retype` `untyped.rs`:161-200 (Null/`size_bits > 30` reject, `checked_mul` :178, `aligned_watermark + total_size` checked :184-189, monotone watermark :192 — never recedes, `phys_base = base + aligned_watermark` :191); `reset` :207 (**sole caller `cap/mod.rs`:174 self-test** — the F-CAP-1-9 posture); `validate_retype_request` `space.rs`:1704-1772 (`count == 1` all types, **no `Untyped` arm → nested untyped refused outright** :1770); `retype_into_slot` :1946-2138 (gen-exact handles :1956-1961, dest bound :1969 + occupied refuse :1972, `target_phys` unchecked-but-bounded add :1983-1985, `is_address_in_usable_ram` :1991, IoMem declared-device + live-claim gate :1998-2043, non-IoMem usable-RAM gate :2045); `free_untyped_object` :8755-8806 (**F-CAP-1-6 corrective landed**: PMM.free runs *before* slot clear :8782-8802 — failure retains + `untypeds_pinned` counts; `Foreign` also counted); `free_frame_object` :8813-8873 (**the sibling arm did NOT get the ordering**: `object = None` :8853 *before* `PMM.free` :8866, error discarded silently); `has_live_child_with_parent`/`ParentRef` gen-exact pinning (:9148-9159); `object = None` census — 21 sites, only the two frees above touch PMM ranges | **findings-filed** (F-MEM-1-5 frame-arm ordering residual + silent free; A-MEM-1-5 the untyped corrective verified honest) — the retype direction is conformant: nested untyped refused structurally, watermark monotone, every handle gen-exact, the remaining `object = None` sites are arena/cap-table clears that own no PMM range |
| 5. Frame-mapping record lifecycle — producer + consumers | Producer: `SYS_VSPACE_MAP_FRAME` `syscall/mod.rs`:2511-2717 — records `{vspace_root: target, user_vaddr, flags, mapper: caller_root}` :2683 — **the record names whatever vspace the caller stages into** (init → domain); map-time conformant (W^X :2592-2596, frame-phys align :2628, RAM-vs-MMIO cap-type :2631-2643, capacity pre-check :2660, own-record reuse, rollback unmap :2689). Consumers — **the six unguarded doors**: `SYS_FRAME_UNMAP` :928-1019 (owner-selects EVERY record `caller_root == owner_root` :958 or `REVOKE`-mapper :964; `new_for_process(mapping.vspace_root)` + `unmap_page` :975-976 — **no `vspace_registration_state` consult**; phys-match :994 fires *after* the PTE clear — post-damage check, no rollback); `SYS_FRAME_PROTECT` :1020-1115 (same door then `vmm.map_page(mapped_virt, frame_obj.phys_base(), page_flags)` :1095 — **writes a PTE into whatever the PMM re-issued**); `release_provisioned_user_stack` `helpers.rs`:261-289 (`new_for_process` + `unmap_page` :267-268, no consult); `SYS_TCB_CONFIGURE` :1720-1893 (`r10==0` reads stored `tcb.vspace_root` :1751 — a dead root — then auto-provision `new_for_process` + `map_page` :1809-1824; the `r10 != 0` leg decodes through `caller_has_tcb_write_cap_for_vspace` `space.rs`:7554-7583 which matches a **stale `tcb.vspace_root` left on a bound-but-dead thread**); the reply leg `syscall/mod.rs`:3258 → `write_recv_output_to_vspace` `helpers.rs`:337-366 → `copy_to_user_in_vspace` (stored root, no consult). **Conformant reference in the same tree**: `unmap_frame_translations` `space.rs`:8906-9053 consults `vspace_registration_state` per record (:8922-8944 Destroyed→drop/NeverRegistered→retain) and translate-firsts before unmap (:8975-8976) — the only consult sites are :8922, `scheduler.rs`:3620, `syscall/mod.rs`:1344 | **findings-filed** (F-MEM-1-1 critical — the C2-N1 tombstone pattern the reclaim path implements is absent at every syscall-door consumer) — `SYS_FRAME_MAP`/MAP_ANON own-vspace paths conformant; the defect is confined to stored-root doors |
| 6. Spawn-time pressure + `stage_span` machinery — `init/src/loader.rs` + `spawn_pool.rs` + `claim_span.rs` | `spawn_virtio_driver` :155-373 (**`file_pos < copy_file_end` :313 with no `elf_data.len()` bound → OOB read past the blob end lands in spawned pages**; `current_frame_slot` :278/:337 unbounded vs the comment-only 2820..3092 window; `(p_vaddr + p_memsz + 0xFFF) & !0xFFF` :293 unchecked wrap → bounded-spin until radix refusal); `spawn_agent` :811-1266 conformant (idx-bound :820, `agent_frame_budget` preflight :776-809, blob bound :1124); `elf_load_pages` a-i1-corr validator :1602-1639; `DRIVER_DOMAINS` + `spawn_driver_domain` :2660-3142 conformant (`stage_demand = elf_pages + 5` preflight :2679-2680 through `stage_demand_fits` **before any mint**, in-loop `stage >= spec.stage_span.limit` fences :2825/:2880/:3018, validated phdr + blob belt :2849, `spawn_unwind` rollback on every arm; `vmm_smoke` `stage_span {base: 3888, limit: 3947}` :1814-1817); `spawn_pool.rs` conformant (`SPAWN_POOL_BASE=3760`, `MAX_SPAWNED_PROGRAMS=4`, `PROGRAM_BAND_STRIDE=32`, `SPAWN_POOL_LIMIT=3888`, typed `PoolRefusal::Exhausted`, honest-bound doctrine); `claim_span.rs` `stage_demand_fits` :186-190 (`base.checked_add(demand) → end <= limit` — sound under ELF growth because demand is recomputed per ELF, not frozen); `provision_zeroed_region` :421-527 (huge-mint floor sim, PROVISION_STORE cursor, `cnode_revoke` typed refusal on exhaustion); `AGENT_MEM_NEXT_SRC` dead-source cursor :382-395 | **findings-filed** (F-MEM-1-7 the virtio spawn's unbounded staging reads) — the `3888..3947` exact-fit is SAFE: the span check is `checked_add` + `<= limit` against a per-ELF-recomputed demand, refused *before* minting, and the headroom above the radix top is real slack; the standing `free=0` arena bound surfaces as typed refusal everywhere surveyed (`PoolRefusal::Exhausted`, `cnode_revoke`, CDT `None`) — never a wedge, never silent reuse |
| 7. CDT arena + OOM-vs-deadlock | `kernel/src/cap/cdt.rs` — `alloc_node` exhaustion → `None` + `"[CDT] node arena exhausted used={}/{}"` :285-290 (typed refusal, never wedge); `NODE_GEN_RETIRED` retire-not-wrap :298-311; bounded worklists `[u32; MAX_CDT_NODES]` :175/:179; `MAX_CDT_NODES=2048` the G10-measured honest bound; DMA `dma_ref_count` retain/release contract holds (39.2-corr verified — every `PMM.free` against a DMA-recorded range rides inside the CAP_SPACE→VIRTIO_DEVICES hold that mutates the SLPT record, `syscall/mod.rs`:4833-4888) | **CONFORMANT** — arena exhaustion is typed + counted everywhere it can fire; OOM never deadlocks a held lock (frees release before error return); the dma retention contract was re-verified at every unmap site |

## B. Surface dispositions

| # | surface | disposition |
|---|---|---|
| 1 | PMM buddy + detector | findings-filed — F-MEM-1-3 (detector fail-open), A-MEM-1-3, A-MEM-1-4 |
| 2 | vmm/page tables + lifecycle | findings-filed — F-MEM-1-1 (root cause lives here: records outlive their vspace with only the reclaim path scrubbing them), F-MEM-1-4, A-MEM-1-1, A-MEM-1-6 |
| 3 | boot map + direct map + usercopy | findings-filed — F-MEM-1-2, F-MEM-1-6, A-MEM-1-1, A-MEM-1-8 |
| 4 | untyped lifecycle | findings-filed — F-MEM-1-5, A-MEM-1-5 (corrective verified) |
| 5 | frame-mapping doors | findings-filed — F-MEM-1-1 (the consumer-side reach) |
| 6 | spawn pressure machinery | findings-filed — F-MEM-1-7; stage_span/free=0/arena questions resolved conformant |
| 7 | CDT arena + DMA holds | CONFORMANT |

## Findings

#### F-MEM-1-1 (critical) — frame-mapping records outlive their vspace; five syscall doors walk/write recycled page-table phys on a stored `vspace_root`

**surface:** `syscall/mod.rs` SYS_FRAME_UNMAP :928-1019, SYS_FRAME_PROTECT :1020-1115, SYS_TCB_CONFIGURE :1720-1893; `syscall/helpers.rs` `release_provisioned_user_stack` :261-289, `write_recv_output_to_vspace` :337-366; `mm/usercopy.rs` `copy_to_user_in_vspace` :163-198; root cause `vmm.rs` `destroy_vspace` :1299-1461 + producer `SYS_VSPACE_MAP_FRAME` :2683.

**stream:** lifecycle/authority — a `FrameObject.mappings` record names `{vspace_root, user_vaddr, flags, mapper}` at map time and is never invalidated by the vspace's death.

**reach:** TCG-modelled end-to-end; no on-metal leg (named gap). In-tree reach: init stages domain pages via `SYS_VSPACE_MAP_FRAME` (record stores the *domain's* root with `mapper = init`); the domain exits → `SYS_TCB_DELETE`'s last-binder arm (:1343-1364) or teardown calls `destroy_vspace` — table + leaf frames freed to the PMM, `DESTROYED_VSPACES` tombstoned, registry entry released — **but no write ever touches the frame's `mappings[]`**. The records persist verbatim. init then calls `SYS_FRAME_UNMAP` on a frame it still owns: the owner arm `caller_root == owner_root` (:958) selects *every* record including the dead-vspace one, builds `PageTableManager::new_for_process(mapping.vspace_root)` (:975) — a walk rooted at phys the PMM may already have re-issued — and `unmap_page` clears a PTE in that recycled frame. The phys-match check (:994) runs *after* the clear: the damage precedes the validation, and the record is dropped either way (:997). `SYS_FRAME_PROTECT` is strictly worse: it walks the same dead root then calls `vmm.map_page(mapped_virt, frame_obj.phys_base(), page_flags)` (:1095) — a forged-PTE *install*, not just a clear: attacker phys + attacker flags written into a victim's recycled page table → cross-domain r/w/x mapping injection. `SYS_TCB_CONFIGURE` auto-provision (:1809-1824) maps a new stack into the dead root; `release_provisioned_user_stack` (:267) unmaps a stack VA through it; the reply leg's `copy_to_user_in_vspace` writes the `RecvOutput` blob through it (F-MEM-1-2). The decode helper is complicit: `caller_has_tcb_write_cap_for_vspace` (:7565-7583) matches a stale `tcb.vspace_root` on a bound-but-dead thread, so even the `r10`-decoded path passes on a dead root. The C2-N1 conformant pattern exists in-tree — `unmap_frame_translations` consults `vspace_registration_state` and drops/retains per tri-state before any walk (:8922-8944) — exactly three consult sites exist in the whole tree (:8922, `scheduler.rs`:3620, `syscall/mod.rs`:1344).

**bound analysis:** bounded per invocation by one PTE clear/write per record (≤4 records per frame, `MAX_MAPPINGS`); the recycled-table content is whatever the PMM re-issued — a zeroed new page table (PTE clear harmless-ish: writes a zero where a zero stands) or a live victim table (clears a victim PTE → translation disappears; the PROTECT arm *installs* a victim PTE pointing at attacker phys → full r/w/x injection). On TCG the PMM re-issues freed frames promptly (spawn churn), so the stale root lands on a victim table within reach of ordinary domain lifecycle.

**severity + trigger sketch:** **critical** — a routine init-side `frame_unmap`/`frame_protect` on a frame once staged into a since-destroyed domain writes into whatever PMM re-issued; PROTECT escalates a clear into a forged-PTE install, an arbitrary-phys victim mapping — capability-grade isolation break. Trigger: spawn domain → `SYS_VSPACE_MAP_FRAME` a frame into it → domain exits → PMM reallocates the PML4 phys → init `SYS_FRAME_UNMAP`/`SYS_FRAME_PROTECT` on the same frame cap.

**owner suggestion:** consult `vspace_registration_state` per record at every stored-root door (Destroyed → drop the record and skip the walk; NeverRegistered → retain, fail-closed) — the `unmap_frame_translations` tri-state is the reference; translate-first before unmap at the UNMAP door (the C2-N2 :8975 pattern); `SYS_FRAME_PROTECT` must refuse non-Registered roots outright; a `destroy_vspace` sweep that drops records naming the dying root (or a generation-salted `vspace_root` handle) removes the persistence window at the source.

Audit lane does not fix.

#### F-MEM-1-2 (major) — `copy_to_user_in_vspace` writes via the direct map with no leaf WRITABLE/USER check and no registration consult

**surface:** `mm/usercopy.rs` `copy_to_user_in_vspace` :163-198; caller `write_recv_output_to_vspace` `helpers.rs`:337-366; door `SYS_REPLY_RECV` reply leg `syscall/mod.rs`:3258.

**stream:** authority — the kernel writes `phys + DIRECT_MAP_OFFSET` for whatever the stored root's tables translate the user ptr to; the PTE's own WRITABLE/USER bits are never consulted — the write bypasses the vspace's permission semantics entirely.

**reach:** on a *live* vspace (no staleness required): a receiver that mapped a page read-only still gets `RecvOutput` written into it — the kernel's RO-bypass is by construction. Chained with F-MEM-1-1 (stale root), the same write lands at an attacker-influenced phys in a recycled domain — a controlled 88-byte-ish `RecvOutput` write to arbitrary physical memory.

**bound analysis:** bounded by `RecvOutput` size per call; replayable per reply leg.

**severity + trigger sketch:** **major** — the stale-root arm is covered by F-MEM-1-1's bound; the RO-bypass stands alone on live vspaces (a receiver's read-only receive buffer is written — page-protection semantics are advisory against the kernel reply path).

**owner suggestion:** translate-then-check — require the leaf's WRITABLE (and USER) bits before the direct-map write; consult registration state; refuse with a typed error on either.

Audit lane does not fix.

#### F-MEM-1-3 (major) — the F-20-10 double-free detector is optional: `free()`'s entire validation sits behind `if self.alloc_map != 0`

**surface:** `mm/pmm.rs` `free` :796-840 (`if self.alloc_map != 0` :804 gates NotOwned :806 + DoubleFree :809 checks); `detector_disabled` setters :406-407 (managed-list overflow), :680-683 (span too large), :685-688 (bitmap carve failure), `!self.initialized` arm :663-670; `mark_frames` unchecked `addr - self.span_base` :602.

**stream:** fail-closed-ness — the only structural checks on `free()` are conditional on a bitmap that may never exist.

**reach:** `finalize_detector` returns silently when `!initialized`, `detector_disabled`, `managed_count == 0`, `alloc_map != 0`, or `span_end <= span_base` (:663-670); overflow/span/carve failures log once and leave `free()` unguarded (:682, :687). With the detector off, `free()` accepts *any* aligned-or-not `(phys, order)`: a double-free pushes the block onto a free list twice → the next `allocate` hands the same block to two owners → aliasing/corruption; a free of an unowned phys inserts a foreign block. In-tree double-free candidates exist whenever the stale-root machinery fires (a leaf freed by `destroy_vspace`, then freed again by a stale-door path) or when mid-walk `Err` partial teardown (F-MEM-1-4) is retried.

**bound analysis:** silent — no counter, no flag consulted by `free()` itself; `detector_disabled` is a one-way latch nothing reads.

**severity + trigger sketch:** **major** — the detector is the *only* thing standing between a bookkeeping error and free-list corruption, and its absence is silent; under F-MEM-1-1/F-MEM-1-4 conditions (stale/partial frees) a detector-off system takes silent free-list corruption instead of a typed `DoubleFree` refusal.

**owner suggestion:** fail-closed fallback — when the bitmap can't run, keep a structural gate (e.g. `range_managed` alone, or `free_list_contains` at diagnostic cost) rather than dropping all checks; surface `detector_disabled` in `print_stats`/health output so a silent-disable is observable.

Audit lane does not fix.

#### F-MEM-1-4 (major) — `destroy_vspace` mid-walk `Err` returns after committed frees, no tombstone; retry re-walks freed frames

**surface:** `vmm.rs` `destroy_vspace` :1299-1461 — mid-walk `Err` exits :1349 ("huge leaf in user half (unsupported)" at PML4), :1360 (same at PDPT), :1382 — positioned *after* leaf/table `pmm.lock().free` calls have already run (:1413-1426 region per iteration), *before* the tombstone write :1436; `let _ =` discards every `free` result so the report counts attempts, not outcomes.

**stream:** teardown atomicity — partial teardown leaves the vspace Registered with a subset of frames already returned.

**reach:** a re-invoked `destroy_vspace` on the same root (registration still `Registered` — the tombstone was never written) re-walks the hierarchy: table frames already freed may have been re-issued by the PMM → the walk interprets a victim frame as a page table → frees victim frames wholesale / double-frees earlier leaves → `DoubleFree` caught only *if* the detector is live (F-MEM-1-3 compounds). Dormant trigger in-tree: no door installs a PML4/PDPT leaf (the only mid-walk `Err` arms), so the trap arms on a stale-root-forged leaf (F-MEM-1-1) or a future map arm.

**bound analysis:** bounded per retry by the hierarchy's entry count (512³ walks with early exits); each retry's frees are PMM-gated when the detector is live.

**severity + trigger sketch:** **major** — teardown is non-atomic with observable half-freed state: the report's `leaf_frames`/`table_frames` counters are *attempted* frees (`let _ =`), so even the accounting is dishonest on a partial failure.

**owner suggestion:** tombstone first (or stage the walk's free list and commit it last); honor `free()` errors into the report; on mid-walk `Err`, still write the tombstone so a retry cannot re-walk a half-reclaimed tree.

Audit lane does not fix.

#### F-MEM-1-5 (minor) — `free_frame_object` keeps the pre-corrective ordering: `object = None` before `PMM.free`, error silently discarded

**surface:** `cap/space.rs` `free_frame_object` :8813-8873 — `self.frames[slot_idx].object = None` :8853 precedes the `ParentRef::None` arm's `PMM.lock().free(phys, order)` :8866; the sibling `free_untyped_object` got the F-CAP-1-6 ordering (free-before-clear :8782-8802, failure retains + `untypeds_pinned` counts).

**stream:** lifecycle ordering — the documented corrective ("the PMM free runs before the slot clears — a failed free retains the object instead of losing the range record") was applied to untypeds only.

**reach:** a `PMM.free` failure on a `ParentRef::None` frame (NotOwned/DoubleFree — the same classes F-MEM-1-3's disabled-detector path would otherwise refuse) loses the range record silently: the object is gone, `report.phys_bytes_freed` not credited, no `retained`-style counter — a bounded invisible leak, dishonest conservation.

**bound analysis:** bounded per frame; silent — nothing counts the loss.

**severity + trigger sketch:** **minor** — the corrective's rationale covers this arm too; the trigger is a `free()` error on a pmm-backed frame (detector-flagged or provenance mismatch).

**owner suggestion:** apply the same free-before-clear ordering here; count a failed free as a retained/pinned entry in the report.

Audit lane does not fix.

#### F-MEM-1-6 (minor) — boot-stack fallback phys derivation treats every higher-half %rsp as a direct-map address

**surface:** `mm/mod.rs` :84-99 — `if rsp >= DIRECT_MAP_OFFSET { rsp - DIRECT_MAP_OFFSET } else { rsp }` — `DIRECT_MAP_OFFSET = 0xFFFF_8000_0000_0000` covers the *whole* higher half: a kernel-VMA stack (`0xFFFF_FFFF_8000_0000+`) satisfies the check and subtracts to ≈`0x7FFF_8000_0000` (~128TiB) — a garbage phys band is "reserved" while the live boot stack's real frames stay unreserved.

**stream:** reservation integrity — the fallback fires only when the bootloader stack handoff is absent/zero.

**reach:** boot-time only, fallback arm only; on the TCG/limine flow the handoff is present so the arm is latent. If it ever fired under a kernel-VMA %rsp, the PMM could hand the *live* stack's frames to the next allocators → silent corruption.

**bound analysis:** the reserved band is ±[rsp−16MiB, rsp+4MiB) around the *derived* phys — a wrong derivation reserves a wrong band deterministically.

**severity + trigger sketch:** **minor** — latent-by-contract (the firmware handoff covers the in-tree path); the check arm should distinguish direct-map from kernel-VMA before subtracting.

**owner suggestion:** subtract `DIRECT_MAP_OFFSET` only for `rsp < KERNEL_VMA` higher-half addresses, or read the stack's phys from the active page tables.

Audit lane does not fix.

#### F-MEM-1-7 (minor) — `spawn_virtio_driver` stages ELF pages by `file_pos < copy_file_end` with no `elf_data.len()` bound; frame slots unbounded past the declared window

**surface:** `init/src/loader.rs` `spawn_virtio_driver` :155-373 — the blob-copy loop bounds `file_pos < copy_file_end` :313 without the `file_pos < elf_data.len()` clamp the newer spawn paths carry (:2849, :1602-1639); `current_frame_slot` consumption :278/:337 has no bound against the comment-only 2820..3092 staging window; `(p_vaddr + p_memsz + 0xFFF) & !0xFFF` :293 wraps unchecked (bounded-spin until radix refusal, not corruption).

**stream:** staging integrity — a crafted/oversized virtio ELF in initramfs reads past the blob end and leaks trailing bytes into spawned pages; unbounded frame-slot consumption overruns the declared window into sibling bands.

**reach:** init is quasi-trusted and the ELF ships in initramfs (build-time controlled) — reach requires a hand-edited or wrong-size virtio ELF; the class is identical to the OOB-read arms the newer paths were corrected for.

**bound analysis:** per-segment reads bounded by `copy_file_end`; page leak bounded by segment tail size.

**severity + trigger sketch:** **minor** — in-tree ELF is build-controlled; the missing bound is a parity gap with the corrected sibling paths.

**owner suggestion:** add the `file_pos < elf_data.len()` clamp + a `current_frame_slot < window_end` fence; apply the checked-end phdr pattern from `elf_load_pages`.

Audit lane does not fix.

#### A-MEM-1-1 (note) — the 0-1GiB lower-half identity map survives boot surgery

`mm/mod.rs` :184-195 — "clean up the bootloader's lower-half identity mapping" clears PDPT entries 1,2,3 only; PDPT[0] (0-1GiB) stays mapped. Entries are supervisor — no user reach — but a kernel near-NULL dereference reads real physical memory instead of faulting, removing the fault-trip that catches wild pointers. Bounded (early-boot legacy retention), note.

#### A-MEM-1-2 (note) — `PhysAddr::new` masks silently to 52 bits

`address.rs` :35-37 — construction-side truncation is caller discipline; every audited reach site (retype `target_phys`, IoMem, PTE decode) validates before constructing — conformant-residue, noted as the F-LLM-1-1 landmine class.

#### A-MEM-1-3 (note) — `mark_frames`/`frames_marked_allocated` compute `addr - span_base` unchecked

`pmm.rs` :602, :619 — underflow→OOB bitmap write is unreachable only because `free()`'s `range_managed` gate (:806) runs first *and* the functions early-return when `alloc_map == 0` (:599). The guard ordering is load-bearing and invisible — a future caller path that reaches `mark_frames` unmanaged corrupts the bitmap silently. Note; F-MEM-1-3 covers the gate-off case.

#### A-MEM-1-4 (note) — a wrong-order `free()` passes the detector

`pmm.rs` :793-795 — documented residual: the bitmap tracks allocation, not order — `free(addr, wrong_order)` succeeds, pushing a coalesced block covering frames still allocated to others → double-issue. In-tree callers carry consistent orders (`pmm_order` recorded, teardown frees order-0) — contract-not-bug today.

#### A-MEM-1-5 (note) — `untypeds_pinned` is honest post-corrective

`space.rs` :8776/:8794/:8799 — `Foreign` untypeds and `PmmOwned` free-failures both count; the object is retained on a PmmOwned free failure (fail-closed). The counter is a retention count, not a loss — the corrective verified.

#### A-MEM-1-6 (note) — the 128-slot `CREATED_VSPACES` registry overflows to `NeverRegistered` by design

`vmm.rs` :1160-1163 — registry-full at create leaves a root unregistered; every consult (`unmap_frame_translations`, `delete_thread` stack arm, `TCB_DELETE` last-binder) defers-and-retains on `NeverRegistered` — a bounded-leak, fail-closed posture. The five doors of F-MEM-1-1 don't participate in the posture at all.

#### A-MEM-1-7 (note) — the `TCB_DELETE` last-binder scan→destroy is non-atomic by documentation

`syscall/mod.rs` :1339-1342 — a TCB bound into the scanned vspace between the sweep and `destroy_vspace` leaves a dangling bound reference the sweepers tolerate; the scan consults `vspace_registration_state == Registered` (:1343-1345) — the third in-tree consult — making it the only door that does; documented residual, note.

## C. Coverage matrix (surface × hunt-axis)

| surface | double-free / UAF | stale root / stale record | unbounded arithmetic | fail-closed-ness | ordering vs authority |
|---|---|---|---|---|---|
| PMM buddy | DoubleFree detector when live; **detector-off frees unchecked (F-MEM-1-3)**; wrong-order residual (A-MEM-1-4) | managed-segment oracle; `mark_frames` sub guarded by gate ordering (A-MEM-1-3) | firmware `start+size`/`raw_end+PAGE` wraps → skip, fail-closed-ish | detector disabled silently; reservation overflow `assert` bounded ≤512 | alloc/free pairing symmetric; coalesce honest |
| vspace ops | leaf/tables freed once per walk — mid-walk Err leaves half-freed registered root (F-MEM-1-4) | **records outlive vspace (F-MEM-1-1)**; registry 128-cap → NeverRegistered defer (A-MEM-1-6) | checked leaf-offset adds in translate/inspect; `pml4_idx` bounded by address decode | shootdown fail-closed + rollback/pending-re-drive; destroy refuses active-affinity | CAP_SPACE→EDIT→PMM hold order consistent; `cap_owns_phys` on held guard |
| direct map + usercopy | — | **stored-root copy, no consult (F-MEM-1-1/1-2)** | `phys+OFFSET` wraps at 2^52 (unreachable); `calculate_total_physical` firmware adds unchecked | PDPT[0] identity survives (A-MEM-1-1); boot-stack fallback wrong-arm (F-MEM-1-6) | kernel-half never USER; direct-map write skips leaf flags (F-MEM-1-2) |
| untyped lifecycle | free-before-clear on untyped (corrective verified); **frame arm still clears first (F-MEM-1-5)** | ParentRef gen-exact pin; `has_live_child_with_parent` | watermark monotone + checked_mul/add; `size_bits ≤ 30`; nested untyped refused | reset self-test-only; free failure retains+counts (untyped) | retype gen-exact handles; dest empty; IoMem claim-live gate |
| mapping-record doors | stale-root unmap clears victim PTE (F-MEM-1-1) | **five doors never consult registration** | selected[4] == MAX_MAPPINGS — bounded exact | phys-match after clear (post-damage); PROTECT installs forged PTE | owner/`REVOKE`-mapper selection correct; decode passes stale bound-TCB root |
| spawn pressure | rollback covers every arm; `free=0` → typed refusal | stage windows fenced in-loop | `stage_demand_fits` checked_add; spawn_virtio_driver file_pos unbounded (F-MEM-1-7) | `PoolRefusal::Exhausted`/`cnode_revoke`/CDT `None` — typed, counted, never wedge | spawn_unwind ordered; stage before mint |

## E. Findings summary

| finding | sev | one-line |
|---|---|---|
| F-MEM-1-1 | critical | frame-mapping records outlive their vspace; five stored-root doors walk/write recycled table phys — UNMAP clears victim PTEs post-check, PROTECT installs forged PTEs |
| F-MEM-1-2 | major | `copy_to_user_in_vspace` direct-map write skips leaf W/USER flags + registration — RO-bypass on live vspaces, arbitrary-phys write on stale roots |
| F-MEM-1-3 | major | F-20-10 detector optional: `free()`'s only checks sit behind `alloc_map != 0`; silent-disable → unchecked frees corrupt free lists |
| F-MEM-1-4 | major | `destroy_vspace` mid-walk `Err` after committed frees, no tombstone → retry re-walks freed frames; report counts attempted frees |
| F-MEM-1-5 | minor | `free_frame_object` clears `object` before `PMM.free` and discards the error (F-CAP-1-6 corrective applied to untypeds only) |
| F-MEM-1-6 | minor | boot-stack fallback subtracts `DIRECT_MAP_OFFSET` from any higher-half %rsp → ~128TiB garbage reservation, live stack unreserved |
| F-MEM-1-7 | minor | `spawn_virtio_driver` staging lacks `elf_data.len()` bound (OOB blob read → spawned pages) + unbounded frame slots + unchecked phdr wrap |
| A-MEM-1-1..7 | notes | PDPT[0] identity persistence; `PhysAddr::new` 52-bit mask; `mark_frames` guarded subtraction; wrong-order free residual; `untypeds_pinned` verified honest; registry-cap deferral; documented TCB_DELETE non-atomicity |

## F. Context register (carries / latent / recorded-not-bugged)

- **Carried (from prior cycles, re-verified):** the F-CAP-1-6 ordering rule — verified landed on `free_untyped_object` (:8782-8802), *not* on `free_frame_object` (F-MEM-1-5); F-20-4 shootdown-pending re-drive live (:8945-8966); F-20-5 mapping-capacity pre-check (:2660); F-20-9 timed-out map shootdown rollback (:509-523); F-22-13 anon-map checked end + zero-before-map + rollback (:4449-4538); F-24.8a-4 phys low-bits refuse (:435); F-39-2-A SLPT/hold contract verified at every DMA unmap site (:4833-4888); C2-N1/C2-N2 tombstone + translate-first pattern verified live at all three existing consult sites.
- **Latent:** F-MEM-1-6 (handoff-present on the TCG flow); A-MEM-1-2 wrap sites (phys ≤ map max); A-MEM-1-4 (in-tree callers consistent).
- **Recorded-not-bugged:** A-MEM-1-6 registry-cap deferral; A-MEM-1-7 documented non-atomicity; `reset()` self-test gating (F-CAP-1-9 posture); the `3888..3947` exact-fit and `free=0` arena bound — both verified conformant per the §6 survey.

## G. Gaps

- **On-metal fires:** every finding is TCG-modelled/source-traced; no hardware leg exists (lane convention — on-metal fire is a named bound, not a refutation).
- **`sys_frame_unmap` on a live-but-wrong-vaddr record:** the record's vaddr is authoritative at install; a window-slot mutation class outside the audited doors is unenumerated — bounded by `MAX_MAPPINGS=4` + install-time record checks.
- **IOMMU EPT/NPT invalidation (G-19-2b):** hardware-gated, out of software scope — recorded.

## H. Recommendations (for the architect — audit lane does not fix)

1. **F-MEM-1-1 corrective class:** consult `vspace_registration_state` at every stored-root door before `new_for_process` (drop on Destroyed, refuse/retain on NeverRegistered); translate-first at UNMAP; refuse non-Registered at PROTECT; scrub or generation-salt the records at `destroy_vspace`. The `unmap_frame_translations` implementation is the in-tree reference.
2. **F-MEM-1-3:** keep a structural gate when the detector is off (managed-range check at minimum); make `detector_disabled` observable.
3. **F-MEM-1-4:** tombstone-before-free or staged-commit teardown; count `free()` results honestly in the report.
4. **F-MEM-1-5:** apply the F-CAP-1-6 ordering to `free_frame_object`; count the failure.
5. **F-MEM-1-2:** leaf-flag check + registration consult before the direct-map write.
6. **F-MEM-1-6/1-7:** bound the fallback arm (direct-map-only range check / page-table-derived phys) and clamp `spawn_virtio_driver`'s staging loop like its siblings.

## I. Verdict command summary

`findings-filed` — 1c/3M/3m/7n across 7 surfaces. Host pins: `kernel/tests/r01a-host/src/r_mem_audit1.rs`. Ledger row: `TRACK-U-NATIVE-USERLAND.md` `## U-ledger` END (the prompt's `ARCH-DECISION-ROADMAP.md` does not exist — the U-ledger is the convention the last four audit lanes used; divergence recorded in the sidecar). Tally: `docs/audits/README.md` `findings-filed` 8 → 9 + `| 9 |` row. Sidecar: `kernel/logs/solo-integration/audit-mem-1.cmd.txt`. Gates: host suite + `tools/check-abi-freeze.sh`.
