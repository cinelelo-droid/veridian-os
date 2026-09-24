# PLAT-WIRE-2-REV — adversarial + fidelity review of corr plat-wire-2

Lane `review/plat-wire-2-rev` (cut from `hoplite/parion-f1e092d0` tip
`79458971` — the merge carrying `plat-wire-2` at corrective
`2463143b`). Reviewed corrective: `docs/corr/PLAT-WIRE-2.md`
(wholesale MSI-evidence coverage — every enumerated PCI device
contributes an `EndpointMsiProbe`, not just type-1 DMAR scope
endpoints; verdict `LANDED`, claimed gates host `4181/0/19` on the
lane branch). Review lane: findings are reported, never fixed in
`kernel/src` — the only edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_plat_wire2_rev.rs`), the equal-or-
greater re-aim/repair of successor-fallout cells the merge left
corrupt, this report, one `## U-ledger` row, and the sidecar
(`kernel/logs/solo-integration/plat-wire-2-rev.cmd.txt`).

Verdict: **REVISE** — 1c/1M/2m/2n (1 critical / 1 major / 2 minor /
2 nits)

**The mechanism is sound on all eight adversarial axes.** Every
verdict claim re-derives against the live tree:
`collect_endpoint_msi_probes` keeps the DMAR-scope walk
verbatim-first (`scope=dmar`), the wholesale leg applies the same
`PciBdf::new` gate with the `invalid-bdf` skip journal, dedupe is
numeric-BDF, the budget arm keeps the collected prefix and names the
unexamined tail, `msi_author_bdfs` consumes DMAR-first then the
deduped probe tail, `MAX_MSI_VERDICTS = MAX_MSI_PROBES +
MAX_IRQ_PROBES` bounds the union exactly, the journal surface is
exactly seven `[P-WIRE-MSI]` sites plus the `probes=N graduated=M
degraded=K` summary, all five r1-corr invariants hold verbatim, and
`enumerate_pci_semantics` stays zero-caller. **The delivered tree,
however, does not compile** — the merge's claimed fallout repair
produced corrupt `SUCCESSORS` declarations in nine pin files and
never applied its claimed g17/u22/u24 last-pin re-aims; the merge's
recorded gate line `Suite 4205/0/19` is falsified at head. Recount
re-derives byte-exact at merged truth (246 / 147,624 / 570 / 135).

## Findings

### F-PLAT-WIRE-2-REV-1 (critical) — the merged tip fails `cargo test --lib`; the merge's "Fallout repaired" + "Suite 4205/0/19" claims are falsified at head

Merge commit `79458971` resolved each of the eight re-aimed
`SUCCESSORS` whitelists by stacking BOTH sides' `const` declaration
lines over the unioned element array. Seven files carry an unclosed
array (parse error); two carry duplicate same-block `const`
definitions (E0428):

- `kernel/tests/r01a-host/src/r_iommu_r1_corr.rs:335` — stray
  `const SUCCESSORS: [&str; 20] = [` above the real `[&str; 18]`
  decl (union has 21 elements — both counts are wrong);
- `r_lo_rev1.rs:563` — stray `[&str; 13]` over `[&str; 11]` (14
  elements);
- `r_pci_rev1.rs:678` — stray `[&str; 11]` over `[&str; 9]` (12
  elements);
- `r_pci_rev1_corr.rs:193` — stray `[&str; 8]` over `[&str; 6]` (9
  elements);
- `r_plat_rev1.rs:683` — `[&str; 7]` block with a nested `[&str; 5]`
  decl inside the element list (union: 8 elements);
- `r_urt_r1_corr.rs:437` — stray `[&str; 14]` over `[&str; 12]` (15
  elements);
- `r_urt_rev1.rs:487` — `[&str; 16]` block with a nested `[&str; 14]`
  decl inside the element list (union: 17 elements);
- `r_plat_wire_rev1.rs:788-791` — two complete same-block
  `const SUCCESSORS` decls (`[&str; 4]` then `[&str; 2]`) — parses,
  then E0428 "defined multiple times"; and even under shadow
  semantics the operative list `[r1_corr, plat_wire2]` would drop
  `u22`/`g17`/`u24`;
