# AUDIT-REPORT-COMP-1 — the fifteenth external audit (the ported component + platform model machinery)

**Engagement:** lane `audit-comp-1` — the external adversarial audit
cycle over the *ported model machinery*: `kernel/src/component/`
(58 files, ~17.9k LoC, `#![forbid(unsafe_code)]`) — manifest parse /
validate / canonical / fingerprint / update-assessment / lifecycle /
collection / consumer spawn pipeline — plus `kernel/src/platform/`
(55 files, ~41.9k LoC, `#![forbid(unsafe_code)]`) — the device broker
(provisioning lifecycle, DMA/MMIO/IRQ delivery arms, attachment-token
machinery, DropBomb sessions), the ownership + cap-binding tables, the
device tree + IOMMU wiring, the phase-2 platform graph (builder /
canonical snapshot / validation / memory-interval policy), and the
firmware adapters (ACPI/DTB/MADT/DMAR/IVRS/MCFG semantic decoders,
PCI enumeration/routing/MSI/DMA model) — commissioned by the architect
under the fourteen prior cycles' conventions (anchors re-derived,
findings filed with `file:line` + reproduction shape, zero fabricated
severities, CONFORMANT never claimed without evidence). `#![forbid]`
removes the unsafe class but NOT the logic classes: bounds, unchecked
arithmetic on peer fields, capability bookkeeping, lock-ordering,
stale-record resurrection, provenance.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`8725864d` ("merge corr/arch-r1"). Branch `audit/comp-1`. All
`file:line` cites are at `8725864d`, re-derived by content search —
the pin file (`kernel/tests/r01a-host/src/r_comp_audit1.rs`)
re-derives each load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a component manifest + collection author (the
`manifest.vcmf` frames and the embedded manifest are operator inputs
that carry declared grants, capability requests, entrypoints, pin
names) — and a driver-domain claimer exercising the claim→broker
bridge: `SYS_DEVICE_CLAIM` installs the ownership record, the
claim-minted `Authority(DeviceDma)` binds a DMA domain to the claim,
and `issue_dma_attachment`/`deliver_mmio`/`deliver_irq` decide which
authored window the domain actually receives. On the firmware side:
the DMAR/MADT/IVRS/MCFG/DTB tables the adapters decode are trusted-but-
unverifiable input — a hostile table must be able to break a bound or
poison the authored inventory, never panic the model.

**Method:** read-only on source (the lane authors report + host pins
+ ledger row + sidecar only). The whole surface walked: component/
end-to-end (consumer spawn pipeline + collection walker + ustar +
parse limits/parser + validator + V1/V2/V3 canonical encoders +
fingerprints + update-assessment + lifecycle revision delta + policy
evaluator + every bounded type constructor), platform/ end-to-end
(broker.rs all delivery/revoke arms, authority.rs token minting +
PROHIBITED gate, session DropBomb, lifecycle transition table,
ownership.rs tables + binding copy/rebind, device_tree.rs authors +
registers + overlay republish, iommu_wiring.rs authoring gates,
wiring.rs join + republish + endpoint IRQ/BAR authoring, graph/builder/
canonical/query/validation/memory/interrupt/attributes/provenance/
id/relation/node, adapters cursor + contract + merge + semantic +
acpi/dtb/pci decoders spot-checked per arithmetic/indexing sweep),
plus the cross-boundary reach evidence in `cap/space.rs` (delegation
gate :2420-2445, claim sweep ~6829, `PHASE2_BROKER` hold sites
:5126/:5211/:5239/:5544/:5713/:5828) and `syscall/mod.rs:5909`.
Every `+`/`*`/`<<`/`as uN` site swept (≈200 candidates, all bounded
or checked); every `.unwrap()`/`.expect()`/`panic!`/unchecked index
site inspected (the sole `panic!` is session.rs's intentional
DropBomb :41).

**Verdict: `findings-filed`** — 4 findings (0 critical, 0 major,
1 minor — the component spawn pipeline has no internal rollback: a
failure inside `spawn_component` leaks the vspace + root cspace +
registered vspace record + stack frames it already committed, because
the outer rollback covers only already-*spawned* components — and the
armed-early vspace record survives as a live registry entry for a phys
that never became a component; 3 notes — the broker's `provision_device`
clears `attachment_issued` but not `attachment_domain` and its rollback
restores neither, so a ratified `Revoked → Provisioned` on a
claim-attached device leaves an inconsistent pair that permanently
vetoes the "new attachment token" its own comment promises; the F-16
rights-subset gate is vacuous at its only call site because
`parent_rights` is hardwired `RIGHTS_ALL`; and the claim→broker bridge
documents a lock edge — `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` —
that the ownership contract never names). The record moves to
`audit: cycle delivered — findings-filed (0c/0M/1m/3n)`.

---

## A. Surfaces table (anchors re-derived at `8725864d`)

