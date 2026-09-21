# REVIEW-INTERNAL-PHASE33 — 2026-09-21 (33-rev)

**Verdict: SOUND** — 0 critical / 0 major / 2 minor / 4 notes.

Phase 33's evidence claims hold up under the committed artifacts: every
spot-checked marker exists verbatim in the raw r33-4/r33-4v/r33-4b logs
under both intremap postures and both `pt`/`ptvblk` profiles (N=3 each),
the attach progression is recorded honestly — `VirtioDevice entry not
found` → `…IRTE precondition` → issuance-bridged → `re-point 00:03.0
2→3 refused (not quiesced)`, never inflated to `attach=Ok` — the r33-k
record is run-ready with K-pending self-labels and the boot-attachment
carry verbatim, the H pins are substantive and pass (2109/0/19 + 19
doctests re-verified this review), and the diff stays inside the
declared lanes. The two minors are latent defects on inputs outside the
committed fixtures; neither blocks the exit gate. The review adds no
code and changes no evidence.

## Findings

### m-33-1 (minor) — `device_claim`'s plan tail silently drops Interrupt/DeviceDma/DeviceHandle on a 74–76-page record

`kernel/src/cap/space.rs:2709-2724` — the per-page IoMem pushes fail the
whole claim on plan-capacity exhaustion (`plan.push(...).map_err(|_|
ClaimError::Failed)?`), but the tail pushes are `let _ =
plan.push(ClaimSlot::Interrupt{..})` / `Authority(DeviceDma)` /
`DeviceHandle` — silently ignored when the plan is full. A record whose
declared mmio pages land in the band `74..=76` fills
`MAX_CLAIM_WINDOW`-capacity on IoMem alone (or leaves <3 slots for the
tail: `mmio + irq_count + has_dma + 1 > 76` while `mmio ≤ 76`), so the
claim **succeeds** with an install set missing its Interrupt /
DEVICE_DMA / device handle — exactly the "silently truncated install
set" the doc comment at :2690 rules out, and DDENV's
`device_window_len` keeps promising `handle@base+len-1` where nothing
was minted. Named bound `MAX_CLAIM_IOMEM_PAGES=72` is also not itself
enforced — a 73-page record installs completely (73 ≤ 76−3), so the
comment's "exceed 72 is terminally unsatisfiable" is off by the tail
width. Unreachable on the committed fixtures (the real program is 68+3
= 71); reachable once an authored inventory declares a ≥296 KiB window.

*Corrective shape:* propagate `?` on the three tail pushes (fail the
whole claim — preserves all-or-nothing), or preflight `mmio_pages +
irq_count + dma + 1 > MAX_CLAIM_WINDOW` explicitly before the
generation burn; either way make the named 72-page budget real or
rename it. One H pin: a `tree_with_window` record at 76 pages asserts
`Err(ClaimError::Failed)` with no caps minted.

### m-33-2 (minor) — `walk_upstream` transits a PCIe→PCI bridge; a conventional-PCI endpoint below it gets `TranslatedPort` though same-bus P2P bypasses the IOMMU

`kernel/src/pci/capchain.rs:473-476` — devtypes 5/7/8 are transit hops.
For an endpoint on the conventional bus below a `DEVTYPE_PCIE_TO_PCI_BRIDGE`
(7), the walk continues upstream and typically terminates at a root
port → `TranslatedPort` + `p2p: Some(true)`. Conventional-PCI peers on
that secondary bus complete P2P below the bridge without touching the
PCIe fabric — untranslated — and `peer_group` (multifunction-only,
same seg/bus/dev) never clusters distinct devices on the conventional
bus, so nothing else blocks. The overclaim is *live*, not masked: the
conventional endpoint's own `unsafe_*` set resolves `ALL_INACTIVE`
(`Devtype::Absent` arm — honest per-field: a conventional device has no
PCIe unsafe caps), so the §6.5 gates pass and the device is claimable.
Unreachable on the q35 fixture (all devices hang off the root complex;
no conventional PCI present) — a real-hardware shape only.

*Corrective shape:* when the walk transits a devtype-7 (or 8) bridge,
stop with `UntranslatedPort{at: bridge_bdf}` + `p2p: None` — the
conventional segment below it is unmediated — or carry a
`ConventionalSegment` marker in `Sec65Evidence` the assignment maps to
`downstream_port_translates_p2p: false`. One H pin: endpoint on bus 1
behind a synthesized devtype-7 bridge → `UntranslatedPort`.

### n-33-1 (note) — Ledger 33.5 row records `2101/0/19`; HEAD measures `2109/0/19`

