# REVIEW: w17-userspace-bind (hostile independent review)

Lane: `rev-w17-userspace-bind` (branch `rev/w17-userspace-bind`)
Subject: `feat/w17-userspace-bind`, PR #242, impl head
`acb2fecc9` over base `58183d6ad`, merged at `29173d78c`
(first parent `8afd2f86b`).
Docs under review: `docs/tracku/W17_USERSPACE_BIND.md`, the
`| w17-userspace-bind |` TRACK-U row, sidecar
`kernel/logs/solo-integration/w17-userspace-bind.cmd.txt`.
Canonical log under review:
`kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log`.
Scope: read-only on production files and lane files; every claim
re-derived independently from source and committed artifacts.

## Verdict: SOUND -- 0c / 0M / 0m / 3n

The milestone-grade claim -- the first virtio bind closed
end-to-end -- re-derives in full: the DSDT's `Device(PCI0)` is
valid compiled AML hand-decoded byte-for-byte (`PNP0A03`, honest
`_CRS`, `_PRT` absent), the pre-fix zero-`pci_dev` mechanism is
corroborated by two committed pre-fix logs (`cfc_wr=0`), the
ipi-before-due pick is honest arbitration (single-slot latch,
pick/consume order consistent, no pinned invariant violated,
`due` cannot starve), the canonical log carries every verbatim
chain line and census tail at the pinned sha256, the named
bounds are all honest, and the claimed 10 expected-red fails are
exactly the observed lane-attributable set, each drift-class.
The three notes are evidence-provenance and doc-precision
bounds, none chargeable: one merge-time comment union-drop
(integrator-owned), one misattributed config source, one
uncommitted-probe evidence citation of the accepted class.

## Verified claims (independent re-derivation)

### C-1 PCI0 DSDT: bytes, honesty, and the pre-fix mechanism -- SOUND

`vmm_smoke/src/boot/acpi.rs` `DSDT_AML: [u8; 155]` decoded
byte-for-byte against the AML grammar (PkgLength counts its own
field bytes; verified against the prior 7-byte stub's identical
encoding scheme):

- `0x10` ScopeOp, PkgLength 154, name `_SB_` (no `0x5C` RootChar
  prefix -- semantically the root scope, the encoding a compiler
  emits for `Scope(\_SB_)`).
- `0x5B 0x82` DeviceOp, PkgLength 146, name `PCI0`.
- `_HID` = DWordConst `0x0C 0x41 0xD0 0x0A 0x03` = EisaId
  `PNP0A03` -- the PCI host-bridge ID, not `PNP0A08`
  (PCIe/ECAM). The byte `0x41D00A08` appears nowhere.
- `_UID`, `_BBN`, `_SEG` each = `0x00` (ZeroOp) -- as claimed.
- `_CRS` = BufferOp, PkgLength 106, buffer size 102, holding
  exactly five resource descriptors + EndTag `0x79 0x00`:
  WordBusNumber `[0x0, 0xFF]` (len `0x100`), WordIO
  `[0x0, 0xCF7]` (len `0xCF8`), WordIO `[0xD00, 0xFFFF]` (len
  `0xF300`), DWordMemory `[0xA0000, 0xBFFFF]`, DWordMemory
  `[0x100000, 0x3FFFFFFF]`. All nested PkgLengths are
  self-consistent. The IO windows correctly hole the
  `0xCF8`/`0xCFC` config mechanism -- an honest _CRS for a
  conf1-only bridge; no MCFG/ECAM window claimed anywhere.
- `_PRT` absent -- honest: `vmm_smoke/src/virtio/pci.rs`
  `cfg[CFG_IRQ_PIN] = 0`, so no INTx routing exists to describe.
- `XSDT` emits `{FADT, MADT, HPET}` -- no MCFG table either; the
  no-ECAM story is consistent at every layer.
- Layout: DSDT at band_base+0x500, HPET at +0x600,
  `DSDT_LEN = 36 + 155 = 191 <= 0x100` slot -- fits.

The "iasl-compiled" attribute is not byte-verifiable (no iasl in
this environment), but the blob is well-formed compiled AML with
canonical encodings; the substance -- a `Device(PCI0)` the guest
`acpi_pci_root` driver attaches -- is verified by the log.

