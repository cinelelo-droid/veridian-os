# REV-VIRT-1 — review of a-virt-corr (audit-virt-1 corrective)

Lane: **virt-rev-1** — adversarial + fidelity review of merged
**a-virt-corr** (`corr/virt-1`, corrective `5b652566`, merge
`f8569b7a`, reviewed at merge HEAD `f8569b7a`) against
`docs/audits/AUDIT-REPORT-VIRT-1.md`. Review lane: findings are
reported, never fixed — the only edits are this lane's own
`r_virt_rev1` pins, this report, one `## U-ledger` row, and the
sidecar. Branch `review/virt-1`; base `hoplite/parion-f1e092d0` @
`f8569b7a`.

Verdict: **REVISE** — 0 critical / 1 major / 4 minor / 3 notes
(compact `0c/1M/4m/3n`).

## Door census (post-enable failure-arm + MMIO bound enumerations)

Every failure arm after the `queue_enable` write in
`SYS_VIRTIO_SETUP_QUEUE` (`f8569b7a`):

| arm | site | `queue_enable=0` unwind |
|-----|------|-------------------------|
| `setup_queue` `Err` (bound-check or partial program) | `syscall/mod.rs:4747-4757` | yes — `write_bar16(+28, 0)` |
| notify cap `bar != common.bar` or `off + 2 > bar_len` | `syscall/mod.rs:4765-4778` | yes — `write_bar16(+28, 0)` |
| `compute_notify_offset` `Err` (missing cap/multiplier, overflow) | `syscall/mod.rs:4780-4792` | yes — `write_bar16(+28, 0)` |
| `mark_queue_armed_indexed` `Err` (record stamp failure) | `setup_queue_epilogue` `syscall/mod.rs:6165-6180` | yes — `write_bar16(+28, 0)` via `with_entry` re-read |

**No post-enable failure arm survives without the unwind.** The
pre-enable failures (cap type, table bounds, inactive entry, missing
domain, verify refusals) correctly return without touching the device.

Every MMIO door against `bar_phys` — `checked_mmio_addr` census:

| accessor | site | bound |
|----------|------|-------|
| `read_bar8` / `write_bar8` | `transport.rs:273` / `:280` | `bar_len` |
| `read_bar16` / `write_bar16` | `transport.rs:288` / `:295` | `bar_len` |
| `read_bar32` / `write_bar32` | `transport.rs:303` / `:310` | `bar_len` |
| `notify_queue` doorbell | `transport.rs:401` | `bar_len` |

All MMIO traffic routes through these; `checked_mmio_addr`
(`transport.rs:71-88`) is the only volatile-address producer — no raw
`read_volatile`/`write_volatile` outside a checked site exists in the
virtio surface. ECAM config-space reads (`boot_selftest.rs`) are a
different surface (bounded by the config dump slice, not the BAR
grant) — correctly out of scope.

Lock-hold census (for F-VIRT-REV-1-1):