| surface | anchors (file:line) | verdict |
|---|---|---|
| 1. `component/` consumer + collection — the spawn/lifecycle pipeline | `spawn::spawn_component` `consumer.rs` :467-563 (`create_new_vspace` :481, `create_minimal_root_cspace` :483-484, `register_vspace_record` armed :494-502 *before* `load_elf` :536-537 and `create_user_thread` :540-550 can still fail — `STACK_TOP - STACK_PAGES * 4096` :510 + per-page `stack_frames[p]` :515-517 + `map_page` :528); `consume_collection_and_spawn` :617-721 (preflight :623-676 — all frames validated + pin-resolved before any spawn; `seen_names` dup check :666-672 bounded by `walk_collection`'s `count ≤ MAX_COMPONENTS` :55; `root_count == 1` :680; rollback loop :703-715 `set.components.iter()`); `validate_declared_grants(&parsed, RIGHTS_ALL)` :292 with `RIGHTS_ALL = 0x1F` :69 and `capability_request_to_rights` :157-178 emitting ⊆ `READ|WRITE`; `walk_collection` `collection.rs` :45-113 (count :55, `HEADER_LEN + count * 4` :66, strictly-increasing offsets :83-96, per-frame magic :98); `ustar::find_file` checked octal + bounded walk `ustar.rs`; `resolve_binary_with_pins` :413-447 (allowlist + SHA-256 + `verify_hash_match` constant-time) | **findings-filed** (F-COMP-1-1 spawn partial-failure leak + record-armed-before-check; F-COMP-1-3 vacuous F-16 gate) — validation/preflight/dup-checks all fail-closed; the defect is the asymmetric teardown, not the checks |
| 2. `platform/broker/` — claim→grant delivery + lifecycle | `provision_device` `broker.rs` :115-159 (admits `Revoked` :110-114; clears `attachment_issued` :135 — NOT `attachment_domain`; rollback :141-143 restores state+generation only); `issue_dma_attachment` :224-298 (Unprovisioned/Revoked admitted under same-owner live-generation claim binding :243-262; `attachment_issued || attachment_domain.is_some()` guard :269; presented-token equality :274); `deliver_mmio` :334-383 (aligned/nonzero :349, checked_add :353, `end ≤ 2^52` :356-358, per-device single-grant + global non-overlap :360-369); `deliver_irq` declared-source equality :408-416; `clear_dma_attachment` token-exact + epoch bump :311-326; `revoke_device` Bound/Active only + clears both attachment fields + epoch bump + issued_mmio compaction :531-575; `release_provisioned` symmetric :584-618; `bootstrap_devices` `i >= results.len()` bound :642; `authority.rs` CAS domain-id allocator + PROHIBITED never authorizable; `session.rs` DropBomb :41 intentional | **findings-filed** (F-COMP-1-2 asymmetric flag maintenance — latent today, live on the ratified claim-attached re-provision interleave) — every grant arm is generation-exact, capacity-bounded, and revocable; records retire on revoke, never resurrect (release removes the record outright) |
| 3. `platform/ownership.rs` — ownership + binding tables | `record_of`/`owner_of` filter `ClaimRecordState::Live` :162-177 (tombstones excluded); `grant` rejects ANY existing record :251-254; `release`/`complete_indeterminate` remove the slot, never resurrect :317-355; `mark_*`/`phase_of` generation-exact :270-309; `bind`/`rebind` capacity-preflight + defensive unwind :530-560; `allocate_generation` checked_add fail-closed :671-675; `CLAIM_TABLES` leaf mutex — "All callers hold `CAP_SPACE`; the table's own mutex is a leaf that never acquires anything" :9-15 | **findings-filed** (F-COMP-1-4 — the leaf claim is true; the *edge into* it `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` via `issue_dma_attachment`'s `owner_of` calls under the broker hold is real and undocumented) — every record op generation-exact and fail-closed |
| 4. `platform/` device tree + IOMMU wiring + author gates | `MmioWindow::new` `device_tree.rs` :122-133 (len>0 + checked end + page-aligned); `push_mmio_window` dedup-overlap :213-227; `push_irq_source` <120 :233-248; `author_irq_config` gates :272-294; `register_device` :1111-1153 + `register_iommu` same-specificity overlap reject :1201-1226 + `register_rmrr_deny` idempotent :1235; `author_mmio_window` global-overlap recheck :1338-1366; `resolve_device_iommu` max-specificity :1412-1426; `iommu_unit` overlay-shadow :1457-1474; `republish_unit_ir` append/update :1497-1519 + `REPUBLISHED_UNIT_IR` leaf lock; `Sec65Evidence`/assignment FAIL_CLOSED honest-unknown :431-457; `iommu_wiring.rs` unit_scopes include_all→PciSegment :89-106, `author_one` IRQ gates :344-395, `decode_bar`/`bar_extent`/`rom_extent`/`author_bar_window` :554-787, `register_rmrr_deny_list` :825-842, `resolve_protection` Blocked-on-skip :859-867; `wiring.rs` `IommuUnitId::new((segment<<8)|joined)` :741 bounded, `JOINED_DMAR_UNITS`/`ENDPOINT_*_VERDICTS` journals, `broker_init` `ownership::reset_ownership` before broker install :538-545 | **conformant** — every author/register path is a bounded, dedup-gated, fail-closed gate; inventory joins skip un-authorizable records rather than claim them |
| 5. `platform/` graph core — builder/canonical/validation/memory/query | `graph.rs` `representable_slot` u16 assert :22-28, `allocate_generation` wrap-never-0 :108-115, `get_node` generation-exact :147-169, `insert_node`/`insert_relation` capacity + finalized gates :120-144; `builder.rs` add_node local-validate→semantic-key→memory-overlap→insert order :522-551, add_relation 8-step validation :582-615, `finalize` immutability :629-639; `canonical.rs` sorted-prefix + dup-reject + `u32::try_from` endpoint resolve :94-200; `memory.rs` `PhysicalInterval::try_new` checked :25-36, `classify` closed geometry :77-95, `containment_policy` 9-allowed-pairs table :136-149, `validate_all_memory_regions` pass precedence :190-284; `validation.rs`/`query.rs`/`node.rs`/`interrupt.rs`/`attributes.rs`/`topology.rs`/`id.rs`/`relation.rs` all bounded + fail-closed | **conformant** — generation-exact handles, monotone-only storage, transactional builder, canonical snapshot dedup — no wrap/alias/stale path found |
| 6. `platform/adapters/` — firmware decoders (acpi/dtb/pci semantic) | `cursor.rs` ByteCursor all-checked take/skip/read_be/le/align_forward/take_nul_terminated; `acpi_semantic.rs` `remaining < 2` before `[position+1]` :306-316, `length_usize > remaining` before slice :322-346, `madt_body.len() < 8` :511-518, `srat_body.len() < 12`, `candidate_at` unwraps all gated by count checks; `acpi_pci_dma.rs` MCFG `allocs.len().is_multiple_of(16)` + `off = ordinal*16` :628-650, DMAR device-scope walk `pos+6`/`scope_len ≥ 6`/`send ≤ len`/even path_len :1570-1610, `ivhd_hid_entry_length` `header_end > len` before `[pos+21]` :1889-1908, `body[..8]`/`body[12..]`/`st.bytes()[pos+1]` all guarded :620-627/:1475/:1577; `dtb_semantic.rs` `depth_index == 0` guard before `[depth_index-1]` :1027-1031, `record_count ≥ MAX_DT_NODES` refuse :1011; `pci_enumeration.rs`/`pci_msi.rs`/`pci_dma.rs`/`pci_config.rs`/`pci_extended_capabilities.rs` staging/descriptor arrays all `ok_or` + capacity-gated; `fragment.rs`/`composition.rs`/`merge.rs`/`semantic.rs` bounded deltas | **conformant** — every table walk is bounded by an explicit length/remaining check before any indexing; the decoders' errors are all typed, never panicking |
| 7. `component/` parse + validate + canonical + types | `parse/limits.rs` `HARD_MAX_SOURCE_BYTES=32768`, line ≤1024, statements ≤32; `parser.rs` unwraps all guarded (`spans[(count-1)]` under `count ≤ 5` :1747-1756); `validator.rs` `validate_rights_subset` `child & !parent` :255-256, `MAX_COMPONENTS=32` :22, `MAX_CAPS_PER_COMPONENT=16`, `MAX_POLICY_DEPTH=4`, `MAX_DEPS=8`, `MAX_ALLOWLIST=8`, `MAX_NAME=64`; `validate/{manifest_v2,manifest_v3,service_dependency,capability_request}` closed rejection alphabets; `canonical/{binary,binary_v2,binary_v3}` u16 accumulators bounded by const-asserted formula maxima (`MAX_CANONICAL_BINARY_V2_LEN=6780`, `MAX_CANONICAL_BINARY_V3_LEN=11005`); `fingerprint*` domain-separated; `update_assessment` writer preflighted; `types/*` all constructors bounded (`ComponentId`/`ServiceId`/`ComponentVersion`/`DisplayName`/`NativeSymbol` ≤ their declared maxima; expects all invariant-guarded); `lifecycle/revision_delta.rs` closed 14/28 transition table; `policy/mod.rs` bounded projection | **conformant** — the parse/validate/canonical stack is the fuzz-hardened boundary (907M-run baseline); every accumulator provably bounded |

## B. Surface dispositions

### B.1 — `component/` spawn pipeline: **findings-filed** (F-COMP-1-1, F-COMP-1-3)

- **`spawn_component` has no internal rollback** (`consumer.rs`
  :467-563). The function commits five resources in order — the
  VSpace (`create_new_vspace` :481), the minimal root CSpace
  (`create_minimal_root_cspace` :483-484), the vspace *record*
  (`register_vspace_record` :494-502 — armed **before** the ELF is
  even opened), the stack frames (`pmm.allocate` ×4 :513-518), the
  page-table mappings (`map_page` :528) — and only then attempts
  `load_elf` :536-537 and `create_user_thread` :540-550. Any failure
  after :481 returns `Err` with every earlier acquisition leaked: the
  frame table + PML4 + intermediate mappings, the registered vspace
  record (which now names a phys that never ran a component — the
  stale-record class, distinguishable only by its phys key), the
  cspace, and the stack frames. The caller's `Err` handler rolls back
  only `set.components.iter()` :703-715 — the components that already
  returned `Ok` — so the *failing* component's partial state is
  unwound by nobody. `consume_and_spawn`'s single-component path
  :571-609 has no rollback at all. `main.rs` :1488-1493 logs the
  rejection and **boot continues** — the leak is live for the
  session's whole lifetime, not dead-with-the-boot. **F-COMP-1-1**.
- **The documented residual overclaims the fix**: the preflight
  comment :623-629 says "Spawn-time failures (e.g. PMM OOM mid-loop)
  remain the documented residual, closed by A1/A2 teardown" — A1/A2
  teardown (`delete_thread`/`destroy_cspace_handle`/`destroy_vspace`)
  is exactly the :703-715 loop that runs on *BootedComponent* records,
  which exist only for full successes. The failing component never
  becomes one — the residual the comment claims closed is the finding.
- **The F-16 gate proves nothing at its only call site**:
  `validate_declared_grants(&parsed, RIGHTS_ALL)` :292 passes the
  parent-rights constant `0x1F` :69 — every `capability_request_to_
  rights` output (:157-178) is a subset of `READ|WRITE` ⊆ `0x1F`, so
  `validate_rights_subset` (`validator.rs` :255-256) can never fire
  here. The semantics are correct — at boot the kernel *is* the parent
  and holds all rights — but the gate is vacuous today; its real
  function is the DeriveFrom/delegation half where an actual parent
  supplies its rights. **F-COMP-1-3** (note).
- **Everything else in the pipeline is fail-closed**: collection
  walking bounds `count ≤ MAX_COMPONENTS` :55 and strictly-increasing
  offsets within `[table_end, file.len()]` :83-96 with per-frame magic
  :98; `seen_names` indexing bounded by the frame bound; pin
  resolution requires allowlist membership + constant-time hash match
  :432-446; manifest parse is the fuzz-hardened bounded parser;
  `validate_component_count`/`validate_manifest_version`/`validate_
  declared_grants` run in order before any state is installed.

### B.2 — `platform/broker/`: **findings-filed** (F-COMP-1-2)

- **`provision_device` clears `attachment_issued` but not
  `attachment_domain`, and its rollback restores neither**
  (`broker.rs` :115-159): on admitting a `Revoked` device the cycle
  sets `attachment_issued[index] = false` :135 — under the §6.6 rule a
  live `attachment_domain` means "still attached," so a claim-attached
  device (`issue_dma_attachment` mints on `Unprovisioned|Revoked`
  under same-owner claim :243-262 and records `attachment_domain =
  Some(token)` :296) that is then re-provisioned carries
  `(attachment_issued=false, attachment_domain=Some)` — the
  internally-inconsistent pair — and the :134 comment's "a new
  provisioning cycle may issue a new attachment token" is permanently
  vetoed by the surviving `attachment_domain` at the :269 guard until
  somebody presents the old token to `clear_dma_attachment` :311-326.
  The :141-143 rollback on `deliver_dma_domain` failure restores
  `states`/`generations` but not the clobbered `attachment_issued`.
  Latent today (bootstrap provisioning precedes the first claim), live
  on any future interleave — **F-COMP-1-2** (note).
- **Every other grant arm is airtight**: `deliver_mmio` enforces
  page-alignment, nonzero+multiple length, checked end ≤ 2^52,
  single-grant-per-device AND global non-overlap :349-375;
  `deliver_irq` requires the *declared* source equality :408-416 — a
  device cannot receive another device's IRQ; `issue_dma_attachment`
  refuses when either field says attached :269, requires the presented
  token to equal the live domain's `broker_token()` :274 (forged/stale
  refused), and stamps the domain's own generation + device epoch;
  `clear_dma_attachment` is exact-token-match :317-319 with an epoch
  bump so a re-issued token can never be byte-identical :322-325;
  `revoke_device` :531-575 retires everything (both attachment fields,
  epoch bump, issued_mmio compaction :557-567); `release_provisioned`
  is the symmetric abort path :584-618; `activate_*` failures go to
  terminal `Failed` with the session retired in place (:477-479,
  :515-517, `retire_session` :624-628) — `Failed` never laundered
  back; the `DropBomb` on dropped sessions (`session.rs` :41) is the
  documented intentional catch.
- **Generation discipline is uniform**: `generations[index]` bumps on
  every provision (:128-132, checked_add fail-closed); every minted
  grant carries `generations[index]`/`attachment_epoch[index]`; the
  claim bridge's admit predicate compares the domain's bound device's
  *live* generation (`owner_of(&bound_device) == (bound_gen, owner)`
  :253-258) so a dead claim's binding refuses issuance — records
  retire, never resurrect.

### B.3 — `platform/ownership.rs`: **findings-filed** (F-COMP-1-4 — the documented edge class gap)

- **The lock-order doc is accurate but incomplete**: `ownership.rs`
  :9-15 declares "All callers hold `CAP_SPACE`; the table's own mutex
  is a leaf that never acquires anything." The leaf half is true — no
  `CLAIM_TABLES` holder acquires anything (verified: every fn body
  locks only `CLAIM_TABLES`). But `issue_dma_attachment` calls
  `ownership::owner_of` :250-254 → `CLAIM_TABLES.lock()` :684 — and
  its caller holds `PHASE2_BROKER` (cap/space.rs :5211, itself under
  `CAP_SPACE` per the `&mut CapSpace` convention). The real order is
  `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` — a consistent,
  leaf-terminated, no-cycle edge — but the `PHASE2_BROKER →
  CLAIM_TABLES` hop is an undocumented edge class under the
  commissioned umbrella-convention probe. **F-COMP-1-4** (note).
- **The tables themselves are generation-exact everywhere**:
  `owner_of`/`phase_of`/`mark_*`/`release`/`complete_indeterminate`
  all key on `(device, claim_generation)` — a recycled claim can
  never read the previous epoch's record; `grant` rejects ANY
  existing record (live ⇒ exclusivity, tombstone ⇒ terminal) :251-263;
  release removes the slot outright (no Revoked record to resurrect);
  `Indeterminate` completes only to removal :317-332, `Failed` is
  terminal :301-309; `allocate_generation` fails closed on u32
  exhaustion :671-675 (unreachable in practice); binding capacity is
  preflighted by callers (`claim_capacity_free().1 < count` in
  cap/space.rs :2457-2460) and `rebind` additionally unwinds
  defensively on mid-copy capacity failure.
- **The same-OwningRoot invariant IS enforced — by the delegation
  gate**, not by `rebind_cap` itself: `delegation_binding_gate`
  (cap/space.rs :2420-2445) walks every binding and requires
  `owner_of(device) == (live_gen, dest_root_packed)` before any
  rebind — exactly the caller-side contract ownership.rs :534-537
  documents. Verified, not a finding.

### B.4 — `platform/` device tree + IOMMU wiring + graph core + adapters + `component/` parse/validate/canonical/types: **conformant**

- **Every author/register gate is fail-closed and bounded**
  (device_tree.rs): `MmioWindow::new` len>0 + checked end + page
  alignment; `push_mmio_window` dedup-overlap; `push_irq_source` <120
  bindable line; `register_iommu` same-specificity overlap reject;
  `register_rmrr_deny` idempotent; `author_mmio_window` re-checks
  global overlap after local validation; `resolve_device_iommu`
  picks max-specificity covering unit; `iommu_unit` overlay-shadows
  republished IR state without un-freezing the inventory;
  `republish_unit_ir` capacity-bounded append/update;
  `Sec65Evidence`/assignment are FAIL_CLOSED honest-unknown (:431-457)
  — skipped scopes resolve `DeviceProtection::Blocked`, never
  `Covered` (wiring.rs :589-599).
- **`PlatformManifest = DeviceTree<512>`** (`broker/mod.rs` :665)
  bounds every manifest consult — `find_index` can never exceed
  capacity; `bootstrap_devices` separately guards `i >= results.len()`
  :642.
- **The graph core is generation-exact**: `representable_slot`
  asserts `index ≤ u16::MAX` at insertion (F-17 documented);
  `allocate_generation` wraps-never-0 (`graph.rs` :108-115); NodeId
  staleness is per-(slot, generation, graph_id); the builder
  sequences local→semantic-key→overlap→insert transactionally
  (builder.rs :522-551); `CanonicalSnapshot::from_graph` revalidates
  then sorts occupied prefixes and rejects adjacent-equals
  (canonical.rs :94-160); `PhysicalInterval::try_new` +
  `containment_policy`'s 9-allowed-pairs table close the memory
  overlap surface (memory.rs :25-149).
- **The firmware adapters are uniformly guarded**: every table walk
  checks `remaining`/`len()` before indexing (spot-verified on
  MADT :306-346, SRAT :1067, MCFG :620-650, DMAR scope walk
  :1570-1610, IVHD :1889-1908, DTB depth :1011-1031); capacity
  errors are typed (`IommuCapacityExceeded`,
  `DtbSemanticNodeCapacityExceeded`, `PciHostCandidateCapacity-
  Exceeded`); the only panic in the entire surface is the intentional
  DropBomb.
- **`component/` non-consumer half**: parse limits hard-bounded
  (`HARD_MAX_SOURCE_BYTES`, 1024-char lines, 32 statements);
  validators closed alphabets; canonical encoders' u16 accumulators
  provably under their const-asserted maxima; bounded type
  constructors throughout; lifecycle's 14/28 closed transition
  table; policy evaluator RMRR-first closed matrix.

## Findings

#### F-COMP-1-1 — `spawn_component` has no internal rollback: the pipeline commits vspace → cspace → vspace-record → stack frames → mappings and arms the vspace *record* at `register_vspace_record` (`consumer.rs` :494-502) BEFORE `load_elf` (:536-537) and `create_user_thread` (:540-550) can still fail, while the only teardown anywhere is the caller's `set.components.iter()` loop (:703-715) — which covers components that already spawned `Ok`, never the one failing *inside* the call — and `main.rs` :1488-1493 logs the rejection and keeps booting, so the leak is live for the session (minor — asymmetric rollback + the arm-before-check class on a registry record + a documented-residual comment that overclaims the fix)

- **surface:** `kernel/src/component/consumer.rs` `spawn_component`
  :467-563 — the acquisition order: `create_new_vspace` :481 →
  `create_minimal_root_cspace` :483-484 → `register_vspace_record`
  :494-502 → `pmm.allocate` ×`STACK_PAGES` :513-518 → `map_page`
  per stack page :528 → `load_elf` :536-537 → `create_user_thread`
  :540-550 → `set.push` :554-561. Every `Err` from :536 onward (and
  every mid-step failure in the frame/map loops) returns with the
  earlier resources live and unreachable by anyone.
- **stream:** the component spawn path — `consume_and_spawn`'s
  single-component arm :571-609 calls it with no rollback at all;
  `consume_collection_and_spawn`'s multi-component arm :617-721
  preflights all frames (validate + pin-resolve) but the actual
  spawn loop still dies mid-iteration.
- **reach:** on any mid-pipeline failure the kernel loses the
  allocated vspace (PML4 + intermediate tables), the minimal root
  cspace, up to `STACK_PAGES` stack frames, and — the record-class
  point — `register_vspace_record` :494 has already *armed* a live
  registry entry (`Registered`) naming a phys that never became a
  component: the stale-record class, distinguishable only by its
  phys key, exactly the probe's incarnation-family question. The
  outer rollback :703-715 iterates `set.components` — the
  BootedComponents pushed at :554-561 for prior *successful*
  spawns — so for frame i the failed frame i's own resources are
  unwound by nobody. `main.rs` :1488-1493 takes the `Err` arm,
  prints `[CM] rejected reason={}` via `format_rejection`, and
  continues boot: the leak persists the whole session, not just
  the boot window. And the :623-629 comment's "Spawn-time
  failures … closed by A1/A2 teardown" is false for this arm —
  A1/A2 (`delete_thread`/`destroy_cspace_handle`/`destroy_vspace`)
  is the same `set.components` loop that requires the component to
  have been pushed.
- **bound analysis:** bounded to boot-time resource loss plus one
  armed-but-dead vspace record per failed spawn — no authority is
  minted, no existing component's memory is touched (the leaked
  vspace was freshly allocated, never shared), and the record is
  keyed by phys so it cannot collide with a future live vspace
  while the phys stays allocated (which it does — leaked). The
  severity lands at minor: the defect is real code asymmetry
  against a documented atomicity claim, the blast radius is a
  one-time loss of a handful of frames + a registry slot on the
  PMM-OOM/ELF-fault legs only — every parse/validate/pin failure
  is preflighted *before* :481 runs.
