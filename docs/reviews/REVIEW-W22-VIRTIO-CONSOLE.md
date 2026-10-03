# REVIEW-W22-VIRTIO-CONSOLE -- hostile independent review

Lane reviewed: `feat/w22-virtio-console` (impl head `af89dc7aa`,
sidecar `af9817cfc`), merged into `wave1/integration` at
`5a0f1f77f`. Review branch `rev/w22-virtio-console` off the merge
tip. Every claim below was re-derived from the committed anchors
and logs -- nothing taken on the lane's word.

## VERDICT: REVISE -- 0c/0M/1m/2n

The mechanism re-derives SOUND in full: the device binds on PCI fn
00:05.0, the guest negotiates to DRIVER_OK, and a real byte
exchange runs both directions to the named `[VMM][hvc0]` sink.
The findings are evidence-chain and ledger-text defects, not
mechanism defects.

## Findings

### F-W22VC-REV-1 (m) -- the canonical log is stale vs the committed emitter

`w22con_done` in the committed `linux_leg.rs` prints ` st=` (the
negotiation byte) immediately after `present=`:

```text
print("[vmm_smoke] w22con done: present=");
print_u64(if present { 1 } else { 0 });
print(" st=");
print_u64(u64::from(dev.transport().device_status()));
print(" bell=");
```

Both `w22con done:` lines in the committed canonical log
(sha256 `fb104776f7ab...`, 252,531 lines) lack the field:

```text
:38686  w22con done: present=1 bell=0 txk=0 rxk=0 txc=0 txb=0 rxc=0 rxb=0 used=0 rxst=26 rxpend=26 lines=0 serr=0 nrst=0
:252517 w22con done: present=1 bell=2 txk=1 rxk=1 txc=28 txb=54 rxc=1 rxb=26 used=29 rxst=26 rxpend=0 lines=2 serr=0 nrst=0
```

