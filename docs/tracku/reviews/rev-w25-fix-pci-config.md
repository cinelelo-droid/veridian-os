# rev-w25-fix-pci-config -- hostile re-verification of the PCI-config heal

Lane `rev-w25-fix-pci-config`, branch `lane/rev-w25-fix-pci-config`,
cut from `wave1/integration` at the merge under review, `adaf5a7cf`
(the merge IS the review cut). Record-only: zero
kernel/src/shared/init/vmm_smoke/tools bytes authored.

## Chain under review

- Audit: `w25-audit-pci-config`, audit doc
  `docs/audits/AUDIT-PCI-CONFIG-W1.md`; findings
  `docs/tracku/reviews/w25-pci-config.md` (F-PCI-1..13; verdict
  0C/0M/6m/6n + 1 self-withdrawn).
- Heal: `w25-fix-pci-config`, PR #750, merge
  `adaf5a7cf2902f9e80dc2bfc4bd1aa53b3e5117d` (parents
  `c6079fd3f1ad10b903eebb68dfed275de83eb0fe` prior tip +
  `afde28881ea958308184b84b7e9957b81caf55d6` lane tip; the lane's own
  merge-base `4c59d264569185b0e92d4234617166dd7315e3d2`). Lane doc
  `docs/tracku/FIX_W25_PCI_CONFIG.md`; pin `r_fix_w25_pci_config.rs`;
  evidence `kernel/logs/fix-w25-pci-config/`; sidecar
  `fix-w25-pci-config.cmd.txt`. Heals claimed for F-PCI-1..6, 8, 10;
  F-PCI-7/9/11/12 ruled out of scope.

## VERDICT: CLEAN -- 0c / 0M / 0m / 1n

Every substantive claim re-derives at the merged tip on the bytes, not
the lane's word: the merge is a faithful union of the lane tip over the
prior integration tip (all eight non-union kernel/src files
byte-identical; cap/space.rs keeps every lane-added line under the
concurrent untyped-retype heal); all eight healed mechanisms are live
and carry the audited shapes; the four rulings stand on unchanged code;
the abi-freeze gate is honest (all 79 manifest-touching transitions
since `3bb2feb4a4e3` amendment-covered); the records surfaces are true.
One nit-class defect in the heal itself (F-PCFX-REV-1): the
`boot_resource_hints` deny-list build pushes candidates through a
`let _ =` swallow on a heapless Vec capped at the SAME bound
`register_phys_deny` fails closed on -- an over-capacity hint list
silently under-denies instead of failing the install, re-opening the
F-PCI-3 class on a conditional input.

## Hostile method (nothing trusted)

- **Merge identity** (evidence merge-fidelity.txt):
  `git log -1 --format=%P adaf5a7cf` = `c6079fd3f afde28881` -- the
  prior integration tip plus the lane tip, in that order. The lane's
  kernel/src delta vs its own base `4c59d2645` is exactly the declared
  grant: main.rs, cap/space.rs, iommu/intel_vtd.rs, pci/capchain.rs,
  pci/ecam.rs, platform/{device_tree,mod,wiring}.rs, virtio/handoff.rs
  (9 files) + records surfaces. Merge-vs-prior-tip kernel/src delta is
  the same nine files -- zero integrator edits outside the grant.
  Merge-vs-lane-tip kernel/src delta is EMPTY on eight files;
  cap/space.rs differs only by the concurrent untyped-retype union,
  and every `+`-line the lane added to space.rs (`git diff -U0
  4c59d2645 afde28881`) re-reads verbatim in the merged blob.
- **F-PCI-1 -- restore journaled** (fpci-healed-sites.txt): the probe
  window `collect_endpoint_bar_probes` (main.rs:910-1139, the
  `feature = "pci"` twin -- the `not(feature = "pci")` stub at
  :1144-1166 is probe-free by construction) folds all three restore
  writes into `restored` (`restored &= pci::ecam::write_config_u32(`
  at :1077 ROM, :1087 BAR-loop, :1095 COMMAND); `if !restored {`
  zeroes `masks` + `rom_mask` (:1102-1105, untrusted dwords ->
  BarUnsized/BarAbsent); the `[P32-MMIO] probe` serial marker journals
  `restored={}` (:1110). Zero `let _ = pci::ecam::write_config_u32(`
  swallows remain in the probe body; the per-slot `armed[index]`
  readback guard (F-PCI-1-4 comment :1030-1037) prevents a refused arm
  from decoding the un-armed original dword as a mask.