- **severity + trigger sketch:** **minor** — force `pmm.allocate`
  or `load_elf` to fail on frame i>0 of a multi-component
  collection (PMM exhaustion or a malformed frame that passes the
  collection walker's magic check but fails ELF parse — the
  collection walk validates offsets and frame magic only, so the
  ELF-parse leg is reachable with a crafted frame): components
  0..i-1 roll back, frame i's vspace/cspace/record/frames leak,
  boot continues with the vspace registry permanently holding a
  `Registered` record for a dead phys.
- **owner suggestion:** internal unwind in `spawn_component`
  mirroring A1/A2 in reverse — on failure after each committed
  step, undo in reverse order (free stack frames → destroy_vspace
  retires the record → destroy_cspace_handle) and fix the
  :623-629 comment to stop claiming the residual is closed by a
  mechanism that cannot reach it. Audit lane does not fix.

#### F-COMP-1-2 — `provision_device` clears `attachment_issued` but not `attachment_domain`, and its `deliver_dma_domain`-failure rollback restores neither: on the ratified `Revoked → Provisioned` transition of a claim-attached device the pair `(issued=false, domain=Some)` survives — internally inconsistent under the §6.6 rule — and the :134 comment's "a new provisioning cycle may issue a new attachment token" is permanently vetoed by the surviving `attachment_domain` at the :269 two-field guard (note — latent today because bootstrap provisioning precedes all claims; live on any future re-provision interleave)