Pre-fix mechanism, independently proven from committed logs:
`pci_acpi_init` succeeds (ACPI present, empty scope) ->
`pci_legacy_init`/`pcibios_scan_root` skipped -> zero `pci_dev`
registered. The pre-fix carriers' own censuses show it:
`w18-starve-bound` `w13 pci done: cf8_wr=55 cf8_rd=2 cfc_wr=0
cfc_rd=52 absent=31` and `w17-clean-reboot` /
`w17-cfg-decode-garbage` `cf8_wr=87 cfc_wr=0 cfc_rd=84 absent=59`
-- an ID-only probe that never wrote a config register. Post-fix
canonical: `cf8_wr=908 cfc_wr=109 cfc_rd=796 blk=237` -- real
enumeration with BAR/command programming. The mechanism claim is
exactly right.

### C-2 ipi-before-due arbitration -- SOUND

Two LAPIC arbitration sites exist in `linux_leg.rs`; only the
serviced-exit site changed (merge tip :5659-5733):

- Pick (`want_vector`): `pending_nmi` -> IF-gate ->
  `pending_ipi()` BEFORE `peek_due()`; else-arm (IF=0) carries
  the bounded `w17 door ipi=0x.. held if=0` print
  (`w17_ipi_gate < 4`).
- Consume (post-commit): `peek_nmi`/`take_nmi` ->
  `take_ipi_kind()` BEFORE `take_due()` -- mirrors the pick.
- Consistency holds by construction: `Lapic::ipi` is a
  single-slot `Option<u8>` latch (consumer.rs :1406-1530); the
  only producers (`note_icr`, `msi_write`) are leg-internal and
  cannot run between the same iteration's peek and take, so the
  vector offered is always the vector consumed.
- FIFO/order invariants: no pinned invariant is violated. The
  deep audit (`r_deep_interrupt_audit`) pins presence
  (`take_nmi`/`take_due`/`take_ipi_kind` in the park block), not
  order; its FIFO findings are kernel-side `staged_inject`/
  `pending_vector` queue defects in `vm.rs`, a different layer.
  The pinned park site (r_w15_halt_wake's
  `peek_nmi/peek_due/pending_ipi` after `let wake`) is unchanged
  at :7443.
- Starvation direction is correct. `due` is re-armable: every
  PIT deadline re-latches it, so deferring `due` one exit window
  is benign coalescing, not loss. The `ipi` latch is a one-shot
  edge: if `due` always wins IF=1 windows (the idle park fires a
  fresh deadline every poll), the completion vector never
  commits -- permanent starvation, exactly the mechanism the
  lane names. Inverting the pick is the minimal honest fix: the
  non-regeneratable edge first, the regenerating periodic one
  window later. `due` cannot in turn starve: the single-slot
  `ipi` holds at most one message, so `due` waits at most one
  service window behind each latched edge.
- Residual park-site risk is bounded, not starvation: the park
  arm's own `w14_deliver`/`msi_write` can latch an ipi inside
  the park where `peek_due` still leads; but any latched ipi
  exits the park on the next wake path and the serviced site
  takes it first -- a bounded delay, not a hang (verified by the
  canonical run completing).
- The starvation evidence ("`w17 door ipi=0x0x20 held if=0` x4")
  is verbatim-shaped (`print_hex` does emit the doubled `0x`)
  but uncommitted -- see N-3.

### C-3 Canonical log: chain + census tails -- SOUND

`carrier-release.host-smp1-m768.log`: sha256
`1a03f5bba2e7003f261d8135390349176a0d4ce43a60bc57ca7ff8a829f8d460`,
95,179 lines -- both pinned values re-derived.

Verbatim chain, each line verified at independent positions and
in order: virtio-blk transitional-id cfg read (`cfg rd off=0 n=4
v=0x10421af4`) -> status chain `io wr off=20 v=0x0 -> 0x1 -> 0x3`,
readback `0x3`, `io wr v=0xb` (FEATURES_OK) -> doorbell -> `w14
irq inject addr=0xfee00000 data=0x20` (:40979) -> `w11 svc type=0
sector=0x0 bytes=4096 status=0` (:40980) -> `w11 notify page
gmem gpa=0x10002000` (:40981) -> `w15 sys ret` userspace reentry
(:43396+) -> `w16 pfprobe begin` (:45721) -> `continued` (:53959)
-> `w15 post-userspace bound: 8192 kernel exits` (:95063) -> `w4
run done: exits=16108 guest_bytes=1625 unsupported_msrs=0`
(:95155) -> teardown.