- **F-PCI-2 -- header gate on all three legs**: `header_type` reads
  dword[23:16] `& 0x7f` at HEADER_TYPE_DWORD_OFFSET 0x0C (:991-996);
  `bar_slots` = 6 / 2 / 0 on Ok(0x00)/Ok(0x01)/anything-else
  (:997-1001) -- the `_ => 0` arm covers BOTH unknown headers and
  `Err`; out-of-range slots zero-fill `bars[index] = 0` for
  `bar_slots..6` (:1002-1004); `rom_offset` is header-shaped
  Some(0x30)/Some(TYPE1_ROM_BAR_OFFSET = 0x38)/None (:1005-1009); arm,
  mask-read, and restore loops are all `for index in 0..bar_slots`
  (:1038, :1059, :1085); the entire write block sits under
  `if bar_slots > 0 || rom_offset.is_some()` (:1018) -- an unreadable
  header arms zero slots and writes nothing. ecam::read_bars keeps the
  enumeration's own `header_type & 0x7f` -> 6/2/0 rule (:199-203), so
  probe and enumeration agree on slot counts.
- **F-PCI-3 -- deny list authored AND consulted on both paths**:
  `boot_resource_hints` builds `phys_deny` (main.rs:1438-1527) from
  real memory-map regions (K::Usable | K::AcpiReclaimable | K::AcpiNvs
  :1447), kernel/stack span (info.kernel_phys_start :1464), both
  ramdisks (:1480-1481), `reserved_ranges` (:1493), and each MCFG
  ECAM span (`ecam.base_address` .. +`span << 20` :1504-1508).
  `PhysDenyWindow{start,end}` overlap is half-open correct
  (`window.phys() < self.end && self.start < window.end()`
  device_tree.rs:181-183); `register_phys_deny` (:1560-1575)
  is fail-closed: end<=start InvalidProperty, dedupe Ok(false),
  slot exhaustion DeviceCapacityExceeded. `author_mmio_window`
  (:1655-1697) consults the deny list at :1683
  (`.any(|deny| deny.overlaps(window))` -> InvalidMemoryOverlap)
  AFTER the record-overlap check; `author_bar_window`
  (iommu_wiring.rs:760-806) authors only through
  `tree.author_mmio_window(id, window)` (:789), so the BAR path is
  covered too -- a BAR decoding over RAM denies the grant on either
  route. Ordering: wiring.rs registers every hint
  (`state.device_tree.register_phys_deny(*deny)?` :939) BEFORE
  `author_declared_resources` (:945) and OUTSIDE the DMAR gate
  (:950) -- unconditional, `?` propagates, no authoring precedes it.
  Residual truncation semantics -> F-PCFX-REV-1.
- **F-PCI-4 -- STATUS preserved**: the probe's arm write masks
  `(command & 0xFFFF) & !COMMAND_MSE_BME` (:1026) and the restore
  writes `command & 0xFFFF` (:1099) -- both keep the STATUS high half
  (RW1C) out of the written dword. The whole main.rs has exactly six
  `pci::ecam::write_config_u32(` sites, all inside the gated probe
  (COMMAND-write, per-slot arm write, ROM arm write, three restore
  writes); no other write path touches COMMAND_DWORD_OFFSET (one
  read + two writes total). The door keeps its own
  `(current & 0xffff) & !mask` STATUS-preserving convention
  (ecam.rs:488).
- **F-PCI-5 -- unique claimant + honest cross-check**:
  `walk_upstream` (capchain.rs:451-588) collects claimants per hop and
  returns `ChainBreak` on `second.is_some()` (:467-478) -- a second
  device claiming the same secondary_bus is divergent, not
  first-match. `bridge_scope_claim` (intel_vtd.rs:327-417) refuses
  widening on empty path/truncated/missing hop/non-bridge/zero or
  inverted secondary range, and on the last hop runs the honest
  descendant check (:378-404): every enumerated same-segment function
  whose bus lands in `secondary..=subordinate` must chain to THIS
  bridge through unique claimants (`secondary_bus == Some(claimed_bus)`
  collected per hop, `(Some(parent), None)` required, `claimed_bus`
  advanced to the claimant's own bus, bounded by `MAX_CHAIN_HOPS` --
  now `pub(crate)` capchain.rs:78 for the reuse). A device chaining to
  a different bridge, an ambiguous claimant, or a dead end returns
  false -> `!honest` -> `return fallback` (exact Device scope). Not a
  tautology: the claimant relation is re-derived from
  `secondary_bus` over the whole topology, and a device under another
  bridge never reaches `parent.bdf == bdf`.