- **surface:** `kernel/src/platform/broker/broker.rs`
  `provision_device` :115-159 — admits a `Revoked` device under
  explicit ratification :110-114; the clear site :135
  `self.attachment_issued[index] = false;` with no sibling clear of
  `attachment_domain`; the `deliver_dma_domain`-failure rollback
  :141-143 restores `states[index]`/`generations[index]` only — the
  clobbered `attachment_issued` is never put back.
- **stream:** the broker provisioning lifecycle — the §6.6
  attachment contract is that a live `attachment_domain` means
  "a domain holds an attachment token for this device"; `issue_dma_
  attachment` mints on `Unprovisioned|Revoked` under a same-owner
  live-generation claim :243-262 and records
  `attachment_domain[index] = Some(presented)` :296; the issue
  guard :269 refuses when `attachment_issued[index] ||
  attachment_domain[index].is_some()`.
- **reach:** interleave `issue_dma_attachment` (claim-attached
  `Revoked` device) → `provision_device` (the ratified
  `Revoked→Provisioned` path the code explicitly admits): the
  device reaches `Provisioned` carrying
  `(attachment_issued=false, attachment_domain=Some)` — the issued
  flag now denies that a token exists while the domain field says
  one does. Every subsequent `issue_dma_attachment` is refused at
  :269 by the surviving `attachment_domain`, so the new-cycle token
  the :134 comment promises can never be minted — the device is
  wedged on attachments until someone presents the *old* token to
  `clear_dma_attachment` :311-326 (the only door that clears the
  domain, requiring token equality :317-319 — i.e. cooperation
  from the claimer who just lost its provisioning). The companion
  asymmetry: the :141-143 rollback restores state+generation but
  leaves `attachment_issued=false` — a failed re-provision of a
  previously-attached device also mangles the flag pair. Latent
  today: `provision_device` runs only from `bootstrap_devices`
  :632-678 and the selftest, before any `SYS_DEVICE_CLAIM` exists.
