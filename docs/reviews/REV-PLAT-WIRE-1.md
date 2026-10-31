# REV-PLAT-WIRE-1 — adversarial + fidelity review of corr plat-wire-1

Lane `review/plat-wire-1` (cut from `hoplite/parion-f1e092d0` tip
`f80b1a8b` — the merged tree carrying `plat-wire-1` at corrective
`443dda6c`). Reviewed corrective: `docs/corr/PLAT-WIRE-1.md`
(discharges F-PLAT-1-2 leg (a) — the deferred record-layer wire —
plus both plat-rev-1 residuals, verdict `findings-filed`
0c/0M/0m/2n). Review lane: findings are reported, never fixed — the
only edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_plat_wire_rev1.rs`), this report, one
`## U-ledger` row, and the sidecar
(`kernel/logs/solo-integration/plat-wire-rev-1.cmd.txt`).

Verdict: **REVISE** — 0c/0M/1m/3n (0 critical / 0 major / 1 minor /
3 nits)

The mechanism's core claim survives adversarial re-derivation: real
PCI capability evidence now gates the MSI-bind mint — the fabricated-
MSI class is witness-by-construction, not opt-in. The walk is
genuinely bounded (link validity checked before every dereference,
48-hop bound before the next-pointer advance), first-seen offsets
cannot be overwritten by a duplicated capability id, the join's
`PciMsi{bdf,0}` placeholder stays synthetic unless the same-scope
probe's observed offsets graduate it through the covers check, and
the census finds every fabricated MSI-class primary marked (3 of 3
sites), every `irq_sources` minting path accounted for, and every
reader bounded. One minor fidelity gap filed — a partial-walk
malformed list still graduates, invisible to the verdict journal —
plus three latent nits. Recount re-derives byte-exact at merged truth
(246 / 147,380 / 570 / 135).

## Findings

### F-PLAT-WIRE-REV-1-1 (minor) — a malformed list with observed offsets graduates as `Authored`; the journal cannot name it

`author_msi_one` (kernel/src/platform/iommu_wiring.rs:1100) returns
`MalformedList`/`CapabilityAbsent` only under the both-offsets-None
conjunction:

```rust
if probe.msi_offset.is_none() && probe.msix_offset.is_none() {
    return if probe.list_malformed {
        EndpointMsiVerdict::MalformedList
    } else {
        EndpointMsiVerdict::CapabilityAbsent
    };
}
```

A list whose walk broke on a malformed link or the hop bound BUT
observed an MSI or MSI-X cap header before the break falls through to
the author path and journals `Authored { msi, msix }` /
`AlreadyReal` — the malformed state is erased at the verdict layer.
The recorded evidence (`PciMsiCapabilityEvidence`,
device_tree.rs:168) carries only the two offset fields — no
`list_malformed` bit — so the record-level stamp cannot express
"absence unproven" to `declares_msi` or any later consumer.