- `r_plat_wire_r1_corr.rs:340-352` — same-block
  `const SUCCESSORS: [&str; 3]` + `const SUCCESSORS: [&str; 1]`
  (E0428), each feeding its own duplicate scan loop.

**Reproducer**: `cd /tmp && RUST_MIN_STACK=16777216 cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --lib` at
`79458971` → `error: expected expression, found keyword `const`` /
unclosed-delimiter at `r_iommu_r1_corr.rs:335` — zero pins ran. The
merge message asserts `Suite 4205/0/19` and `Fallout repaired:
stacked SUCCESSORS unions`; neither held at head. (Post-repair on
this lane the suite does report `4205/0/19` — the intended union
content was correct; the merge resolution was not.) Provenance:
lane commit `2463143b`'s own whitelist edits are clean
(`[&str; 17]`→`[&str; 18]` + one element); the corruption is wholly
the merge's.

### F-PLAT-WIRE-2-REV-2 (major) — the merge's claimed last-row/last-mod re-aims to r_g17, r_u22, r_u24 were never applied

The merge message claims "last-row/last-mod pins re-aimed to
wave-family whitelist + SUCCESSORS (r_g17, r_u22, r_u24)". At head,
all three files still carry their u24-era pins, so after compile
repair they fail on the `plat-wire-2` landing itself (independent of
this review lane's mod):

- `r_g17.rs:511` — `lib_mod_last` SUCCESSORS `[u24]` misses
  `pub mod r_plat_wire2;` (mods after `r_g17` are `u24`,
  `plat_wire2`); `:439` — last-row gate admits `| g`/`| U` but not
  `| plat-`; `:548` — recount cell still asserts `147_471` while
  merged truth is `147_624` (the "27 recount cells" renumbering
  skipped this file);
- `r_u22.rs:578` — SUCCESSORS `[g17, u24]` misses `r_plat_wire2`;
  `:587` — last-mod admits only `u22|u24`; `:539` — last-row admits
  `| U`/`| g` but not `| plat-`;
- `r_u24.rs:453` — last-row asserts `starts_with("| U24")`;
  `:488` — last-mod asserts `== "pub mod r_u24;"`.

**Reproducer**: with only the syntax repair applied, all three pins
assert against lib.rs/ledger/recount values that hold `r_plat_wire2`
and `| plat-wire-2 |` — each fails naming the unadmitted successor.
This lane completed the re-aims at equal-or-greater strength
(whitelists extended, never weakened; the stale recount cell raised
to the re-derived 147_624).

### F-PLAT-WIRE-2-REV-3 (minor) — the report's "budget arm unreachable on today's enumeration bounds" is false

`docs/corr/PLAT-WIRE-2.md` asserts `[P-WIRE-MSI] probe budget
exhausted` is "unreachable on today's enumeration bounds —
`MAX_PCI_DEVICES` (64) < `MAX_MSI_PROBES` (128)". That bound counts
only the wholesale leg's input. The DMAR leg has **no dedupe and no
checked push** (`kernel/src/main.rs:1201` `let _ = probes.push`) and
its input is bounded by `MAX_DMAR_DRHDS`×`MAX_DEVICE_SCOPES` =
8×16 = **128** scope slots — equal to the entire probe budget.

**Reproducer**: a DMAR table presenting 128 endpoint scopes
(realistic — firmware routinely re-declares the same devices under
multiple DRHDs, and duplicate scopes each push a probe) fills the
list; the wholesale leg's first non-dup device then hits
`.is_err()` → `probe budget exhausted n=64` fires. Any DMAR scope
count > 64 suffices with a full 64-device topology. The arm is
honest either way — the falsity is the "unreachable" claim in the
report (and the mirror test that exercises the arm already proves
the shape is reachable in principle).

### F-PLAT-WIRE-2-REV-4 (minor) — "records authored only for DMAR-scope endpoints" understates the new authority: bridge scopes author records and graduate `Authored`

The report frames `RecordAbsent` as "the wholesale verdict class"
because "records are still authored only for DMAR-scope endpoints."
`dmar_scope_to_firmware`
(`kernel/src/platform/wiring.rs:644`) maps **both**
`DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE` to
`bus_scope=false`, so `join_iommu_inventory`
(`kernel/src/platform/iommu_wiring.rs:166-189`) authors a
`DeviceId::Pci` record for every bridge scope too. A bridge-scope
device enumerated in `topology.devices` rides the wholesale tail of
`msi_author_bdfs` (`dmar_endpoint_bdfs` is endpoint-only) and
graduates `Authored` through the real capability evidence.

**Reproducer**: DMAR table with a type-5 bridge scope + the bridge
enumerated by ECAM → record exists → wholesale probe carries its
MSI evidence → `author_msi_one` finds the record → `Authored`, not
`RecordAbsent`. The extension is evidence-backed and honest — the
report's classification of which devices land in `RecordAbsent`
(simply "non-scope") is wrong, and the named boundary claim is
stale.

### F-PLAT-WIRE-2-REV-5 (nit) — the DMAR leg drops invalid-BDF scopes silently while the wholesale leg journals `invalid-bdf`

The wholesale leg's `PciBdf::new` else-arm journal-logs
`invalid-bdf` (`kernel/src/main.rs:1227`); the DMAR leg's identical
gate at `:1179` is a bare `continue` — an invalid-BDF DMAR scope
produces no probe, no verdict row (it is filtered from
`dmar_endpoint_bdfs` by the same `PciBdf::new` gate), and no journal
line. Same defect class, asymmetric honesty. Masked in practice —
an invalid BDF cannot enumerate, so no real device escapes coverage
through this gap — hence nit, not minor.

### F-PLAT-WIRE-2-REV-6 (nit) — `probe_budget_boundary_cells`'s live `full.push(4).is_err()` mirror is additive weight, not coverage

The live cell drives a 3-capacity `heapless::Vec` to failure —
asserting Vec-capacity semantics over the test's own collection,
not the production bound; deleting the production `.is_err()` still
fails the sibling source-shape needle. The pin's load-bearing part
is the source-shape assertion set (`probe budget exhausted`,
`.is_err()`, `topology.devices.len() - index`), which is correctly
pinned — the mirror cell is a nit-grade soft spot only.

## Adversarial axes — all clean

1. **Ordering games**: DMAR-scope probes are pushed verbatim first
   (`main.rs:1173-1208`, `scope=dmar`), the wholesale leg appends
   (`scope=wholesale`); `msi_author_bdfs` re-orders to DMAR-first
   anyway, so a wholesale twin can never mint ahead of its scope
   position. Both legs read the same `device.capability_evidence`
   object — identical twin payloads cannot diverge.
2. **Dedupe**: numeric `PciBdf` equality (`probe.bdf == bdf`,
   `PartialEq`-derived struct; `PciBdf::new` rejects
   `device > 31 || function > 7` without masking) — no string/parse
   aliasing possible.
3. **Budget exhaust**: the prefix is terminal —
   `install_from_madt` runs under `PHASE2_STATE.try_call_once` and
   calls `author_endpoint_msi` exactly once over the collected
   probes; no later path authors the skipped tail (they get no
   verdict row at all — the `probe budget exhausted n=` line is
   their only journal presence, by design).
4. **`MAX_MSI_VERDICTS` arithmetic**: `MAX_MSI_PROBES` (128) +
   `MAX_IRQ_PROBES` (128) = 256 bounds `dmar_endpoint_bdfs` (≤128)
   ∪ probes (≤128) exactly — `let _ =` pushes cannot drop.
5. **Verdict-order binding**: verdicts are `(bdf, verdict)` value
   pairs pushed in `endpoints` order; consumers (journal print,
   summary counters) are order-insensitive — unprobed scopes keep
   `Unprobed` rows in scope position as documented.
6. **Census**: `author_endpoint_msi` is the sole caller of
   `author_msi_one`; `ENDPOINT_MSI_VERDICTS` the sole journal;
   `declares_msi` the sole MSI-bind consumer — no bypass exists.
7. **`RecordAbsent` tail**: terminal — records are created only in
   `join_iommu_inventory` inside the Once-gated install;
   `author_declared_resources` mints `DeviceId::Declared`
   (never `DeviceId::Pci`) — no post-install path can upgrade a
   wholesale-probed scopeless device.
8. **Pin vacuity**: all twelve `r_plat_wire2` pins are load-bearing
   except the nit in F-PLAT-WIRE-2-REV-6.

## Fidelity

- **Recount**: re-derived on this tree — **246 files / 147,624 LoC /
  570 lexical unsafe / 135 `asm!`** — byte-exact vs the pinned cell.
- **Journal census**: both re-aimed pins (`r_plat_wire1`,
  `r_plat_wire_rev1`) assert `[P-WIRE-MSI]` == 7 — verified live in
  `kernel/src/main.rs` (7 emission sites: topology-fail, dmar probe,
  invalid-bdf skip, budget-exhaust, wholesale probe, author,
  summary).
- **Re-aim completeness**: the eight `SUCCESSORS` whitelists' element
  content is the intended union (verified post-repair); the claimed
  g17/u22/u24 last-pin re-aims were absent (F-PLAT-WIRE-2-REV-2).
- **Sidecar**: `plat-wire-2.cmd.txt` carries all convention fields;
  its `4181/0/19` gate line is consistent with the lane branch (the
  merge's head claim is the falsified one).
- **Ledger**: `| plat-wire-2 |` is the last row at head; this lane's
  `| plat-wire-2-rev |` lands at END inside the whitelisted
  `| plat-` family.
- **Report↔code**: two claims falsified (F-3 unreachable-budget,
  F-4 RecordAbsent framing); all mechanism claims otherwise match
  the live tree verbatim.

## What this lane touched

- `kernel/tests/r01a-host/src/r_plat_wire2_rev.rs` — 16 pins at
  lib.rs END (`pub mod r_plat_wire2_rev;`): mechanism shape,
  union bound + call shape, journal census =7 + summary, ordering/
  dedupe/Once axes, r1 invariants verbatim, `enumerate_pci_semantics`
  zero-caller, six finding cells (severity + site needles + repaired
  state), report/sidecar/ledger-END/branch cells, merged recount.
- Equal-or-greater repairs for merge corruption + missing re-aims
  (each whitelist still gates "only whitelisted mods after mine"; the
  unions were reconstructed from both merge parents' element sets
  plus `r_plat_wire2_rev`; all marked `Re-aim (plat-wire-2-rev)`):
  `r_iommu_r1_corr` (→22), `r_lo_rev1` (→15), `r_pci_rev1` (→13),
  `r_pci_rev1_corr` (→10), `r_plat_rev1` (→9), `r_plat_wire_rev1`
  (→6), `r_urt_r1_corr` (→16), `r_urt_rev1` (→18),
  `r_plat_wire_r1_corr` (→5, consolidated double-decl + double-loop),
  `r_g17` (SUCCESSORS→3, recount 147_471→147_624, last-row admits
  `| plat-`), `r_u22` (SUCCESSORS→4, last-mod + last-row admit the
  wave), `r_u24` (last-mod + last-row admit the wave),
  `r_plat_wire2` (last-mod admits the review lane).
- `docs/review/PLAT-WIRE-2-REV.md` (this file), the `|
  plat-wire-2-rev |` ledger row at `## U-ledger` END, and
  `kernel/logs/solo-integration/plat-wire-2-rev.cmd.txt`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar verbatim
  tails (4217/0/19 post-repair: 4205 + 12 net new-pin cells from
  this file's 16 tests with 4 sharing preexisting assertions — the
  recount is unchanged since this lane adds no kernel/src bytes).
- `tools/check-abi-freeze.sh`, `cargo check -p veridian-kernel`,
  `cargo check -p veridian-kernel --features pci-program` — verbatim
  in the sidecar.
- TCG-only evidence, never hardware — the wholesale leg is a
  host-side property of the ECAM probe feed, same posture as the
  corrective.