- **bound analysis:** no authority is gained or lost — the wedge
  denies a grant, never over-grants. The defect is bookkeeping
  asymmetry on a transition the code ratifies: `revoke_device`
  :548-551 and `release_provisioned` :592-596 both clear both
  fields + bump the epoch — provision is the one lifecycle arm
  that doesn't. Bounded to a note by today's boot ordering.
- **severity + trigger sketch:** **note** — the interleave needs a
  post-boot re-provision path, which no caller reaches today;
  filed so the ratified `Revoked→Provisioned` transition doesn't
  silently inherit the wedge when a caller lands.
- **owner suggestion:** either clear `attachment_domain[index]`
  alongside :135 (re-provision dissolves the attachment — then
  the device epoch bump already stamps the new cycle) or refuse
  `attachment_domain.is_some()` up front and say which at :134;
  and save/restore `attachment_issued` in the :141-143 rollback.
  Audit lane does not fix.

#### F-COMP-1-3 — `validate_declared_grants(&parsed, RIGHTS_ALL)` passes `parent_rights = 0x1F` at the F-16 gate's only call site while `capability_request_to_rights` emits only subsets of `READ|WRITE` — `child & !parent` is structurally zero, so the subset check can never fire here (note — correct semantics: the boot-time kernel parent does hold all rights; the gate's teeth live in the delegation path the constant doesn't model)