Census tails all re-derived verbatim: `w17 blk done: cfg=209,28
io=21,34 dfeat=12 acc=4 st=14 dok=1 fok=2 qpgm=19 qen=1 vecw=4
isr=0 dcfg=2 bell=1`, `w15 blk: st=0xf bits=0xf trans=4 resets=0
fok=1 facc=0x130000200`, `w14 done: msi_delivered=1 msi_seen=1
latched=1`, `q_live=1 bell=1 chains=1 ... rsec=8 ok=1`, `w15net
done: ... qpgm=105 qen=0 vecw=30 isr=0 dcfg=6 txk=0 rxk=0`,
`w17 rng done: cfg=200,23 io=0,0`, `user_exits=961 init_exits=
961`, `park_polls=385203`. The per-slot `w17` transcripts are
print-capped by design (`tr_cfg>=16`, `tr_io>=24` budgets -- 16
cfg + 24 io lines land verbatim) while the ledger counts every
op: the DRIVER_OK write and the queue-program writes sit past
the trace budget and are proven by `st=14` (status-access count,
not a status value), `dok=1`, `qpgm=19`, `qen=1`, `bell=1`.
Zero `w17 door ipi` prints in the canonical -- consistent with
next-exit delivery, not with the print being unreachable (the
arm is live source).

### C-4 Named bounds -- SOUND

- virtio_rng never probes: `tools/linux-guest/defconfig` is
  `x86_64` arch defconfig + `linux.fragment`; neither carries
  `CONFIG_HW_RANDOM_VIRTIO` (upstream `x86_64_defconfig` checked
  -- no entry; the symbol defaults to n), so `.config` really
  does print `is not set`. Census corroborates: `w17 rng done:
  cfg=200,23 io=0,0` -- ID-only probe, no queue io.
- virtio_net bound but no traffic: `qpgm=105 qen=0 txk=0 rxk=0`
  -- programmed, zero kicks. Honest.
- `isr=0` everywhere: drain via the used ring, not the ISR byte
  -- consistent with MSI delivery counting `msi_delivered=1`.
- `CONFIG_IRQ_PIN = 0` in the model: the `_PRT`-absence bound is
  the model's own truth.

### C-5 Scope + expected-red classification -- SOUND

- Zero `kernel/src` + `shared/` bytes in the merge diff: the
  touched set is `vmm_smoke/src/boot/acpi.rs`,
  `vmm_smoke/src/linux_leg.rs` (test-domain VMM), the pin file,
  lib.rs admits, TRACK-U row, `.gitignore` negation, lane doc,
  canonical log, sidecar. DSDT lives in `vmm_smoke`, the
  test-domain file domain the W15 docs sanctioned.
- The claimed 10 expected-red fails are exactly the observed
  lane-attributable set, each verified drift-class:
  - 2 DSDT-empty pin flips (by design):
    `r_w15_blk_mount::dsdt_empty_scope_pinned` and
    `r_rev_w15_blk_mount::dsdt_empty_scope_stub` both pin the
    7-byte stub shape.
  - 7 census literal drifts: `w15_blk_bind_print` 2->3 sites
    (`r_w15_blk_mount::w15_bind_census_wired`,
    `r_rev_w15_blk_mount::census_wiring_rederived`),
    `w13_host.malformed()`/`ro_writes()` 2->3
    (`r_corr_w13_pci_hostbridge::
    corr_rev3_malformed_ledger_consumed`,
    `r_w16_hostbridge_regression::arm_still_fires_merged_truth`),
    `w14_census_print` 2->3
    (`r_rev_w14_virtio_blk_e2e::leg_wiring_feed_and_halt_
    rederived`), `w15net_done` 2->3
    (`r_rev_w15_net_bind::wire_and_script_machinery_rederived`,
    `r_w15_net_bind::census_dispatch_and_done_anchors`). The new
    sites are the park-loop-bound census block + `w17io_done`
    tails -- genuine additional census calls, the class
    declared.
  - 1 recount: `r_audit_merge17_w1::merge_unions_verified`
    TRACK-U rows 649->650 (the lane's pin file carries no
    central-table census strings, so `users` stays 119 -- only
    the row count flips).