- **F-PCI-6 -- declared-count bound, fail-closed**:
  `interrupt_msi_bind` (space.rs:4891+) keeps the ABI `table_index >
  0x7FF` refuse (:4900) and adds `declared_limit`
  (:5029-5049): `claim_inventory_tree()` -> device resources ->
  `msi_capability()`, `.filter(|evidence| !evidence.list_malformed)`
  refuses malformed-list evidence wholesale; the read legs consult
  the evidence-named cap offsets via `door_cfg_read(bdf,
  u16::from(offset))` -- MSI MMC dword[19:17] -> `1u16 << n`
  (:5039), MSI-X dword[26:16] + 1 (:5046) -- matching the real PCIe
  layouts (MSI message control 2^N allocated vectors; MSI-X table
  size field is N-1). Unreadable or absent evidence unwraps to 0 or
  None, and `match declared_limit { Some(limit) if table_index <
  limit => {}, _ => Err(Invalid("MSI table index exceeds ...")) }`
  fails closed -- the `.ok()` on `door_cfg_read` degrades to count 0,
  never a permissive bound. The refusal precedes `msi_vector_alloc`
  (:5087), so no band slot or IRTE is minted on a refused bind. The
  evidence offsets are door-legal because
  `standard_cap_link_valid` bounds every linked cap to
  0x40..=0xFC dword-aligned (capchain.rs:215-217) -- the inventory
  could only have learned an offset that passed that gate.
- **F-PCI-8 -- BDF bound**: `config_phys` (ecam.rs:288-306) refuses
  `bdf.device >= 32 || bdf.function >= 8` with `EcamOverflow`
  (:297-298) before `bus_base` enters the phys math (:300+); the bound
  precedes arithmetic, not after.
- **F-PCI-10 -- dup-BDF refusal, both paths**: `register_device`
  (handoff.rs:189-211) scans `table.iter().flatten().any(|e| e.bdf ==
  bdf)` (:201) and returns `HandoffError::DuplicateBdf` (:202) BEFORE
  the free-slot scan. There is no slot-removal or re-admit API (Option
  slots are never cleared), so the pre-scan covers every slotted
  entry -- active or not -- strictly stronger than a live-slots-only
  check, and fail-closed in the correct direction.
- **Hostile falsification probes** (evidence hostile-probes.txt):
  (a) BAR-over-RAM authoring -- `author_bar_window` has no route
  around `author_mmio_window`; the deny consult fires on both.
  (b) header_type `Err` -- lands on `_ => 0`/`None` arms; the
  `bar_slots > 0 || rom_offset.is_some()` guard sees 0/None and
  writes nothing. (c) deny-ordering -- registration at wiring.rs:939
  precedes the first author at :945 unconditionally; no code path
  authors before :939 in `PHASE2_STATE.try_call_once`. (d)
  declared-limit `.ok()` permissive bound -- refuted above: `.ok()`
  only gates the read leg and degrades to 0/None -> refusal.
  (e) `restored = false` decode -- `!restored` zeroes masks+rom_mask
  before the probe is recorded; no later leg decodes stale masks.
  (f) index arithmetic -- `bar_slots..6` and `0..bar_slots` are
  invariant-bounded (bar_slots in {0,2,6} <= 6); `0x10 + index*4`
  stays <= 0x24 < 0x100; no underflow on u16. (g) abi-freeze
  amendment honesty -- `bash tools/check-abi-freeze.sh` at merged tip:
  all 79 manifest-touching transition(s) since latest gated manifest
  commit `3bb2feb4a4e3` are amendment-covered; the run prints one
  ambient internal FAIL line `@240cc1078e09` (evidence citation
  `decision A-IPC5-1-ABSOLUTE-DEADLINE.md | wording` does not resolve)
  then PASS on the same commit -- historical artifact, not this
  merge's marker; final verdict PASS (evidence gate-rerun.txt).
- **Rulings stand** (F-PCI-7/9/11/12, unchanged code): F-PCI-7 door
  walk->write pair (`door_msix_cap_offset` :508-538 bounded walk +
  `door_cfg_write_msix_mc` :546-552 mask-only `(current & !mask) |
  (value & mask)` RMW) unchanged; F-PCI-9 `decode_claim_target` still
  hardcodes segment 0 in `PciBdf::new(0, ...)` (space.rs:2149-2154,
  coverage limit honestly recorded); F-PCI-11 virtio vendor walk still
  `hops < 48` + `cap_ptr + 2 <= config_space.len()` in-dump bound
  (transport.rs:161); F-PCI-12 `push_device` still no-dedupe with the
  `truncated_devices` flag and `MAX_PCI_DEVICES = 64` bound
  (topology.rs:9,13-14,25-30) -- fail-closed direction as ruled.
- **Census re-derivations** (evidence censuses-rederived.txt): kernel/src
  loc 167,892 by `wc -l` convention (167,893 under the lane's wc_loc
  counting; both cells re-derive); audited 12-file scope = 3,739 lines,
  `return Err` = 59; `EndpointBarProbe {` = 14 sites tree-wide (13
  literal inits + the struct definition; the FIX doc's "14 sites" is
  live-true under that convention); the audit pin's re-aimed
  healed-state asserts all match merged-tip literals.