- **surface:** `kernel/src/component/consumer.rs` :292
  `validate_declared_grants(&parsed, RIGHTS_ALL)?;` — sole call
  site (verified by grep); `RIGHTS_ALL` :69 `= 0x1F`; the rights
  mapper :157-178 emits only `RIGHTS_READ`/`RIGHTS_WRITE`
  combinations; the subset check itself is `validator.rs` :255-256
  `child_rights & !parent_rights`.
- **stream:** manifest validation — the F-16 rights-subset gate
  exists so a child can never declare more rights than its parent
  could supply; at boot the kernel is the parent and holds all
  rights, so `RIGHTS_ALL` is semantically the correct constant.
- **reach:** the gate contributes nothing at the only site that
  runs it: every reachable child-rights value is ⊆ `0x3` ⊆ `0x1F`,
  so `validate_rights_subset` returns `Ok` unconditionally. The
  hazard is forward-looking — a future DeriveFrom/delegation arm
  that supplies a *real* parent's rights must not copy the
  `RIGHTS_ALL` call shape, or the subset gate stays vacuous there
  too (the exact class F-16 was built to close).
- **bound analysis:** no authority consequence today — the
  component's minimal root cspace carries only its own self CNode
  + bootstrap Untyped regardless of what the manifest declared;
  the declaration is bookkeeping for the claim phase. Pure
  dead-gate residue: the check is written, wired, and inert.
- **severity + trigger sketch:** **note** — informational; fires
  only as a landmine for the delegation half when it lands.
- **owner suggestion:** either thread a real parent-rights
  parameter through `consume_and_spawn`/`consume_collection_
  and_spawn` when the DeriveFrom arm lands (the signature already
  anticipates it — only the constant is hardwired), or document
  at :292 that the kernel-parent site is definitionally total.
  Audit lane does not fix.

#### F-COMP-1-4 — the claim→broker bridge holds `PHASE2_BROKER` under `CAP_SPACE` and then locks `CLAIM_TABLES` inside `issue_dma_attachment`'s `owner_of` consults — a real, consistent, leaf-terminated `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` edge that the ownership contract ("the table's own mutex is a leaf", `ownership.rs` :9-15) never names (note — documentation gap only: the leaf property keeps it acyclic)

- **surface:** `kernel/src/cap/space.rs` :5126/:5211/:5239/
  :5544/:5713/:5828 — `PHASE2_BROKER.lock()` held inside
  `&mut CapSpace` methods (so under `CAP_SPACE`); → `broker.rs`
  :250-254 `crate::platform::ownership::owner_of(&id)` and
  `owner_of(&bound_device)` → `ownership.rs` :684
  `CLAIM_TABLES.lock()` — verified: every `CLAIM_TABLES` holder
  acquires nothing further (the leaf half of the contract is
  true); the doc :9-15 names only `CAP_SPACE` above the leaf.
- **stream:** the commissioned lock-ordering probe — the
  CAP_SPACE umbrella conventions document edges into leaf locks;
  the middle hop `PHASE2_BROKER → CLAIM_TABLES` is an edge class
  no doc names.