`PLAN-PHASE33.md` row 33.5 — the recorded suite count predates the
row's own pin file: r33_5 adds 8 tests (2091 + 10 r33_4b + 8 r33_5 =
2109, re-measured at af06d94). The sidecar
`kernel/logs/solo-integration/r33-5-sweep.cmd.txt` records the correct
2109 — the ledger cell is the stale artifact, not the evidence.

*Corrective shape:* status-tail amend of the row to 2109, or record the
count-at-commit convention once.

### n-33-2 (note) — `Revoked` arm of the 33.4b bridge is unpinned; "byte-identical" teardown phrasing

`kernel/src/platform/broker/broker.rs` (the `Unprovisioned|Revoked`
claim-admission arm) — r33_4b pins every `Unprovisioned` edge
(stale-gen, foreign-owner, unbound domain, unclaimed device,
Failed-terminal, single-issuance + scoped clear + epoch bump) but no
test drives a device to `Revoked` (provision→activate→revoke) while
claimed; the arm's logic is shared so the risk is low, the pin is the
gap. Separately, ledger 33.4's "teardown order byte-identical": the
`pt teardown order=` line is byte-identical across all 11 committed
33.4/4v/4b runs (md5-verified) and the ordering template is the r32-6
one, but the literal line differs from r32-6's record (relocated
`F@0x74..0x76`, 32 I-leaves) — the bare phrase reads stronger than the
fact.

*Corrective shape:* one r33_4b pin driving `Failed`-adjacent `Revoked`
+ live claim → issue allowed. No code change for the phrasing.

### n-33-3 (note) — BAR mask-probe arms all-ones without masking `COMMAND.MSE/BME`; journal saturations

`kernel/src/main.rs` `collect_endpoint_bar_probes` — the arm writes
`0xFFFF_FFFF` to each BAR dword then restores unconditionally; the
write/read path can only fail via `config_phys` (structurally
infallible for in-range BAR offsets on a covered bus), so the
die-mid-arm hazard is dead on this topology. The residual exposure is
window-not-crash: the collection runs pre-publish before any
decoder-dependent traffic, but on firmware that left BARs decoded
(SeaBIOS does program+MSE on boot) the armed dword is observable inside
the BAR's real extent for the probe's duration. Also, `bar_extent`'s
`pages` and `device_window_len` saturate `u32::MAX` on >16 TiB
extents — journal-label precision only, no decision consumes the
saturated value.