- Suite at merge tip: 8608 pass / 436 fail / 19 ignored. Every
  additional failure was inspected and is pre-existing
  integrator-owned drift (TRACK-U row-count literals 625->656
  across all post-pin lanes, kernel/src `w15` bytes from the
  interrupt lanes, `w14` bytes in `vmm_smoke/src/virtio/pci.rs`
  from the msix lane, loader-literal census drift) -- none
  attributable to this lane's file set.

## Notes (recorded, not charged)

### N-1 Merge END-admit union dropped comment bytes (integrator-owned)

The merge `29173d78c` dropped, relative to first parent
`8afd2f86b`, two comment lines on `r_audit_merge18`'s END-decl
block (`// Decl at END -- every prior END-reaching reader
carries the` and the `/* Re-aim ... */` tail `// this lane's END
decl */`) plus the two blank separator lines after the
`r_rev_w17_clean_reboot` and `r_w18_starve_bound` decls. Same
union-loss class as `n-AM18-2` (healed in-window there); the
feat lane predates those decls so the loss is the integrator's
merge resolution, not the lane's. No code or decl casualty
(`pub mod r_audit_merge18;` singleton intact, marker-free); no
pin collaterals. Heal-worthy, not lane-charged.

### N-2 `CONFIG_ACPI=y` is the arch default, not "the guest fragment"

`W17_USERSPACE_BIND.md` says "With `CONFIG_ACPI=y` in the guest
fragment"; the fragment carries no `CONFIG_ACPI` line -- ACPI is
`def_bool y` on X86 and lands via the arch defconfig Buildroot
bases the build on. The substance is right (the guest does run
`pci_acpi_init` -- exactly the path the log shows); only the
attribution is imprecise. Doc-precision bound.

### N-3 The `w17 door ipi` x4 evidence is an uncommitted probe run

The TRACK-U row's "`w17 door ipi=0x0x20 held if=0` x4" cites a
probe run (sidecar names run-root `/tmp/w17-run4`); no committed
log carries the print. Same uncommitted-probe evidence class as
w18-starve-bound's occupancy dump (reverted before commit) --
accepted, but named: the in-repo proof of starvation is the
source mechanism + the pre-/post-fix census pair, not the held
trace. `print_hex` emits `0x` itself, so the `0x0x20` shape in
the row is a verbatim quote, not a typo.

## Bounds

- `reqs`-class: `user_exits=961`/`init_exits=961` prove ring-3
  init ran; `park_polls=385203` bounds the park service loop.
- The held-print budget `w17_ipi_gate < 4` bounds the diagnostic
  to four lines -- a held-trace flood cannot occur.
- `DSDT_LEN=191` leaves `0x600 - (0x500+191) = 65` bytes of pad
  ahead of HPET -- no slot pressure.
- The pin file joins no central-table census (no
  `current_value`/`expected_count`/`expected_str_len`/
  `SUCCESSORS_SIZES` strings) -- zero `users` recount, zero
  sibling re-aims, matching the r_rev precedent.

## Deliverables

- This review doc.
- `kernel/tests/r01a-host/src/r_rev_w17_userspace_bind.rs` --
  green re-derivations (canonical log integrity + hand-decoded
  DSDT + arbitration pick/consume + pre-fix census proof +
  named bounds + zero-production scope), three `n_w17ub_rev*`
  current-truth note pins, review bookkeeping. Zero `defect_*`
  pins -- no defect exists to pin against.
- lib.rs x3: sorted MODS insert, ROWS pair-adjacent insert,
  END decl append.
- TRACK-U +1 END row `| w17-userspace-bind-rev |`.
- `.gitignore` +1 negation
  `!kernel/logs/rev-w17-userspace-bind/**/*.log`.
- Sidecar `kernel/logs/solo-integration/rev-w17-userspace-bind.
  cmd.txt`.