- **reach:** any `CAP_SPACE → PHASE2_BROKER` path that also takes
  `CLAIM_TABLES` mid-hold creates the edge — `issue_dma_attachment`
  does exactly that on every call. No deadlock today: the edge is
  one-directional and `CLAIM_TABLES` never acquires anything (leaf
  — verified across ownership.rs's whole impl), so no cycle can
  form; the risk is the undocumented edge itself — a future
  `CLAIM_TABLES`-holder that acquired `PHASE2_BROKER` would invert
  it silently.
- **bound analysis:** documentation-only; the ordering is
  consistent (broker-above-tables everywhere), the leaf property
  is real, and no reverse edge exists in the surface.
- **severity + trigger sketch:** **note** — contract amendment, no
  code defect.
- **owner suggestion:** extend `ownership.rs` :9-15 to name the
  `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` path explicitly so the
  leaf's callers-above set is complete on the record. Audit lane does not fix.

## C. Coverage matrix (surface × bound class — the ported-model surface)

| surface | bounds | arithmetic on peer fields | capability bookkeeping | lock-ordering | stale-record / provenance |
|---|---|---|---|---|---|
| `consumer.rs` spawn | name ≤64 :472/:595, `STACK_PAGES=4`, PMM+map+load each guarded | `STACK_TOP - 4*4096` :510 const; `stack_start + p*4096` :523 bounded | minimal roots only (self CNode + bootstrap Untyped) — no narrowing hole | PMM held *outside* map_page (documented self-deadlock avoided :506-509) | **F-COMP-1-1**: record armed :494 before load check :536; partial-failure leak; `create_user_thread` `alloc_slot().expect` unreachable-panic (252 slots vs ≤32 components) |
| `collection.rs` | count ≤32 :55, offsets strictly increasing :83-96, magic :98 | `HEADER_LEN + count*4` :66 bounded | n/a | none | n/a |
| `broker.rs` | issued_mmio capacity :371, `end ≤ 2^52` :356, DeviceTree<512> find_index | `checked_add` end :353, gen :129, epoch :323/:554 | per-device single grant; global non-overlap; declared-IRQ equality; epoch-bound tokens | PHASE2_BROKER→CLAIM_TABLES (F-COMP-1-4) | **F-COMP-1-2**: asymmetric attachment flags; else records retire, never resurrect |
| `ownership.rs` | MAX_OWNERSHIP_RECORDS=64, MAX_DEVICE_BINDINGS=256, capacity preflights | `allocate_generation` checked_add :671 | binding copy/rebind generation-exact; same-owner invariant enforced caller-side :2420-2445 | CLAIM_TABLES leaf :9-15 | grant rejects any record; release removes; tombstones correct |
| `device_tree.rs`/`iommu_wiring.rs`/`wiring.rs` | every register bounded + dedup; `segment<<8|joined` :741 bounded | `checked_add`/`checked_sub` throughout; `IommuUnitId` u32-safe | authored window delivered verbatim (`deliver_mmio`/`deliver_irq` declared equality) | JOINED_DMAR_UNITS→REPUBLISHED_UNIT_IR leaf-terminated :572-575 | republish overlay honest; honest-unknown defaults |
| `graph/builder/canonical/memory` | capacity representable u16 :22-28; MAX_NODES/RELATIONS in type | wrap-never-0 gen :108-115; checked_add interval :29-31 | n/a | none (plain data) | generation-exact staleness; sorted-canonical dedup |
| `adapters/*` | every walk length-gated pre-index; capacity errors typed | `absolute_u32_offset` checked; `header_end`/`send` bounds all verified | n/a | none | honest-unknown on skipped firmware records |
| `parse/validate/canonical/types` | source ≤32768 B, lines ≤1024, statements ≤32; all accumulators under asserted maxima | u16 sums bounded by formula asserts (6780/11005) | F-16 gate vacuous — **F-COMP-1-3** (parent_rights=RIGHTS_ALL) | none | canonical/fingerprint domain-separated |

## D. Reproduction notes

| finding | mechanism | anchors | severity | observability |
|---|---|---|---|---|
| F-COMP-1-1 | resources committed :481→:531; `register_vspace_record` armed :494 before `load_elf` :536; failure inside spawn returns `Err` → caller rollback iterates only `set.components` :703-715 → the failing component's vspace/cspace/record/frames never unwind; `main.rs` :1488-1493 logs and continues boot | `consumer.rs`:467-563,:494-502,:513-518,:528,:536-537,:540-550,:623-629,:703-715; `main.rs`:1488-1493 | **minor** — asymmetric rollback + record-armed-before-check; bounded leak on the resource-exhaustion fail path; no authority consequence | static — needs PMM-OOM/ELF-load fault injection mid-spawn (component-manifest feature path); the registered record survives as `Registered` for a phys that never ran |
| F-COMP-1-2 | `attachment_issued=false` :135 without `attachment_domain=None`; rollback :141-143 restores state+generation only → `(issued=false, domain=Some)` persists → :269 guard vetoes the "new token" :134 promises | `broker.rs`:134-135,:141-143,:224-262,:269-296,:311-326,:531-575 | **note** — latent today (bootstrap precedes claims); live on a claim-attached `Revoked→Provisioned` interleave | static |
| F-COMP-1-3 | sole call site passes `RIGHTS_ALL` (0x1F) :292/:69; `capability_request_to_rights` emits ⊆0x3 :157-178 → `child & !parent == 0` always | `consumer.rs`:69,:157-178,:189-213,:292; `validator.rs`:255-256 | **note** — correct semantics (kernel parent holds all), vacuous gate | static |
| F-COMP-1-4 | `PHASE2_BROKER.lock()` under CAP_SPACE `cap/space.rs`:5211 → `issue_dma_attachment` → `ownership::owner_of` `broker.rs`:250-254 → `CLAIM_TABLES.lock()` `ownership.rs`:684 — undocumented middle hop under the :9-15 contract | `cap/space.rs`:5126,:5211,:5239,:5544,:5713,:5828; `broker.rs`:250,:254; `ownership.rs`:9-15,:684 | **note** — consistent leaf-terminated edge, no cycle; documentation gap only | static |

Counts: 0 critical / 0 major / 1 minor / 3 notes.

## E. Findings summary

| id | severity | title shape |
|---|---|---|
| F-COMP-1-1 | **minor** | `spawn_component` has no internal rollback — vspace record armed before load check; partial-failure leaks vspace/cspace/record/frames; outer rollback covers only spawned components; documented residual overclaims the A1/A2 teardown |
| F-COMP-1-2 | note | `provision_device` clears `attachment_issued` but not `attachment_domain`; rollback restores neither — inconsistent pair on the ratified `Revoked→Provisioned` of a claim-attached device |
| F-COMP-1-3 | note | `validate_declared_grants(&parsed, RIGHTS_ALL)` — the F-16 rights-subset gate is vacuous at its only call site (mapped rights ⊆ `READ|WRITE` ⊆ `0x1F`) |
| F-COMP-1-4 | note | undocumented `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` edge — `issue_dma_attachment` takes the claim-table leaf under the broker hold |

## F. Context register (documented, sanctioned, bounded — not findings)

- **The `create_user_thread` slot panic**: `scheduler.rs` :1702
  `alloc_slot().expect("[SCHED] No free thread slots!")` can panic —
  but `MAX_THREADS=256` (slots 4..256, 252 usable) vs the spawn cap
  `MAX_COMPONENTS=32` — exhaustion requires 252 threads already
  allocated at boot; unreachable through this surface. Recorded, not
  filed.
- **The `DropBomb` panic** (`broker/session.rs` :41): intentional
  lifecycle-leak detector — "DriverSession dropped without being
  revoked" is the designed abort for a contract violation, never a
  reachable-path panic. Documented.
- **`spawn`'s PMM-then-map lock split** (`consumer.rs` :506-509): the
  comment's self-deadlock analysis is correct and the code honors it
  (allocate-all under PMM, drop, then map) — the lock discipline is
  documented at the site.
- **`revoke_device`'s refused-revoke session retirement**
  (`broker.rs` :528-531): a refused revoke still defuses+consumes the
  session — sanctioned as "the caller's handle is spent either way."
- **`dmar_scope_to_firmware` under-claiming type-2 scopes**
  (`wiring.rs` :590-599): the sub-hierarchy scope mints
  `Exact(bridge)` not a bus claim — the documented conservative
  posture (downstream → `Blocked`, fail-closed).
- **`authority.rs` CAS allocator + PROHIBITED gate**: domain ids are
  CAS-allocated (no reuse), `authorize` rejects the PROHIBITED range
  unconditionally (:562); `DmaDomainAuthority::new` verifies the
  token's domain binding — `DmaDomainError` "attachment token does
  not bind" is the sanctioned refusal.
- **Capability narrowing on handoff — verified clean**:
  `Capability::mint` (cap/capability.rs :449-499) masks rights
  (`self.rights ∩ new`), requires GRANT, refuses `Authority`
  unconditionally, and bounds IoPort/Interrupt badges to contained
  sub-ranges preserving the authored upper dword — a destination can
  never get strictly more than declared.
- **`issue_dma_attachment`'s same-owner claim admit** (`broker.rs`
  :243-262): the domain's `claim_binding` `(bound_device, bound_gen)`
  is checked against the bound device's *live* record AND the target
  device's live owner — the designed "same owner root" predicate, not
  same-device; a dead `bound_gen` refuses. Documented at :232-242.