Mechanism-wise the behavior is defensible — the pre-break offsets are
real config reads; a hostile tail cannot falsify an already-observed
cap header, and refusing it would not harden the door (the same
device could simply present a clean list). What does not survive
review is the *claim text*: the corr doc's "`Unprobed`/`MalformedList`/
`CapabilityAbsent` keep the synthetic marker" and the variant's own
doc ("cap state is unproven, so nothing is authored and the record
keeps its synthetic marker", iommu_wiring.rs:1050-1053) are
verbatim-true only for the both-None arm; the work order's "does NOT
produce a partial-offset stamp that graduates something" is false as
stated. The `[P-WIRE-MSI] probe` journal line does carry
`malformed={}` (main.rs:1150), so a careful reader can recover the
distinction — but the typed verdict cannot. Suggested fix direction
(NOT applied — review lane): a distinct verdict for
malformed-with-observed graduation, or a malformed carrier on
`PciMsiCapabilityEvidence`.

### F-PLAT-WIRE-REV-1-2 (nit, latent) — mutation precedes the fallible merge in two author arms

`author_msi_interrupt_source`'s different-source arm
(device_tree.rs:1652-1654) mutates before the only fallible step:

```rust
device.interrupt_source = source;
device.interrupt_source_synthetic = false;
device.resources.merge_msi_capability(evidence)?;   // <- may Err
```

and `author_msi_irq_source`'s synthetic-upgrade arm
(device_tree.rs:1693-1694) clears `existing.synthetic` before its
merge. A `merge_msi_capability` refusal propagates `Err` leaving a
half-graduated record: a real-looking non-synthetic primary or entry
with no merged stamp and no `INTERRUPT` bit. Sibling paths order
correctly — `push_evidence_irq_source` merges before pushing
(device_tree.rs:373-375) and arm 1 merges before unmarking
(:1639-1641).

Latent today on two counts: merge refusal requires a conflicting
pre-existing stamp, and no in-tree path authors one before the join
runs (`try_with_msi_capability`/`try_with_evidence_irq_source` have
zero kernel/src callers; production evidence derives from the single
probe). Even in the half-state `declares_msi` still refuses — the
stamp is absent — though `deliver_irq`'s synthetic-only check would
treat the swapped primary as declared (it has zero production
callers). Nit: the ordering is wrong-by-shape, unreachable today.

### F-PLAT-WIRE-REV-1-3 (nit) — `msi_evidence_covers` is kind+presence; neither author door binds the source's BDF

`msi_evidence_covers` (device_tree.rs:218-227) is exactly
kind+presence: `PciMsi` needs `msi_offset.is_some()`, `PciMsiX` needs
`msix_offset.is_some()`, `LegacyIsaLine` never. Two consequences the
task's strictness question resolves to "no":

- Evidence minted for source A satisfies a same-kind claim for
  source B on the same record — e.g. a `PciMsiX` entry stamped via
  `push_evidence_irq_source` leaves `msix_offset` set, which then
  satisfies the primary arm for a non-synthetic `PciMsiX` primary
  authored without evidence (via `PlatformDevice::new`, which stays
  opt-in by design). The stamp is per-record, not per-source.
- Neither `author_msi_interrupt_source` nor `author_msi_irq_source`
  checks the graduating source's `bdf` against the record's
  `DeviceId::Pci` — a caller could graduate record X's placeholder to
  a source naming device Y (X-kind evidence suffices).

Both are API-boundary residuals: the sole production caller derives
id, source, and evidence from one probe (`author_msi_one`,
iommu_wiring.rs:1107-1123), so in-tree usage is always matched. The
door's own comment names the granularity intentionally ("kind-level,
not per-index"). Nit: a `source.bdf == id.bdf` gate would close the
seam cheaply.

### F-PLAT-WIRE-REV-1-4 (nit, bookkeeping) — the F-PLAT-REV-1-1 frozen-residual pin is vacuous post-fix

`r_plat_rev1.rs`'s `axis2_unmarked_fabricated_primary_residual`
asserts `!st.contains("interrupt_source_synthetic")` — the fix's
marker is `with_synthetic_interrupt_source` (different token order),
so the pin now passes permanently regardless of whether the fix
regresses; it can only trip on an unrelated flag-name refactor in
boot_selftest.rs. Unlike the pci-r1-corr convention (residual pins
re-aimed/marked RESOLVED at fixed truth), this one was left encoding
the pre-fix state. The actual fix coverage does exist —
`r_plat_wire1`'s `f_plat_rev_1_1_selftest_primaries_marked_synthetic`
counts `.with_synthetic_interrupt_source()` = 2 — so the hole is pin
bookkeeping, not mechanism coverage.

## Adversarial axes

| Axis | Evidence | Verdict |
|------|----------|---------|
| Hostile cap-list walk | `read_capability_evidence` (ecam.rs:151-189): Status Cap-List gate precedes head read at `CAP_PTR_OFFSET`=0x34; `standard_cap_link_valid(pointer)` (0x40..=0xFC dword-aligned) precedes every `read_config_u32(entry, bdf, pointer)`; `hops >= MAX_STANDARD_CAP_HOPS`(48) precedes the next-pointer advance; `config_phys` bounds config offsets ≤ 0x0FFC. No infinite loop, no OOB | PASS |
| First-seen semantics | `is_none()` guards on both offsets — a duplicated MSI/MSI-X cap id cannot overwrite the first observed offset; a list repeating MSI at 0x40 then 0x60 stamps 0x40 | PASS |
| Malformed → partial stamp graduates? | The ecam stamp DOES retain pre-break offsets with `list_malformed=true`, and `author_msi_one` graduates them — F-PLAT-WIRE-REV-1-1 filed (fidelity/journal gap, mechanism defensible) | REVISE |
| Graduation scope | `author_msi_interrupt_source`: covers-check first, non-synthetic primary refuses `InvalidProperty`, only the synthetic placeholder can be re-sourced; `author_msi_irq_source`: synthetic upgrade / identical no-op / evidence push — sole producers are the two `author_msi_one` call sites (×2 each kernel-wide); `try_with_msi_capability`/`try_with_evidence_irq_source` zero callers | PASS |
| Sole non-synthetic entry path | `DeclaredInterruptSource::new(source,false)` exactly 1 site (`push_evidence_irq_source`); covers → capacity → dedup → merge → push, atomic; `push_irq_source` auto-marks MSI-class synthetic by construction | PASS |
| Flag-writer census | `interrupt_source_synthetic = ` exactly 3 kernel-wide (true-only setter + two graduation unmarks); `existing.synthetic = false` exactly 1; `merge_msi_capability` private with 6 call sites all inside evidence paths | PASS (with nit — ordering, F-2) |
| `EMPTY` partial-init leak | `DeclaredInterruptSource::EMPTY` = `LegacyIsaLine{0}` non-synthetic; every read is `irq_sources[..irq_count]`-bounded or through the public iterator; zero unbounded `.iter()` sites; `line != 0` exclusions hold | PASS |
| `declares_msi` strictness | Both arms `!synthetic && matches!(msi-class) && evidence.map(covers).unwrap_or(false)`; KindAbsent refuse precedes notification/alloc/route; cross-source-within-record + missing BDF gate = F-PLAT-WIRE-REV-1-3 | PASS (with nit) |
| Kind confusion | MSI-X evidence cannot satisfy a `PciMsi` claim (per-kind arms); no `list_malformed` on the stamp (folded into F-1) | PASS |
| Fabricated-source census | 3 `with_synthetic_interrupt_source()` sites = join placeholder + both selftest manifests — every fabricated `PciMsi{_,0}`/`PciMsiX` primary marked; the only other constructions are the author doors' evidence-derived declarations; `PlatformDevice::new` opt-in is documented verbatim in the corr doc | PASS |
| `enumerate_pci_semantics` boundary | Definition-only in the adapter (`enumerate_pci_semantics(` ×0 kernel/src — generic-param def cannot match the call needle); corr doc names the boundary verbatim (`PciConfigAccess` + `PlatformGraph` fragment composition); pin non-vacuous | PASS |
| Evasion census | `capabilities \|= INTERRUPT` sites: `author_irq_source` (real ISA declarations), the four author arms (post-merge), the dead adapter path (zero-caller); `merge_msi_capability` refusal paths verified atomic; no `attach_epoch` field exists; `non_isa_irq_count` counts only `!synthetic` MSI entries; `PlatformDevice::new` default `synthetic:false` is the documented primary-surface boundary | PASS |
| Journal + verdict honesty | `ENDPOINT_MSI_VERDICTS` Mutex<Vec> + `[P-WIRE-MSI]` ×3 (probe, topology-fail, author); `author_endpoint_msi` sibling inside `install_from_madt` pre-publish; probes only for DMAR type-1 endpoint scopes; pci-less twin returns empty → all Unprobed, marker kept | PASS (with F-1) |
| Fidelity | r_plat_wire1 needles re-derive at merged tip; recount mechanically re-derived: **246 files / 147,380 LoC / 570 unsafe / 135 asm!** — byte-exact; `as u16` pci/ = 21, platform/ = 12 | PASS |

## Per-finding verdicts

| Finding | Claim | Verdict |
|---------|-------|---------|
| F-PLAT-1-2 leg (a) | record-layer wire: real `capability_evidence` → probe → verdicts → evidence-gated door | **VERIFIED** — bounded walk, first-seen, sole-author graduation, both door arms evidence-gated; journal fidelity gap filed F-PLAT-WIRE-REV-1-1 |
| F-PLAT-REV-1-1 | both selftest `PciMsi{_,0}` primaries carry the witness | **VERIFIED** — `.with_synthetic_interrupt_source()` ×2 in boot_selftest; kernel-wide fabrication census clean (3/3 marked) |
| F-PLAT-REV-1-2 | `DeclaredInterruptSource{source,synthetic}` — auto-mark + sole evidence path + resolve returns the pair + merge unions/refuses | **VERIFIED** (with residual) — writer census closed at 3+1; ordering defect filed F-PLAT-WIRE-REV-1-2; covers strictness filed F-PLAT-WIRE-REV-1-3 |
| `enumerate_pci_semantics` | stays zero-caller, pinned, boundary named | **VERIFIED** — pin non-vacuous; doc names `PciConfigAccess`/`PlatformGraph` composition verbatim |
| Recount | 246 / 147,380 / 570 / 135 merged truth | **VERIFIED** — mechanical re-derivation byte-exact |

## Whitelist fallout (expected — `| plat-` is whitelisted, the successor lists are not)

`pub mod r_plat_wire_rev1;` at lib.rs END trips the six prior-lane
SUCCESSORS whitelists that admit `r_plat_rev1`/`r_plat_wire1` but not
this lane (`r_iommu_r1_corr`, `r_lo_rev1`, `r_pci_rev1`,
`r_pci_rev1_corr`, `r_urt_rev1`, `r_plat_rev1`) — recorded verbatim in
the sidecar; no prior pin was re-aimed by this lane. The
`| plat-wire-rev-1 |` ledger row lands clean: `| plat-` is
whitelisted in 93 FAMILIES lists.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — verbatim tail in sidecar
- `tools/check-abi-freeze.sh` — verbatim tail in sidecar
- `cargo check -p veridian-kernel` — verbatim tail in sidecar
- `cargo check -p veridian-kernel --features pci-program` — verbatim tail in sidecar
- Recount: 246/147,380/570/135 (mechanical, at `f80b1a8b`)

TCG-only evidence, never hardware.