*Corrective shape:* mask `COMMAND.MSE|BME` around the arm-and-restore
(or record the pre-decode assumption in the collector's doc header);
mark saturated journal fields explicitly.

### n-33-4 (note) — `pt_leg` `inventory_mmio` lookup fails open to `u32::MAX`

`vmm_smoke/src/pt_leg.rs:597-601` — a BAR whose decoded base has no
`inventory_mmio` entry at `phys_base == base` gets `bound =
u32::MAX`, so the consecutive-page walk binds every claimed window at
or after `base` into the BAR's advertised extent — a stale or foreign
DDENV record silently *widens* the shadow's claim. Unreachable under
honest authoring (the kernel authors windows from the same BAR dwords
the shadow decodes, so the entry always exists); the fail direction on
the mismatch is the wrong side.

*Corrective shape:* `unwrap_or(0)` (no inventory entry → no span) or an
explicit mismatch verdict printed before the walk.

## Axis ledger

1. **Evidence-class fidelity — PASS (n-33-1).** Every claimed marker
   exists verbatim: `P33-CHAIN probe/author … RootComplexIntegrated` for
   all 7 inventory BDFs; DDENV `dev=0x1000 gen=2 mmio=68` with the
   per-page slot map 40..107 + `irq=11@108 dma@109 handle@110`;
   `hidden=2 excised@0x0xd0 excised@0x0xa0`; `leaves=32`; e1000 attach
   `VirtioDevice entry not found` + `rc=…f8` both postures; vblk
   `interrupt remapping is a precondition…` `rc=…f9` (IR-off);
   `[P33-ATTACH] refused … lifecycle=Some(Unprovisioned)` (diag);
   post-bridge `authorized guest-candidate domain id=3` → `IRTE
   programmed+IEC` → `re-point bdf=0000:00:03.0 2→3 refused (not
   quiesced)` → `IRTE cleared` → `VT-d unit failed its enable guards`
   `rc=…f8` (×3) — no `attach=Ok` anywhere; `re-claim gen=3`/`gen=4`;
   `teardown order` md5-identical across all 11 runs; every `cmd.txt`
   records `iter*_marker_chains=present_in_order` + `exit_status=0`
   (iterations exit 124 = the bounded-run timeout, runner-enforced).
   K legs self-label "nothing in this file is evidence". The only drift
   is the ledger's own suite count (n-33-1).
2. **Walk correctness — PASS (m-33-2).** Verdict classes map 1:1 onto
   `IommuAssignmentInput` (`assignment()`); `FAIL_CLOSED` on
   unprobed/absent records preserved — the literal at
   `device_tree.rs` `Sec65Assignment::FAIL_CLOSED` is byte-identical to
   the pre-33.1 constants and pinned by
   `r33_1::claim_input_unprobed_keeps_fail_closed` (asserts FAIL_CLOSED
   + `Blocked(DownstreamPortNoP2pTranslation)`); `peer_group` is
   multifunction-only (same seg/bus/dev sibling functions); hop bounds
   (48 standard / 64 ext + 256-entry visited-set / 8 upstream) make
   nontermination impossible; malformed caps → UNKNOWN, never
   fabricated-absent. The devtype-7 transit overclaim is m-33-2.
3. **Claim restrict lift — PASS (m-33-1).** `len % 4096` at declaration
   (`MmioWindow::new` refuses zero-len `EmptyInterval`, non-multiple and
   unaligned `InvalidProperty` — pinned); `phys + len` bounded at
   construction so per-page bases can't wrap; frames-registry preflight
   sums `len/4096`; over-budget whole-claim refuse pinned (80 pages →
   `Failed`, nothing minted, no surviving anchor). The tail-drop hole
   is m-33-1.
4. **Curated shadow honesty — PASS.** Excision rewires the chain
   correctly (CAP_PTR→0xC8 PM, PM.next→0xE0 PCI_EXP, PCI_EXP.next→0 —
   pinned); `hidden[]` CapHidden journal `[0xD0,0xF0]`; excised dwords
   still read real (0x0080E005/0x00000011) and guest writes drop
   `Excised` counted (pin: 4 writes → count 4, never reach a door);
   PCI_EXP real-and-read-only; BAR1/BAR3 read all-zero + writes
   `Excised` while `bar_base()` keeps real evidence; BAR2 I/O served
   real RO + `IoBarUnmirrored` at the mirror; `declared_len` consistent
   shadow↔DDENV — the `phys_base`-keyed bound at `pt_leg.rs:597` stops
   BAR3's abutting pages merging into BAR0's extent (pinned:
   phys-contiguous BAR3 advertised 36 → `OutsideAperture` bound → 32
   leaves). Walk overflow → `truncated`, no dangling next pointer
   (splice rewrites each kept cap's next; last→0).
5. **Slot relocation — PASS.** Child window 40..110 vs relocated
   112/113 + 115–119 + vblk 120–126: disjointness pinned by
   `r33_4_relocated_band_disjointness` + source pins
   (`child_i2d_slot: 112`, `record_id == 0x1000` lookup,
   `!requests.last()`, `base_slot: 120`); init-side doorbells stay on
   init's own band (494/495 — different CSpace, not a stale ref);
   teardown `F@0x74..0x76` is the runner-pinned literal; no stray
   48–55 references in pt code.
6. **Attach bridge — PASS (n-33-2).** Stale-generation refused
   (`owner_of` is live-only + `live_gen == bound_gen` — pinned);
   foreign-owner refused (pinned); unbound domain and unclaimed device
   refused (pinned); `Failed` terminal (pinned); same-owner
   cross-device and self-bound admit (pinned — the ptvblk shape);
   single-issuance + token-scoped clear + epoch bump preserved
   (pinned); the non-claim path (`Provisioned/Bound/Active` + §6.6 +
   F-10) is diff-verbatim with pins asserting it. TCG verdict matches
   the pins: pre-bridge `InvalidStateTransition lifecycle=Unprovisioned`
   verbatim, post-bridge the door reaches the real re-point gate.
   `Revoked`-arm pin gap is n-33-2.
7. **`git diff --stat` vs plan scope — PASS.** `git diff --stat
   dde1019~1 af06d94` — 78 files, all inside declared lanes
   (`pci/capchain.rs` + `ecam` reader; `platform/{wiring,iommu_wiring,
   device_tree,ownership,broker}`; `cap/space.rs`; `main.rs`
   collectors; `vmm_smoke/src/pt*`; `init/{loader.rs,Cargo.toml}`;
   `shared/{ddenv,inventory}`; tests; logs; runner; plan; doc status
   tails). The flagged in-lane items are exactly what was reported:
   `pt_choreo_thread` finds the e1000 request by `record_id == 0x1000`
   (the `requests.last()` wrong-anchor under ptvblk — commit-message
   disclosed + source-pinned), `ClaimSet.inventory_mmio` is the
   declared bound. `ioapic.rs`/`bookkeep.rs`/`teardown.rs` untouched.
   Fixture updates to r24_3/r24_6a/r24_8a/r26_5/r27_6/r32_2/r32_3 are
   the disclosed `masks` field + whole-extent refactors (r32_2's
   `memory_bar_authors_first_four_pages` → `…_whole_extent` is the
   honest rename). `docs/ring0/` edits are labeled status-only appends;
   no normative text changed.
8. **r33-k record — PASS.** 1252-line NOTES.md: r30-k K-1..K5 +
   31-K1..31-K6 carried verbatim with per-leg 33.5 deltas + §9.5
   currency note; 32-K1..K5 promoted into the exit-criteria set
   verbatim; 33-K1..K3 executable-shaped (invocation, expected
   evidence, verdict rule each); every leg K-pending self-labeled; the
   attach-under-K prerequisite recorded verbatim matching the committed
   r33-4b log lines and binding on every attach leg ("no `attach=Ok`
   before Phase 34"); the n-32-1/n-32-2 conventions recorded; the
   runner delta names the QEMU-6.2 `dma-translation` probe rule.
9. **Adversarial surface — PASS with findings.** `read_config_dword`
   gated `≤0x0ffc` + aligned via `config_phys`; ext-cap walk has a
   visited-set indexed `pointer/4` + 64-hop bound; standard walk 48-hop
   bounded (no visited set needed — the bound terminates); mask-probe
   restore unconditional (die-mid-arm structurally impossible);
   `bar_extent` zero-mask → `BarUnsized`, u64-top/base-past-last-page →
   `BarRangeOverflow` (all pinned in r33_2); excised-cap writes counted
   `Excised` never forwarded; `PT_CURATED_BARS` vs shadow consistent
   (curated mem BARs get `declared_len=0` → zeroed; I/O BAR exempt from
   excision, served RO). Findings landed: m-33-1, m-33-2, n-33-3,
   n-33-4.
10. **Claim→broker admit edges — PASS.** Racing claims on one device
    serialize at `device_claim` (`DEVICE_CLAIMED` — verbatim in every
    committed log); teardown→re-claim vs in-flight attach is
    fail-closed twice over: a domain referencing the claim holds it
    `Indeterminate` (`owner_of` → `None` → refuse) and a landed
    re-claim bumps the generation so `bound_gen` is stale → refuse;
    vmm exit with an attached device is unchanged — the bridge does not
    touch §6.6 issuance bookkeeping or the F-10 scoped clear; domain
    teardown frees `claim_binding` with the domain.

## Dead axes (checked, nothing to record)

- Chain-walk nontermination — three independent bounds
  (`MAX_STANDARD_CAP_HOPS`, `MAX_EXT_CAP_HOPS` + visited-set,
  `MAX_CHAIN_HOPS`); a self-referential `secondary_bus` pair resolves
  in ≤8 hops to `ChainBreak`.
- Claim arithmetic wrap — `phys+len` bounded at `MmioWindow::new`;
  `len/4096` can't truncate (window len ≤ authored extent ≤ u64, pages
  ≤76 exercised); DDENV `device_window_len` is saturating-u16 but the
  claim plan cap (76) refuses first.
- Spec-band collisions — child bands 112–126 vs anchors 445+/init
  490+ disjoint by audit; the `anchor-in-window` self-claim corner is
  checked in `device_claim`.
- BAR probe death mid-arm — `config_phys` is infallible for in-range
  BAR offsets on a covered bus; restore is unconditional and not gated
  on `armed`.
- `vendor == 0x0000` dump — unreachable (topology entries come from
  enumeration, where the vendor was sane); even a dead slot walks to a
  defensible verdict.
- The e1000 attach refusal upstream of §6.5 — verified the real path
  (`VirtioDevice entry not found` at handoff resolution), not a
  fabricated `Blocked` — the §6.5 evidence is consumed on the claim
  arm, where it does gate (FAIL_CLOSED pins).

## Exit recommendation

Close Phase 33 at P33-R7: **SOUND**. Carry m-33-1 (claim-tail silent
drop) and m-33-2 (conventional-PCI transit overclaim) into the Phase-34
residual list — both are one-pin fixes beside this phase's own pin
files; the notes are bookkeeping/convention items — the ledger count
drift can be amended in the same sweep. Host suite unchanged by this
review (doc-only): 2109/0/19 + 19 doctests, before and after.