A `print(" st=")` between `present=` and `bell=` cannot silently
drop: the committed log was emitted by a build predating the
`st=` field, so the artifact committed as canonical evidence does
not verify the committed code. The `.cmd.txt` pairs correctly
(its `iter1_log_sha256` equals the committed log's sha) -- the
skew is log-vs-source, not record-vs-log. The lane's own pins do
not catch it because they parse the census fields by name and
never assert the ` st=` field exists in the record. FIXED state:
the committed log's `w22con done` shape matches the committed
emitter (regenerate the carrier under the committed code, or
drop the field print -- either way, code-shape == log-shape).

### F-W22VC-REV-2 (n) -- TRACK-U row undercounts the pin file

The `| w22-virtio-console |` ledger row's pin cell claims
"; 6 tests)"; `kernel/tests/r01a-host/src/r_w22_virtio_console.rs`
carries 10 `#[test]` functions (all green at the merge tip).
FIXED state: the row names the live count.

### F-W22VC-REV-3 (n) -- "transitional pci id 0x1003" mislabel

The lane doc, TRACK-U row, impl pin header, and END decl comment
all call the device "virtio 1.x legacy, device id 3 /
transitional pci id `0x1003`". The model serves
`CONSOLE_PCI_ID = 0x1040 + VIRTIO_DEV_CONSOLE = 0x1043` -- the
modern, non-transitional id -- and the guest's enumerate read
records `v=0x10431af4` (1af4:1043). `0x1003` is the spec's
transitional-console id, which this device never presents. The
impl pin even cements the mislabel (`docs_hold_mechanism`
requires `0x1003` in the doc). FIXED state: the lane's surfaces
stop claiming the served device is the transitional id.

## Claims re-derived (all hold)

- **Enumerate**: `w17 con cfg rd off=0 n=4 v=0x10431af4` at
  :21256 and :32321 (plus the `off=2 n=2 v=0x1043` split read);
  pci census `con=239` at close -- the fn bound is
  census-observed, not just presented. The `present` line itself
  is construction-emitted (:10804, before any guest access);
  the bind proof rides the cfg reads and `con=` counter.
- **Handshake**: io trace shows `v=0x0` :38449 -> `v=0x1` :38488
  -> `v=0x3` :42191 -> `v=0xb` :42407 in order; the `w17 con io`
  trace is exactly 24 lines (the `tr_io >= 24` bound verified in
  `w17_io` source), so the DRIVER_OK write is honestly pinned via
  census: `w17 con done: ... st=13 dok=1 fok=2 qpgm=38 qen=2
  vecw=6` -- `dok`/`fok` counted only on status writes carrying
  the bits (`w17_io_class` bit counters verified in code).
- **MSI-X**: `w14 con done: cfg=211,28 bar=6,10 capwr=2 en=1 fm=0
  vec=0x0,0x1,0x2 vprog=3 ...` verbatim.
- **RX**: `w22 rx head=0 bytes=26` :43105; `W22_RX_GREET` (26 B,
  `w22-con-rx e2e-mark-0x022\n`) push_rx-staged at construction
  (`rxst=26`); `w22 bar3 committed gpa=0x10009000` :35289.
- **Doorbells**: NPF -> lazy gmem map -> `w22 bell q=0
  gpa=0x10002000` :43107-43108 and `w22 bell q=1 gpa=0x10003000`
  :201789-201790 -- both queue pages ring.
- **Byte exchange, both directions**: `[VMM][hvc0] w22-con-rx
  e2e-mark-0x022` :201959 is the tty termios ECHO of the bytes
  the guest read off hvc0 -- the sink's `emit` is only reachable
  via `service_tx`, so the echo line proves the RX marker
  physically arrived in the guest. `[VMM][hvc0] w22-con-tx
  e2e-mark-0x022` :205355 is the guest-written TX marker at the
  named sink; `w22-con-init.c` reads via `read(hvc)` and writes
  only the tx marker. `txb=54` = 2 x 27 bytes (ONLCR on the
  wire).
- **Closing census**: `w22con done` at :252517 carries every
  claimed field (subject to F-1's missing `st=`); teardown via
  `SYS_PROCESS_EXIT` :252531 clean.
- **Feature-off byte-identity**: `cargo build -p vmm_smoke
  --target x86_64-unknown-none --release` feature-default-off at
  `b36072ba1` vs `5a0f1f77f` -- ELF sha256 identical
  (`23ae6d74cf4e...`, 472,976 B, zero differing bytes). Every
  linux_leg.rs/pcihost.rs addition sits under `#[cfg(feature =
  "w22-virtio-console")]` (match arms, let decls, struct-literal
  fields, cfg'd blocks; the io-read else carries a
  `#[cfg(not(...))]` fallback); `console.rs` MemGap additions are
  ungated but dead-code-eliminated identically. Cargo feature
  `w22-virtio-console = []`, default-off.
- **Model surface**: `MemGap` variant + `set_mem_gap` + overlap
  check `d.addr < hi && d.addr + u64::from(d.len) > lo` in both
  `service_rx` and `service_tx`; direction gates
  (RxDescNotWritable/TxDescWritable); `self.fail()` latches
  NEEDS_RESET; `io_write` drops `rx_len` only on the nonzero->0
  status transition (greeting survives the first reset). pcihost:
  `DEV_VIRTIO_CONSOLE=5`, `PciFunc::VirtioConsole`, route arm,
  `PciCensus::con` -- all cfg-gated. linux_leg: slot-4 cfg decode,
  `W12PciDev::Con` cfg forwarders, both io-BAR hit chains nested
  under `#[cfg]`, two notify-page doorbells, per-kick +
  serviced-exit + park drains, `W22ConSink`, `W22ConLedger`,
  `w22con_done`, `static mut W22_CFG/W22_CON` MaybeUninit pair --
  all present as claimed.
- **10/10 own pins green** at merge tip; zero
  `r_w22_virtio_console` names in the FAILED list.
- **Zero kernel/src bytes**: merge touches no `kernel/src/`
  files; the absolute recount drifted with sibling merges
  (250 files / 163,832 LoC at tip vs the sidecar's 248/163,678
  measure -- integrator-owned drift class, sanctioned).
- **Union merge hygiene**: zero real conflict markers at tip
  (the `<<<<<<<`/`=======` hits are all review-doc prose about
  earlier windows); single `pub mod r_w22_virtio_console;` END
  decl; single MODS/ROWS admit; single TRACK-U row; `e2e-mark`
  strings confined to the lane's own files.
- **Residual-failure classification**: paired `--lib` run --
  base `b36072ba1` 9010p/512f/19i vs tip `5a0f1f77f`
  9017p/515f/19i. Five NEW reds, all sanctioned census-count
  drift: `corr_rev3_vec_last_seeds_none` (w14_msix() sites 5 vs
  4), `deliver_funnel_sole_door` (w14_deliver callsites 7 vs 5),
  `park_service_debits_identical_quantum` (w14_poll callsites 4
  vs 3), `tracker_census_and_ledger_row` + `w4_lane_grammar`
  (TRACK-U `| ` census 715 vs 714). Two healed
  (`zero_unowned_production_bytes` x2). Zero mechanism reds
  introduced by the merge.

## Evidence

- `kernel/logs/rev-w22-virtio-console/evidence-slices.log` --
  verbatim needle slices with line numbers + log sha256.
- `kernel/logs/rev-w22-virtio-console/feature-off-elf-compare.txt`
  -- the ELF byte-identity derivation.
- `kernel/logs/rev-w22-virtio-console/suite-failed-diff.txt` --
  the paired FAILED-name diff.
- Review pin file:
  `kernel/tests/r01a-host/src/r_rev_w22_virtio_console.rs`.
- Review sidecar:
  `kernel/logs/solo-integration/rev-w22-virtio-console.cmd.txt`.

## Corrective addendum (corr-w22-virtio-console)

The corrective lane `corr/w22-virtio-console` (branched off
`origin/wave1/integration` tip `9de1617fd`, which is this
review's merge) lands the fix each defect pin names -- all
three `defect_*_w22vc_rev*` pins assert the correct state and
flip green with zero edits to this file's findings or the
review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W22VC-REV-1 | CLOSED | the canonical log is re-emitted on tip `9de1617fd` -- both `w22con done:` census lines carry ` st=` (sha256 `7a0abce9d464...`, 252,615 lines) with the exchange counters byte-identical; the run reproduced the full mechanism (terminal marker observed, 0 misses, clean teardown) so the w21 stall did not recur here |
| F-W22VC-REV-2 | CLOSED | the TRACK-U impl row's pin cell names the live count "; 10 tests)" (was "; 6 tests)"), re-derived by the corr pin from `r_w22_virtio_console.rs` |
| F-W22VC-REV-3 | CLOSED | no lane surface pairs "transitional" with `0x1003` -- every mislabeled surface (lane doc, TRACK-U impl row, impl pin header + needle, lib.rs END decl comment, and this review row's quoted citation) now names the modern pci id `0x1043` the model serves (enumerate `v=0x10431af4`); the verbatim wrong id remains only in this doc's findings, where the citation belongs |

Defect pins: `defect_m_w22vc_rev1_log_census_shape_stale`,
`defect_n_w22vc_rev2_tracku_test_count`,
`defect_n_w22vc_rev3_transitional_id_mislabel` -- green on the
corr tree via the artifact fixes above.