- **Prior-fix families consulted and not re-filed**: F-MEM-1-*/REV,
  F-SCH-1-*/REV, F-39-2-*, F-LLM-1-*, the i1/i2 saga, F-VIRT-1-*/REV +
  virt-r1, F-ARCH-1-*/REV + arch-r1, F-BOOT-1-* (a-boot-corr in
  flight), F-CAP-1-*/REV, F-D3-1-*, F-SHELL-1-*, A-G1-*, F-ULIB-1-*
  (a-ulib-corr in flight), audit-vfs-1 — each checked where it
  touches the ported-model boundary (the register-before-check in
  `register_vspace_record` is the F-MEM-1-1 machinery family — the
  *record* semantics are F-MEM-REV's; the filing here is the
  component-side arm-before-check, not a re-report).
- **The `issue_dma_attachment` → `owner_of` twice pattern**
  (`broker.rs` :250-254): two `CLAIM_TABLES` acquisitions per call —
  consistent read (each locks, reads, drops); a TOCTOU between them
  is impossible to exploit because both predicates must hold under
  whichever generation is current at bind time, and `clear_`
  `dma_attachment` remains token-exact — the two reads name the same
  live-generation question.
- **`encoded_len_v2`/`v3` u16 accumulators**: bounded by the
  compile-time `MAX_FORMULA_SUM == MAX_CANONICAL_BINARY_V*_LEN`
  asserts (6780/11005 < u16::MAX) — verified per-field maxima
  (ComponentId 128, prerelease 32, DisplayName 96, entrypoint 192,
  service/component ids 128, provided ≤16, required ≤32,
  capability requests ≤32).

## G. Gaps (named honestly)

- **No in-image leg exercises F-COMP-1-1's leak**: the spawn path is
  `#[cfg(all(target_os = "none", feature = "component-manifest"))]`
  — it compiles only in the component-manifest boot profile, and the
  failure leg needs PMM/ELF-load fault injection mid-spawn; the
  defect is code-shape provable (asymmetric rollback reads
  `set.components` while the failure is inside `spawn_component`),
  not fabricated.
- **`create_user_thread`'s `expect`** is unreachable through the
  spawn surface (252 slots vs ≤32 components) — named in Context,
  not filed.
- **F-COMP-1-2's interleave is latent**: `provision_device` callers
  are all boot-time (`bootstrap_devices` :632, selftest); the claim
  path is post-boot. Today's ordering never runs provision on a
  claim-attached device — the inconsistency files as a latent defect
  for the ratified `Revoked→Provisioned` transition, honestly noted.
- **The `platform/adapters/` sweep is coverage-by-pattern**: all 24
  files were swept for unchecked indexing/arithmetic, with deep reads
  on the cursor/contract/semantic/composition/fragment cores and the
  DMAR/IVRS/MADT/DTB/MCFG walk sites; per-function line reads on
  `acpi_pci_device_routing`/`dtb_pci_*`/`pci_extended_capabilities`/
  `pci_device_routing` internals are sampled rather than exhaustive —
  every sampled indexing site was guarded.
- **cap/space.rs and syscall/mod.rs were consulted for reach only**
  (the claim→broker bridge anchors, the delegation gate, the
  PHASE2_BROKER hold sites) — their internals belong to prior lanes
  (F-CAP/F-SCH families); this lane files only in-surface anchors.
- **No `HOLD` required**: every finding's owner sits inside the
  audited surface (the consumer spawn path, the broker, or the
  ownership doc contract) — nothing blocks on code outside the read
  scope.

## H. Recommendations (corrective lane shapes)

- **F-COMP-1-1 → `corr/comp-spawn-rollback-1`**: give `spawn_component`
  an internal unwind chain mirroring A1/A2 in reverse order —
  on `create_user_thread`…`load_elf`…`map_page`…`pmm.allocate`
  failure: free any allocated stack frames, `destroy_vspace(vspace, 0)`
  (which retires the record), `destroy_cspace_handle(root_cap)`;
  on `register_vspace_record` failure destroy cspace + vspace; on
  `create_minimal_root_cspace` failure destroy vspace. Cheapest shape:
  a scoped `Result` + a `drop`-ordered cleanup block, so the function
  is internally transaction-complete and the outer loop's rollback
  stays "already-spawned only." Fix the :623-629 comment to stop
  claiming the residual is closed.
- **F-COMP-1-2 → fold into the same corrective**: `provision_device`
  should clear `attachment_domain` alongside `attachment_issued` at
  :135 (or refuse when `attachment_domain.is_some()` — decide the
  semantics: a re-provision either inherits or dissolves the
  attachment, and the comment at :134 should say which), and the
  :141-143 rollback should restore `attachment_issued` from a saved
  value.
- **F-COMP-1-3 → docs or signature**: either pass a real parent-rights
  parameter through `consume_and_spawn`/`consume_collection_and_spawn`
  when the DeriveFrom half lands (the function's contract already
  anticipates it — the arg is just hardwired today), or document at
  :292 that the kernel-parent call site is definitionally total and
  the gate's teeth live in the delegation path.
- **F-COMP-1-4 → doc-only**: extend `ownership.rs` :9-15's contract to
  name the `PHASE2_BROKER → CLAIM_TABLES` edge (and audit that nothing
  ever acquires `PHASE2_BROKER` or `CAP_SPACE` while holding
  `CLAIM_TABLES` — today nothing does; the leaf property makes the
  edge safe as long as it stays one-directional).
- **Suite note**: the F-COMP pins re-derive every anchor at whatever
  HEAD they run — corrective lanes land free of pin churn except where
  a fix changes a pinned line (same convention as prior cycles).

## I. Verdict

**`findings-filed` — 0 critical / 0 major / 1 minor / 3 notes.**

The ported model machinery is the most hardened surface audited to
date: the broker's grant arms are generation-exact, capacity-bounded,
and revocable with records that retire and never resurrect; the
ownership/binding tables are leaf-locked and exact; the device tree's
author/register gates are fail-closed with honest-unknown defaults;
the graph core carries generation-exact handles and transactional
builders; the firmware adapters bound every walk before every index;
and the component parse/validate/canonical stack is fuzz-hardened.
What survives is small-caliber: a spawn path whose five-step resource
commit has no unwind when a mid-step fails (the vspace record is even
armed before the ELF is loaded — the arm-before-check class), three
notes on broker flag asymmetry, a vacuous rights gate, and an
undocumented lock edge. No arm-before-check in the broker's own grant
paths (every `issued_*` flag sets only after all validation), no
authority escalation through cap copying (mint masks rights; the
same-owner binding invariant is enforced caller-side and the gate
rejects cross-root delegation), no arithmetic hole on peer fields.

The lane's HOLD discharges: `audit: cycle delivered —
findings-filed (0c/0M/1m/3n)`.