- **Records honesty** (evidence records-verified.txt): TRACK-U row
  `| w25-fix-pci-config |` present and honest; lib.rs x3 admits seated
  for `r_fix_w25_pci_config`; .gitignore negations live; sidecar
  verbatim tails re-derive; AUDIT_FINDINGS F-PCI-1..6/8/10 rows all
  attributed `w25-fix-pci-config | MERGED (PR #750)`, F-PCI-7/9/11/12
  `RULED (record)`; the FIX doc's per-finding claims match the code
  at merged tip except the one overstated contract recorded as
  F-PCFX-REV-1.

## Findings

- **F-PCFX-REV-1 (n)** -- deny-list hint build silently truncates:
  `boot_resource_hints` pushes every deny candidate through
  `let _ = phys_deny.push(PhysDenyWindow { start, end })`
  (main.rs:1451, :1473, :1486, :1495, :1506). `phys_deny` is a
  `heapless::Vec<_, MAX_PHYS_DENY_WINDOWS>` capped at 288
  (device_tree.rs:192) -- the SAME bound `register_phys_deny` fails
  closed on (`DeviceCapacityExceeded` :1571). The candidate set can
  exceed it honestly: up to 256 memory-map regions
  (MAX_MEMORY_MAP_ENTRIES = 256, shared/src/boot_info.rs:10) minus
  MMIO-class entries + kernel/stack + 2 ramdisks + up to 24
  `reserved_ranges` (boot_info.rs:171) + MCFG ECAM spans reaches 289+
  on a large but legitimate firmware map. On overflow the tail drops
  silently -- the MCFG ECAM spans, pushed LAST, drop first -- and the
  install proceeds with an under-deny list: a BAR decoding over a
  dropped span authors a real `MmioWindow` grant, re-opening the
  F-PCI-3 class under a conditional input. It also contradicts the
  heal's own stated contract ("a hint list exceeding it fails the
  install closed rather than silently under-denying",
  FIX_W25_PCI_CONFIG.md; `register_phys_deny` doc :1558). Severity
  (n): conditional trigger and fail-closed precedent for silent drops
  elsewhere (F-PCI-12 class), but the corrected state is cheap --
  propagate the push verdict (or pre-bound the candidate count) so an
  over-capacity map fails the install instead of under-denying. Pin
  `defect_n_pcfxrev1_phys_deny_push_swallow` asserts the corrected
  state (red until an integrator heal lands).

## Residuals

- F-PCI-7/9/11/12 remain RULED records; this lane verified the ruled
  shapes on the live bytes rather than re-litigating them.
- F-PCFX-REV-1's trigger needs a candidate count over 288; on the
  shipping map shapes the list fits and the mechanism is complete --
  the finding is an edge honesty gap, not a live hole on current
  inputs.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_fix_pci_config.rs` -- 13 green
re-derivation/bookkeeping pins + 1 expected-red `defect_n_pcfxrev1*`
pin asserting the corrected deny-build shape (red until the integrator
heals the truncation). TRACK-U END row `| w25-pci-config-rev |`;
lib.rs x3 (sorted MODS + pair-adjacent ROWS after `| w25-pci-config |`
+ END decl). Gates, verbatim tails, paired-suite attribution and
evidence pointers live in
`kernel/logs/solo-integration/rev-w25-fix-pci-config.cmd.txt` +
`kernel/logs/rev-w25-fix-pci-config/`.

## Corrective addendum (corr-w25-physdeny-swallow)

Findings closed by the corrective lane `corr-w25-physdeny-swallow`
(branched off the `wave1/integration` tip `28e5a5942` that carries
this review's merge). The findings above stand verbatim; this
section is append-only.

| id | status | closure |
| --- | --- | --- |
| F-PCFX-REV-1 | CLOSED | `boot_resource_hints` no longer swallows `phys_deny.push` verdicts: the five `let _ = phys_deny.push(...)` sites (main.rs) are replaced by a `push_deny` closure that maps the heapless overflow to `PlatformError::DeviceCapacityExceeded` -- the same typed error class `register_phys_deny` fails the install with -- and propagates it with `?`. The fn returns `Result<BootResourceHints, PlatformError>`; the `r02bi1_freeze_topology` caller matches the result and on `Err` prints `[PHASE2] platform manifest rejected error={:?}` + `return;`, the identical no-install behavior an install-time `Err` produces. A candidate map over `MAX_PHYS_DENY_WINDOWS` now fails the install closed instead of silently under-denying. |

Defect pins: `r_rev_w25_fix_pci_config::defect_n_pcfxrev1_phys_deny_push_swallow` asserts the corrected state and is expected green at this lane's head (integrator re-verifies post-merge); the corr pin `r_corr_w25_physdeny_swallow::corr_pcfxrev1_deny_push_propagates` re-derives the healed literals host-side and `corr_pcfxrev1_overflow_model` drives the contract on a real `heapless::Vec<_, 288>` (288 accepted, the 289th propagates the typed overflow).