| path | hold sequence |
|------|---------------|
| `SYS_VIRTIO_DMA_UNMAP` `syscall/mod.rs:5095-5125` | CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER (documented order) |
| `drain_held_binding` `iommu/mod.rs:2226-2234` (claim-release arm, `cap/space.rs:5326`) | CAP_SPACE (caller's) → SMOKE_MANAGER → VIRTIO_DEVICES (`armed_notify_for_bdf` `:1291` → `handoff.rs:445`; `disarm_queue_for_bdf` `:1327` → `:475`; `held_binding_queue_armed` `:1148` → `with_entry` `:426`) |
| `SYS_VIRTIO_SETUP_QUEUE` `syscall/mod.rs:4679-4720` | VIRTIO_DEVICES → SMOKE_MANAGER — **no CAP_SPACE umbrella** |

Pre-corrective the verification ran in the epilogue after
`drop(table)` — sequential holds, never nested, so every
VIRTIO→SMOKE nesting was CAP_SPACE-serialized against the drain's
own CAP_SPACE hold. The corrective moved the verify inside the table
hold — the first ungated VIRTIO→SMOKE edge.

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| F-VIRT-REV-1-1 | **major** | `kernel/src/syscall/mod.rs:4679` (`let table = VIRTIO_DEVICES.lock()` held through `:4706` `verify_domain_translation` and `:4715-4720` the per-IOVA `verify_iova_translation` loop — both `SMOKE_MANAGER.lock()` at `iommu/mod.rs:2260`/`:2319` — until `drop(table)` `:4794`); cross-edge `iommu/mod.rs:2226-2234` `drain_held_binding` (`SMOKE_MANAGER.lock()` around the whole drain) calling `held_binding_queue_armed` `:1148` → `with_entry` `handoff.rs:426` (`VIRTIO_DEVICES.lock()`), `armed_notify_for_bdf` `:1291` → `:445`, `disarm_queue_for_bdf` `:1327` → `:475` | **New ABBA deadlock cycle: SETUP_QUEUE now nests SMOKE_MANAGER inside a bare VIRTIO_DEVICES hold, while the claim-release drain nests VIRTIO_DEVICES inside SMOKE_MANAGER — and nothing serializes them.** CPU-A runs `SYS_VIRTIO_SETUP_QUEUE` (driver-side cap) holding `table` at :4679, blocks in `verify_domain_translation` on SMOKE_MANAGER; CPU-B runs `drain_held_binding` (vmm claim teardown → `cap/space.rs:5326` under its CAP_SPACE hold) holding SMOKE_MANAGER, blocks in `held_binding_queue_armed`/`armed_notify_for_bdf`/`disarm_queue_for_bdf` on VIRTIO_DEVICES. `spin::Mutex` is not IRQ/preemption-safe — on SMP this is a true deadlock; on UP it degenerates to an alternating-spin livelock where the scheduler can preempt a spinning holder but neither thread ever progresses (or a hard hang where preemption does not interrupt the spin). Pre-corrective the only nested VIRTIO→SMOKE acquisitions ran under CAP_SPACE (DMA_UNMAP :5095-5125), which also serializes the drain — the umbrella cancelled the cycle. The corrective's otherwise-correct ordering fix moved the verify inside `table` with no umbrella. Both doors are userspace-reachable and the drain specifically *targets* armed queues, so the collision set is exactly the window the fix widened (verify is the newly-nested leg). | corrective owner + architect — carry CAP_SPACE through SETUP_QUEUE before the table hold (matching DMA_UNMAP's documented `CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER`), or drop the table hold before the verify legs (copy the consult tuple out under `table`, verify unlocked, re-take for arm — re-checking `active`/`iommu_domain` on the re-take). The fix is right; the hold is one lock short. |
| F-VIRT-REV-1-2 | minor | `kernel/src/iommu/mod.rs:2318-2348` (`verify_iova_translation`: `iova_page = iova & !(PAGE_SIZE - 1)` `:2329`; `leaf & 1` present `:2334`; `leaf & ADDR_MASK == iova_page` non-identity `:2341`) vs `verify_domain_translation` `:2284-2306` | **The per-IOVA proof is a presence probe, not the translation proof the claim reads as — it verifies only the ring's BASE page, only present+non-identity, never the ring's extent, never a recorded-HPA match, never a permission bit.** A queue's three rings can each span many pages (`queue_size` is driver-supplied up to the device's `num_queues`-legitimate maximum; an avail ring alone is `6 + 2·queue_size` bytes — >4 KiB past ~2045 entries, descriptor ring `16·queue_size` overflows one page at 256): only `iova & !(PAGE_SIZE-1)` is resolved. A driver that maps one page and arms a multi-page ring passes verification and faults on the tail at first device DMA — contained by domain quarantine, but the arm's own gate is the wrong shape for the claim "THIS setup's three ring IOVAs must each resolve a present non-identity leaf" (each *base* leaf resolves; the ring does not). W-bit is likewise unchecked (a used ring in an R-only leaf passes, faults on first completion), and a leaf resolving to a *different* HPA than the recorded mapping passes (only `verify_domain_translation` addr-matches — and only inside recorded mappings). | corrective owner — acceptable as a presence gate if re-claimed honestly (the domain walk already covers every recorded page); for the stated proof, walk the ring's full extent (`queue_size` known at the door) against the mapping record, or bound the claim to "resolves". |
| F-VIRT-REV-1-3 | minor | `kernel/src/syscall/mod.rs:4753`/`:4774`/`:4785` (the three hardware unwinds — `queue_enable=0` only); `kernel/src/virtio/handoff.rs:404-420` (`mark_queue_armed_indexed` fields untouched by any failure leg); door `syscall/mod.rs:4817-4831` | **Re-setup asymmetry: a second SETUP_QUEUE that fails after the enable write unwinds the hardware enable but leaves the prior armed record (`queue_armed`/`queue_notify_offset`/`armed_queue_idx`) intact — NOTIFY then rings a doorbell the device no longer honors, and the drain's provability reads a stale armed tuple.** The unwind covers the just-programmed queue's enable bit; the record carries the OLD arm's offset — `SYS_VIRTIO_NOTIFY` consults the offset (not the device state) so the stale doorbell lands (bar-bounded, device-enforced — benign to the ring but the armed-record↔device-state invariant the drain's `armed_notify_for_bdf` provability gate reads is torn: it reports armed while the queue is disabled). The mirror asymmetry: a re-setup failing *before* the program (verify refusal on the NEW IOVAs) leaves the OLD enabled queue and the OLD record both live — NOTIFY still works on the old queue (consistent pair, but the driver's new mapping is now the only one it intends to use). | corrective owner — on post-enable failure of a re-setup, either retire the stale armed record in the same unwind or refuse re-setup while `queue_armed` (the record and the hardware enable should die together, same doctrine as `teardown_device`). |
| F-VIRT-REV-1-4 | minor | `kernel/src/syscall/mod.rs:4690` (`if let Some(common) = entry.device.common_cfg` falling through to `0` at `:4797`); `:4815-4834` (`#[cfg(feature = "pci-program")]` arm vs `#[cfg(not(...))] 0` on NOTIFY); GET_STATUS `:4887-4916` (same `0` leg); SETUP_QUEUE has no `not(pci-program)` refusal leg | **Residual silent-success arms in the same class the corrective closed on DMA_UNMAP: SETUP_QUEUE/NOTIFY/GET_STATUS return `0` — a success, or a plausible-looking status byte — when `pci-program` is off, and SETUP_QUEUE returns `0` unarmed when the device parsed caps but has no common_cfg.** A-VIRT-1-5's fix added the `cfg!`-preserved typed refusal to exactly one door (DMA_UNMAP :5111-5116); the sibling doors keep the silent leg. In a `pci-program` build the `common_cfg == None` path is live today: `parse_capabilities` tolerates a device whose scan finds no common cap (`boot_selftest.rs:385` skips registration, but a hand-registered or fixture entry can carry `common_cfg: None`) → the driver believes its queue is programmed, NOTIFY fails on `queue_notify_offset: None` only later. | corrective owner — same typed-refusal shape on the sibling arms; `common_cfg == None` should refuse, not fall through `0`. |
| F-VIRT-REV-1-5 | minor | `kernel/src/virtio/handoff.rs:404-420` (single `queue_notify_offset`/`armed_queue_idx` slots overwritten per arm); `syscall/mod.rs:4817-4831` (NOTIFY uses the single recorded offset for every `queue_idx`) | **Multi-queue overwrite: the armed record is one slot per device — a second SETUP_QUEUE on a different `queue_idx` silently overwrites the first queue's notify offset and index, so every later NOTIFY doorbells the last-armed queue regardless of the queue the driver means.** `SYS_VIRTIO_NOTIFY` writes `frame.rsi` (the queue index) at `entry.queue_notify_offset` — the offset selects the doorbell, so queue 0's kick lands on queue 1's doorbell after queue 1 armed. Hardware multi-queue setup itself works (each `queue_sel` programs its own ring); the kernel-side record is single-slot (`handoff.rs:63` documents "the table's one armed record per BDF" — the shape is deliberate for the drain probe, never scoped to the door). Needs an MQ-capable device + negotiated multi-queue to reach — in-tree the vblk driver arms queue 0 only. | corrective owner + architect — refuse a second arm while `queue_armed` (documented single-queue scope), or per-queue slots; silently misrouting is the worst of the three options. |
| F-VIRT-REV-1-6 | note | `kernel/src/syscall/mod.rs:4817-4820` (`entry.queue_notify_offset` `Some` is the only NOTIFY gate — `entry.queue_armed` never consulted); `kernel/src/virtio/handoff.rs:474-483` (`disarm_queue_for_bdf` clears `queue_armed` + `iommu_domain`, leaves `queue_notify_offset` and the hardware enable) | **The NOTIFY door gates on the offset stamp, not the armed bit — between drain-disarm and teardown's `active=false` the door stays open.** The gap is deliberate for the drain's own fault probe (the probe doorbells the same recorded offset to prove revocation — the offset surviving disarm is load-bearing), and bounded: the window is disarm→reset/teardown, the write is bar-len-checked, and DMA is already revoked so device response faults into the detached domain's containment. But the record's own `queue_armed` bit — the field the whole drain liveness lattice reads — is never consulted on the door the driver can still reach. | corrective owner — gate NOTIFY on `queue_armed` (the probe path uses the BDF-scoped armed tuple, not this door — gating the driver door costs nothing and restores the record's own meaning). |
| F-VIRT-REV-1-7 | note | `kernel/src/virtio/boot_selftest.rs:394-404` (`w.phys() <= bar_phys && bar_phys < w.end()` then `bar_len = w.len()`; `map_mmio_region(bar_phys, bar_len)` and `deliver_mmio(..., bar_phys, bar_len)` both anchored at `bar_phys`) | **The recorded grant can overrun the authored window's tail: when the containing MMIO window starts strictly before the BAR base, `w.len()` is the whole window — map, deliver, and `entry.bar_len` all extend `bar_len` bytes from `bar_phys` past `w.end()`.** The corrective's bound checks are then faithful to the recorded grant while the grant itself can exceed the authored one — the F-VIRT-1-2 guarantee is exactly as strong as this anchor. Pre-existing shape (`fe000f6e` — the "honest extent" comment is the same intent); latent in-tree where authored windows start at BAR bases; honest disposition is a `w.end() - bar_phys` clamp. | corrective owner — `bar_len = w.end() - bar_phys` at the anchor, or document that windows must start at the BAR. |
| F-VIRT-REV-1-8 | note | `kernel/src/iommu/mod.rs:2329-2347` (`iova_page` 4 KiB-aligned; `leaf & 0x000F_FFFF_FFFF_F000 == iova_page`); mappers `intel_vtd.rs:751-757` / `amd_vi.rs:297-303` (PAGE_SIZE-granular leaves only) | **Huge-leaf false-negative in the non-identity check (latent): inside a present 2 MiB/1 GiB identity leaf, `leaf & ADDR_MASK` is the huge-leaf base — a 4 KiB-interior IOVA compares `!=` even when the mapping is identity, so the check passes a leaf it means to refuse.** Unreachable in-tree today: both backends only ever program `PAGE_SIZE` leaves, so `read_leaf_pte` can only return a 4 KiB leaf whose base is the IOVA's own page — the comparison is exact for every reachable case. Filed so the door is revisited before large-leaf mappings ever land, not as a live defect. | architect — document the granularity assumption at the check (or compare against `leaf`'s own span) when/if huge leaves are added; no action needed while the invariant holds. |

## Per-fix verdicts

| audit fix | verdict | evidence |
|-----------|---------|----------|
| F-VIRT-1-1 (consult→verify→arm ordering, per-IOVA proof, latch deleted, post-enable unwind) | **VERIFIED on CFG order, with F-VIRT-REV-1-1/-2/-3/-8** | Arm at `syscall/mod.rs:4674`: `VIRTIO_DEVICES.lock()` :4679 → `entry.iommu_domain` consult :4697 (the dry-consult — the same bound entry the arm uses) → `verify_domain_translation` :4706 → `verify_iova_translation` ×3 over `[frame.r10, frame.r8, frame.r9]` :4715-4720 → `setup_queue(..., entry.bar_len)` :4738 → notify bound → `drop(table)` :4794 → `setup_queue_epilogue` :4795 stamps-only. CFG order matches the claim (verify calls are inside the `if let Some(common)` arm ahead of every BAR write — the consult cannot be skipped by a `None` arm because `None` returns `0` without programming — filed as F-VIRT-REV-1-4). Post-enable unwind census: 4/4 arms (table above). `TRANSLATION_LOGGED` deleted from `boot_selftest.rs` (grep: zero hits); every setup verifies its own IOVAs. The ordering fix is verbatim as claimed; the verify moved *inside* the table hold creating the ungated VIRTIO→SMOKE edge (F-VIRT-REV-1-1), the per-IOVA check is shallower than the claim (F-VIRT-REV-1-2, its granularity assumption F-VIRT-REV-1-8), and the re-setup half is asymmetric (F-VIRT-REV-1-3). |
| F-VIRT-1-2 (`checked_mmio_addr(..., bar_len)` on every door + `validate_caps_against_grant` + notify BAR index) | **VERIFIED, with F-VIRT-REV-1-6/-7** | Census: 7 production `checked_mmio_addr` sites (`transport.rs:273/280/288/295/303/310/401`), zero unbounded volatile paths; every door call site plumbs `entry.bar_len` (`mod.rs:4738` setup, `:4753`/`:4774`/`:4785` unwinds, `:4821-4826` notify, `:4877-4879` ISR, `:4951-5001` status doors, `:6165-6179` epilogue unwind, `revoke_device` probe `handoff.rs:533-534`). `validate_caps_against_grant` `handoff.rs:150-176` requires every cap's `bar == common.bar` + `offset+length <= bar_len`, invoked once at `register_device` :184 — the table's only insertion point (`*VIRTIO_DEVICES.lock() = [None;4]` :108 is clear-all; both `boot_selftest` registration sites :453 and the broker path land there). Notify cap's BAR honored twice: at registration (`bar != common.bar` → refuse) and at the arm (`:4765-4778`, bar-mismatch + `off+2 > bar_len` → refuse + unwind). `compute_notify_offset` refuses `MissingNotifyCfg` on a missing multiplier `transport.rs:247-249`, checked `off = cap.offset + queue_notify_off × multiplier` overflow-safe. Boundary check `off.checked_add(2)` — `off + 2 == bar_len` admitted (the doorbell is a u16 at `[off, off+2)` — correct half-open semantics); `off × multiplier` overflow → `DeviceError`. ISR uses its own cap's `isr.offset` with the same `bar_len` — notify-vs-ISR BAR collision is dead at registration. Residual: the door consults the stamp, not `queue_armed` (F-VIRT-REV-1-6); the recorded grant can overrun the authored window (F-VIRT-REV-1-7). |
| F-VIRT-1-3 (per-position wrap marks) | **VERIFIED** | `packed/chain.rs:1795-1808`: each secondary computes `pos = head.advance(size, i)` and stamps `bits` from `pos.wrap()` — a lap-crossing chain stamps w0 positions `0b00` and w1 `0b11` per position; the head marks via `avail_used_bits` from `head.wrap()` :1774-1779 through `publish_head_used`. Indirect chains occupy one slot (`ring_len = 1` :1772) so no secondary marks exist. Divergence cases verified by model: head at offset `size-1` count≥2 (post-boundary secondaries flip); count == `size` covers the ring once, one mid-chain flip; double-wrap impossible (`descriptor_count <= queue_size`). Pre-validation pass :1783-1792 makes marks all-or-nothing before any guest write. |
| F-VIRT-1-4 (split `walk_indirect` `check_metadata`) | **VERIFIED** | `queue/chain.rs:1553-1555`: `check_metadata(table_addr, table_len, outer_index, &st.layout)` runs after `validate_range` (bounds) and before `st.indirect` is set — the packed walker's same ordering; signature `(addr, len, index, layout)` checks overlap against desc/avail/used ranges `:1017-1049`. |
| F-VIRT-1-5 (heapsort overlap sweep) | **VERIFIED** | `packed/chain.rs:1107-1158`: `heapsort_events`/`sift_down`/`event_less` replace the insertion sweep — textbook max-heap build+extract, comparator `(coordinate, kind)` with end-events (kind 0) before start (kind 1) at equal coordinates (half-open `[start,end)` touch ≠ overlap — matches the split side's algorithm and semantics); comparisons counted into `scratch.bump_comparisons`. `ScratchTooSmall{area:Intervals}` at the buffer bound `:967+`. |
| F-VIRT-1-6 (FEATURES_OK echo leg) | **VERIFIED** | `syscall/mod.rs:4943-5008`: on `status & (FEATURES_OK|DRIVER_OK) != 0` — read device features → mask `VERSION_1\|IOMMU_PLATFORM` → refuse if VERSION_1 absent → `write_driver_features(supported)` → `set_device_status((status & !DRIVER_OK) | FEATURES_OK)` → `get_device_status` echo → refuse `echo & FEATURES_OK == 0` → final `set_device_status(status | FEATURES_OK)`. Non-negotiation leg writes the byte verbatim — spec-permitted (ACKNOWLEDGE/DRIVER/FAILED legs carry no negotiation). |
| F-VIRT-1-7 (verdict-before-latch + honest non-independence) | **VERIFIED** | `virtio_roundtrip_result` `mod.rs:6191-6290`: `frame.rsi != G3_VERDICT_OK` fails first; window-presence/length, `used_idx`/`elem_id`/`elem_len`/`status` echoes, and the driver-hash compare all precede `ROUNDTRIP_LATCHED.compare_exchange` :6280-6287 — a rejected report never spends the slot. The comment states honestly the reads are the driver's own DMA frames ("NOT independent device-published evidence"); `ROUNDTRIP_LATCHED` stays in `virtio/mod.rs` as the single-verdict slot — the latch's job (once-ever verdict) is intact. |
| F-VIRT-1-8 (`cap_len` + `MissingNotifyCfg`) | **VERIFIED** | `transport.rs` `parse_capabilities`: `cap_len < 16` rejected; notify cap's multiplier requires `cap_len >= 20` and `cap_ptr + 20 <= dump_len`; `offset.checked_add(length)` wrap → `InvalidCapList`; missing multiplier → `MissingNotifyCfg` (never `unwrap_or(0)`). |
| A-VIRT-1-1..8 note dispositions | **VERIFIED** | A-1-1 `ScratchTooSmall{area:Intervals}` typed; A-1-2 dead observability fields documented in `queue/ring.rs`; A-1-3/1-6 indirect `id` + u16-wrap documented in packed chain comments; A-1-4 teardown retires armed record always (`handoff.rs:592-630` — `reset_result` captured, `active=false; queue_armed=false; queue_notify_offset=None; armed_queue_idx=0;` unconditional, then `reset_result?`); A-1-5 `cfg!`-preserved typed refusal on `SYS_VIRTIO_DMA_UNMAP` :5111-5116 (siblings filed — F-VIRT-REV-1-4); A-1-7 `want_bar > 4 → 0` in `bar_base_from_dump` `boot_selftest.rs:~490`; A-1-8 carried as the §8 wire change (capacity read needs a device-cfg door — out of this lane's wire-frozen scope), disposition recorded on the corrective's sidecar + `crates/virtio-blk-driver/src/main.rs` carry note. |
| Prior correctives intact | **VERIFIED** | F-39-2-A retain-first+unwind on `SYS_VIRTIO_DMA_UNMAP` (`CAP_SPACE` `:5096` ahead of `VIRTIO_DEVICES` `:5097`, halves retire in one hold :5137-5157); `clear_window_on_unmap` exact-match :5155-5156; `drain_held_binding` provability (armed quad read in one hold :1291-1310, `bar_len` in the tuple — the F-VIRT-1-2 bound reaches the probe doorbell); `dma_map_and_record` unwind; `.dying =` write gate; `may_process_queues`. No corrective regressed — the new cycle is on the SETUP_QUEUE side only (F-VIRT-REV-1-1). |
| Evasion hunt | **CLEAR** | The pins assert real anchors at equal-or-stronger strength (re-aimed `r_virt_audit1` ×8 assert post-fix truth, never bug-presence — e.g. "the once-ever latch survived — re-aim" asserts absence). No `#[allow]`/`cfg`/`debug_assert` smuggling in the corrective diff; the `#[cfg(feature = "iommu-program")]` verify leg is the gate itself (refuses `no-domain-bound` when the feature is on and the entry is unbound — not an evasion). Claim-vs-code: "queue_enable is the last write" is verbatim-true (the +30 read is a read, all later bound-failures still unwind); "every post-enable failure unwinds" holds at 4/4 arms; "each claim verified" holds modulo F-VIRT-REV-1-2's shallower proof — the claim said "resolves a present non-identity leaf" and the check does exactly that, so this is a claim-shape gap, not evidence inflation. |

## Residuals carried forward (pre-existing, corrective-adjacent)

Recorded for the ledger — none introduced by this corrective; each sits
on a surface the corrective touched:

- The `!pci-program` silent-success legs on SETUP_QUEUE/NOTIFY/
  GET_STATUS and the `common_cfg == None → 0` fallthrough —
  F-VIRT-REV-1-4 (A-VIRT-1-5's fix landed on DMA_UNMAP only).
- The single-slot armed record (one `queue_notify_offset`/`armed_queue_idx`
  per device) — F-VIRT-REV-1-5 — documented shape for the drain probe;
  never scoped to the NOTIFY door.
- `disarm_queue_for_bdf` leaving `queue_notify_offset` + the hardware
  enable (probe-load-bearing) with the door gated on the stamp —
  F-VIRT-REV-1-6.
- The claim-facing grant extent (`w.len()` at `bar_phys`,
  `fe000f6e`-era) — F-VIRT-REV-1-7.
- Raw driver-supplied `queue_sel`/`queue_size` (device-enforced) and
  verbatim non-negotiation status bytes — spec-permitted postures the
  audit already bounded.

## Evidence record

- F-VIRT-REV-1-1 anchors (verbatim at `f8569b7a`): `syscall/mod.rs:4679`
  table lock live through `:4706`/`4715` verify calls → `iommu/mod.rs:2260`/
  `:2319` `SMOKE_MANAGER.lock()`; drain side `iommu/mod.rs:2226-2234` →
  `:1148` (`with_entry` → `handoff.rs:426`), `:1291` (`armed_notify_for_bdf`
  → `:445`), `:1327` (`disarm_queue_for_bdf` → `:475`); caller hold at
  `cap/space.rs:5326`. Documented order: `syscall/mod.rs:5090-5094`.
- F-VIRT-REV-1-2 anchors: `iommu/mod.rs:2318-2348` — `iova & !(PAGE_SIZE-1)`
  base page, `leaf & 1` present, `leaf & ADDR_MASK == iova_page`
  non-identity; no W bit, no recorded-HPA match, no extent walk.
- F-VIRT-REV-1-3 anchors: `syscall/mod.rs:4753`/`:4774`/`:4785` unwinds
  touch `common.offset + 28` only; `handoff.rs:404-420` fields cleared
  nowhere on a failure leg.
- F-VIRT-REV-1-4 anchors: `syscall/mod.rs:4690→:4797` fallthrough `0`;
  `:4833-4834` `#[cfg(not(feature = "pci-program"))] 0`.
- F-VIRT-REV-1-5 anchors: `handoff.rs:60-67` single slots; `:418-419`
  overwrite; `syscall/mod.rs:4817-4831`.
- F-VIRT-REV-1-6 anchors: `syscall/mod.rs:4817-4820` vs `handoff.rs:474-483`.
- F-VIRT-REV-1-7 anchors: `boot_selftest.rs:394-404`.
- F-VIRT-REV-1-8 anchors: `iommu/mod.rs:2329-2347` vs mapper
  granularity `intel_vtd.rs:751-757`, `amd_vi.rs:297-303`.
- Regression sample: `tools/run-r39-6-tcg.sh --init-features pt` and
  `--init-features ptgpu` legs run read-only on this lane (markers in
  the sidecar); the corrective itself ran ptvblk only.
- Pin coverage: `r_virt_rev1.rs` — report exists + verdict shape;
  each F-VIRT-REV-1-N anchor asserted on source; per-fix verdict
  anchors; no-ghost (finding ids, severities, and disposition text
  consistent with the table); `| virt-rev-1 |` ledger END + sidecar
  fields; its successor-family whitelist admits `| virt-` for the
  next virt-* lane. Prior lanes' whitelist pins are untouched (review
  lanes never edit another lane's pins): the scans that reject
  `| virt-rev-1 |` after their own row are the standard lane fallout,
  recorded verbatim in the sidecar — the next corrective's re-aim
  cycle widens them.
