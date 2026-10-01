# REVIEW -- w13-virtio-rng (hostile independent review)

Verdict: **REVISE** -- 0 critical / 1 major / 0 minor / 2 notes
(findings F-W13VR-REV-1..3).

Lane under review: `feat/w13-virtio-rng` (PR #165, head
`5bdada383`, fused with `wave1/integration` -- already up to date;
reviewed at this lane's head). Lane files:
`vmm_smoke/src/virtio/rng.rs` (471 LoC), the `linux_leg.rs` wiring
(+331), `docs/adr/W13_VIRTIO_RNG.md`, `docs/tracku/W13_VIRTIO_RNG.md`,
`kernel/tests/r01a-host/src/r_w13_virtio_rng.rs` (17 pins),
`kernel/logs/w13-virtio-rng/carrier-release.host-smp1-m512.log`
(206,195 lines), `kernel/logs/solo-integration/w13-virtio-rng.cmd.txt`.

Read-only on the lane: zero production/lane bytes changed by this
review. Every claim below was re-derived at this head -- fresh host
drives against the mounted model, a rebuilt union ELF, and a
line-level census of the committed carrier log -- not quoted from
the lane docs.

## Scope of the claim

A spec-5.5 virtio-rng PCI function at 00:04.0 (id `0x1044`
non-transitional, vendor `0x1AF4`, class `0xFF_00_00`, subsystem
`0x0044`, revision 1), one request virtqueue with fill/drain over
device-writable chains only, the deterministic NON-CRYPTOGRAPHIC
`xorshift64*` source named verbatim (`W13_RNG_SEED`
`0x5713_5EED_D11C_E47E`), MSI-X through the same merged Inject door
as blk/net, INTx unwired per the carried bound, and a guest-bind
claim parked on two named blockers.

## Re-derivation per axis

### 1. Verbatim log claims -- all exist, at the claimed positions

- `[vmm_smoke] w13 virtio-rng present: pci 00:04.0 id 0x1044` --
  line 5150; `[vmm_smoke] w11 virtio-blk present: pci 00:02.0 id
  0x1042` at 5148 and `[vmm_smoke] w12 virtio-net present: pci
  00:03.0 id 0x1041` at 5149 beside it. All three are the leg's own
  `print(...)` lines in `run()` -- VMM-side prints, not the guest's
  probe -- which is exactly what the doc claims ("device presence is
  proven VMM-side"). Honest.
- The guest-parks claim: last `[guest]` line is the OOM panic end
  marker at :204321 (t=438.66); :204877 is `[vmm_smoke] w9 timer
  park census rip=0xffffffff819ca1c2` and every remaining line is
  HYP/VMM-side. The guest really does end parked in the w9 halt
  loop. Verified.
- `w13 done:` census lines: zero occurrences in the carrier --
  teardown is never reached; the census's absence is honest (the
  doc/sidecar name the parked shape).

### 2. PCI config honesty -- spec-conformant

Re-driven at this head (the review pin file exercises cfg reads on
the mounted model): vendor `0x1AF4` / device `0x1044` (`0x1040+4`),
revision 1 (spec: non-transitional SHOULD be >= 1), class
`0xFF/0x00/0x00`, subsystem device id `0x0044` -- spec wording is
"SHOULD have a PCI Subsystem Device ID of 0x40 or higher", and
`0x40 + devid` is the QEMU convention (`0x0042` blk, `0x0041` net,
`0x0044` rng). `NUM_QUEUES` = 1; DEVICE_CFG cap length 0 with
defined-zero reads (spec 5.5.1 defines no devcfg); INTLINE reads
`0xFF`, PIN 0 -- the QEMU modern-virtio shape, consistent with the
INTx-unwired bound. Transitional `0x1005` is correctly absent.
Clean.

### 3. Virtqueue semantics -- correct against the engine contract

Fresh drives on the mounted model (not the lane's vectors):

- Whole-chain writable gate before any byte moves: a readable head
  or a readable tail desc routes `DescNotWritable{index}` +
  NEEDS_RESET and the guest span is untouched.
- A dangling NEXT routes `Transport(Queue)` + NEEDS_RESET -- counted,
  not crashed; the model recovers on status-0 reset and serves a
  fresh chain (queues cleared on reset).
- Queue-empty idles: no avail movement -> no chain, no used-ring
  write, no IRQ decision.
- Short fill is an honest completion: backend `fill` returning less
  than the desc length completes the chain with `used.len` = filled;
  a drained source completes len-0.
- Indirect chains fill through the table; the shell desc is
  excluded by the same rposition construction blk/net use.
- The notify doorbell path bounds the queue id (`NotifyUnconfiguredQueue`
  for qid >= 1) and NQ = 1 matches spec 5.5.2's single requestq.

### 4. Entropy honesty -- verbatim and exclusive

`W13Entropy` is xorshift64* exactly as named: per 8-byte chunk
`x ^= x >> 12; x ^= x << 25; x ^= x >> 27;` emit
`x * 0x2545_F491_4F6C_DD1D` (Vigna's multiplier), seeded
`0x5713_5EED_D11C_E47E`, one instance per `run()` -- identical stream
every boot. `urandom`/`getentropy`/`rand` appear nowhere under
`vmm_smoke/src/`; no host-entropy door exists. Every doc surface
(ADR, lane doc, sidecar, census comment) names DETERMINISTIC +
NON-CRYPTOGRAPHIC verbatim. Clean -- and this axis matters: the one
thing the lane does NOT claim is entropy.

### 5. Interrupt path -- single door, INTx unwired per bound

Every `InjectDecision::Inject{..}` site in the leg -- blk (~:1287),
net (~:1375/:1430), rng (`w13_service` ~:1521) -- drains through the
same `vm_inject_interrupt(vm_cptr, data)` call; there is no second
inject path. `raise_queue_irq` honors EVENT_IDX suppression via
`needs_irq` -> `msix_decide` (Unmapped/Disabled/Masked+PBA/Inject) --
the shared engine semantics the blk/net lanes carry. `CFG_IRQ_PIN`
= 0 / `CFG_IRQ_LINE` = 0xFF: INTx unwired, per the carried bound
(the PIC/IO-APIC merged door serves PIT/RTC/UART line sources, not
PCI INTx -- the convention has not merged since; checked at this
tip).

### 6. The `PCI: System does not support PCI` tail -- the lane's own
log contradicts the park narrative (F-W13VR-REV-1)

This is the review's sharpest edge, and it cuts against the lane.

The doc's blocker (a) says: "the guest still needs the timer tick
to advance past `Calibrating delay loop` into PCI enumeration --
the boot parks at the OOM frontier before enumerating." The
committed carrier log proves both halves stale:

- `Calibrating delay loop (skipped), value calculated using timer
  frequency.. 4800.00 BogoMIPS (lpj=24000000)` -- :67923, t=289.11.
  The timer leg already works in this carrier (unlike the w11/w12
  carriers, whose guests genuinely park at t=0 on this line).
- The guest then RAN `pci_direct_probe`: 557 `outl 0xCF8` config
  latches (one per read) and ~551 data-port reads -- the
  `pci_sanity_check` devfn 0..0xFF class+vendor word-read scan --
  plus 2 `inl 0xCF8` type-1 read-backs (the CF8 latch read-back
  WORKS: the leg stores `w11_cf8` and returns it).
- Type-1 then fails in the sanity check itself: the scan needs a
  HOST_BRIDGE or VGA class, or an Intel/Compaq vendor, somewhere on
  bus 0 -- and `w11_cfg_decode` maps only devs 2/3/4 to slots 0/1/2;
  every other devfn (including 00:00.0, where a host bridge must
  sit) decodes to the dead-bus default `0xFFFF_FFFF`. No
  HOST_BRIDGE function exists on bus 0, so `pci_check_type1`
  returns 0; the type-2 probe's byte read-backs fail too;
  `raw_pci_ops` stays NULL.
- `PCI: Fatal: No config space access function found` (:110792) and
  `PCI: System does not support PCI` (:126706) follow -- the guest
  kernel never installs config ops, so pci enumeration is dead for
  EVERY function on the bus. `PCI: Using host bridge windows from
  ACPI` (:121117) / `PCI: Using ACPI for IRQ routing` (:126195) /
  `PCI: CLS 0 bytes` (:138583) show the ACPI-side root machinery
  running anyway; the bus can never be scanned.
- The guest boots on for another ~150s to the OOM panic at
  :204321 (t=438.66) -- the park frontier is real, but it is NOT
  "before enumerating".

Consequence: no virtio function -- blk, net, or rng -- can EVER be
seen by this guest; the bound is upstream of every driver/module
question. The lane doc's blocker (a) is a stale narrative carried
from the w11/w12 carriers (where the guest genuinely parks at the
calibration line), and the sidecar's own diagnosis -- "the mech-1
CF8/CFC bridge answers cfg cycles VMM-side only" -- is wrong: the
bridge answered the guest's ~1100 config cycles correctly; the
missing piece is the 00:00.0 host-bridge FUNCTION the sanity check
hunts. The real defect is a platform-model gap carried since w11;
the w13 doc+sidecar describe a bound that does not exist and miss
the one that does. Correct state: model a host-bridge function at
00:00.0 (class HOST_BRIDGE), or name the unmodeled-host-bridge
enumeration bound verbatim in the doc + sidecar.

### 7. stage_span re-aim -- verified on the built union ELF

Rebuilt `vmm_smoke` with the carrier's exact recipe
(`cargo build -p vmm_smoke --target x86_64-unknown-none --release`
with `RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start
-z max-page-size=4096 ..."` -- the run script's flags, not the
default kernel.ld): `readelf -lW` gives 3 PT_LOAD segments at
62 + 9 + 7 spanned pages = **78 PT_LOAD + 4 stack + DDENV = demand
83**; the band `3888..3971` is the demand's own edge (fence headroom
3971..4096 intact). All six sibling band pins now carry 3971, both
loader census cells carry 4_865, and the loader comment chain is
honest. (The lane's "grew one staged page" from the prior band
3970/demand-82 is consistent with this measure.) Verified.

### 8. Pin vacuity -- clean

17 `#[test]`s, all driving real behavior: 13 drive the mounted
model directly (identity, feature negotiation incl. rejection +
repair, single/multi-desc fills, indirect, empty-idle, short-fill
completion, both writable-violation arms, malformed chain, mem-gap,
unconfigured-queue, MSI-X Inject/Masked, reset recovery), 4 anchor
leg/doc/evidence surfaces. No tautologies.

### 9. Census / literals -- true at tip, with one stale row cell and
one unlisted sibling orphan

- TRACK-U `| ` rows = 576 at this head -- matches the lane pin's
  literal. (This review's own END row makes it 577 -- the lane pin's
  cell is integrator-owned expected-red from here, classified in
  the review sidecar.)
- lib.rs: sorted MODS/ROWS admits (`"r_w13_virtio_rng"` /
  `"| w13-virtio-rng |"`) + END `pub mod` decl -- convention held.
- `.gitignore` +10 re-includes the committed `*.log` under
  `kernel/logs/w13-virtio-rng/` while excluding run-root build
  artifacts -- the same class as the w11/w12 blocks. Clean.
- F-W13VR-REV-2 (n): the lane's TRACK-U row claims "(... 16
  tests)" -- the pin file carries **17** `#[test]`s (and the lane's
  own sidecar EVIDENCE tail lists all 17 green). Correct state: the
  census cell says 17.
- F-W13VR-REV-3 (n): the lane re-aimed `expected_count(
  "init/src/loader.rs")` 4_860 -> 4_865, which stales
  `r_corr_w13_uart16550_rx::corr_rev3_orphaned_w4_cell_named`'s own
  `4_860` literal -- that pin is red at this tip -- while the
  sidecar's SIBLING DRIFT names only the `r_rev_w13_uart16550_rx`
  twin's stale cells. Correct state: the orphan is named.

## Findings

| id | sev | finding | defect pin |
| --- | --- | --- | --- |
| F-W13VR-REV-1 | M | **The park narrative is stale and masks a real platform defect: guest PCI enumeration ran and permanently fails on the unmodeled host bridge.** The lane doc's blocker (a) claims the boot "parks at the OOM frontier before enumerating"; the committed carrier log shows `Calibrating delay loop (skipped)` at :67923 (t=289.11), then `pci_direct_probe` ran (557 CF8 latches + ~551 data-port reads = `pci_sanity_check`'s devfn scan; both `inl 0xCF8` read-backs succeeded -- the mech-1 CF8/CFC bridge DOES answer guest cfg cycles), failing because `w11_cfg_decode` maps only devs 2/3/4 -- 00:00.0 hits the dead-bus default, so no HOST_BRIDGE/VGA class or Intel/Compaq vendor exists on bus 0 and `raw_pci_ops` stays NULL (`PCI: Fatal: No config space access function found` :110792; `PCI: System does not support PCI` :126706). blk/net/rng are all permanently guest-invisible -- upstream of the named module bound. The sidecar's "answers cfg cycles VMM-side only" diagnosis is wrong in kind (the bridge answered; the host-bridge function is absent). Correct state: the doc/sidecar name the unmodeled-host-bridge bound verbatim, or the leg models it. | `defect_m_w13vr_rev1_host_bridge_bound_unnamed` |
| F-W13VR-REV-2 | n | **TRACK-U census cell miscounts the lane's own pins.** The `| w13-virtio-rng |` row claims "16 tests"; `r_w13_virtio_rng.rs` carries 17 `#[test]`s, and the sidecar's own EVIDENCE tail lists 17. Correct state: the row says 17. | `defect_n_w13vr_rev2_tracku_pin_count` |
| F-W13VR-REV-3 | n | **The loader census re-aim orphaned a sibling pin, unlisted.** `r_corr_w13_uart16550_rx::corr_rev3_orphaned_w4_cell_named` asserts `expected_count("init/src/loader.rs") == 4_860` -- red at this tip -- while SIBLING DRIFT names only the `r_rev` twin's stale cells. Correct state: the sidecar names the orphan. | `defect_n_w13vr_rev3_orphaned_corr_loader_cell` |

## Verdict

**REVISE** -- 0c/1M/0m/2n.

The implementation itself holds up under hostile re-derivation:
PCI identity and the empty devcfg are spec-exact, the fill/drain
state machine is correct against the shared engine (writable gate,
malformed-chain routing, honest short-fill, empty-idle, reset
recovery), the entropy source is verbatim-named deterministic
xorshift64* with no fabricated host door, interrupts ride the same
merged Inject door with INTx unwired per bound, the stage_span
re-measure re-derives true on the built union ELF (78+4+1=83 ->
band 3971), every quoted log line is verbatim at its claimed
position, and all 17 pins are non-vacuous.

The blocker story does not. The lane's guest-bind park narrative
("parks ... before enumerating") is contradicted by the lane's own
carrier log -- the guest enumerated and failed -- and the real bound
(no 00:00.0 host bridge -> `pci_sanity_check` fails -> zero PCI
enumeration for every virtio function on the bus) is unnamed
anywhere in the lane's evidence. That is the finding a hostile
review exists to catch: the "parked" framing would send a corr lane
chasing a timer tick that already works while the platform model's
missing host bridge keeps all three merged devices dead to the
guest. Two notes ride alongside: a 16-vs-17 pin-count cell, and an
unlisted sibling-pin orphan.

Expected-red at this head: the three `defect_*_w13vr_rev*` pins
above (asserting the correct state; a corr lane flips them green
with zero pin edits), plus integrator-owned sibling drift this
review's END row creates -- `r_w13_virtio_rng::evidence_and_bookkeeping`
(`rows == 576` literal) and the same `565`-class row literals the
lane's own sidecar already classifies -- all listed in the review
sidecar, not chased.

## Corrective addendum (corr-w13-virtio-rng)

Appended by the corrective lane `corr/w13-virtio-rng` (branched
off the review head `4dff4ffcb`; the rev head already fused
`wave1/integration`). The findings above stand byte-verbatim;
each is closed by a production or documentation fix and
re-derived by the corr pin file
(`kernel/tests/r01a-host/src/r_corr_w13_virtio_rng.rs`). Lane
doc: `docs/tracku/W13_VIRTIO_RNG_CORR.md`.

| id | status | closure |
| --- | --- | --- |
| F-W13VR-REV-1 | CLOSED | `vmm_smoke/src/boot/pcihost.rs` (new, admitted `pub mod pcihost` into `vmm_smoke/src/boot/mod.rs`, mounted `vmm_boot::pcihost` for pins) models the 00:00.0 platform host bridge -- the i440FX-class identity header `pci_sanity_check` hunts: Intel vendor `0x8086`, device `0x1237`, rev `0x02`, class HOST_BRIDGE `0x0600`, QEMU-shaped subsys `0x1AF4`/`0x1100`, INTx unwired, BARs/ROM/cap-list hardwired 0; writable surface limited to COMMAND + cache-line/latency + the 0x40+ PMC block. `w11_cfg_decode` gains the `dev == 0` -> `pcihost::HOST_SLOT` arm inside the SAME decode (never a second config path), and both CFC dispatches bind `pcihost::HOST_SLOT` -- the sanity check lands a HOST_BRIDGE class + Intel vendor on bus 0, so `pci_direct_probe`'s devfn walk reaches the virtio functions. The wider platform decode (PAM/DRAM semantics, companion functions) stays parked to the pci-hostbridge lane. The stale "parks before enumerating" and "answers cfg cycles VMM-side only" claims are corrected verbatim in `docs/tracku/W13_VIRTIO_RNG.md`, `docs/adr/W13_VIRTIO_RNG.md`, and `kernel/logs/solo-integration/w13-virtio-rng.cmd.txt` (original wording preserved inside each correction). |
| F-W13VR-REV-2 | CLOSED | `TRACK-U-NATIVE-USERLAND.md`: the `| w13-virtio-rng |` row's pin-count cell re-aimed "16 tests" -> "17 tests" (the file's actual `#[test]` census, re-derived by the corr pin). |
| F-W13VR-REV-3 | CLOSED | `kernel/tests/r01a-host/src/r_corr_w13_uart16550_rx.rs`: the orphaned `corr_rev3_orphaned_w4_cell_named` loader literal healed to the live `init/src/loader.rs` census `4_865` (tagged `Re-aim (corr-w13-virtio-rng)`); `kernel/logs/solo-integration/w13-virtio-rng.cmd.txt` SIBLING DRIFT now names `r_corr_w13_uart16550_rx` verbatim. |

Defect pins: all three `defect_*_w13vr_rev*` flip green with zero
edits to `kernel/tests/r01a-host/src/r_rev_w13_virtio_rng.rs` and
zero edits to the findings above. Sibling drift newly
expected-red at this head, classified in the corr sidecar and
not chased: `r_rev_w13_virtio_rng::pci_tail_evidence_rederived`
(asserts the absence of the dev-0 decode arm -- red by design now
that the host bridge is modeled; the review file is frozen),
`r_rev_w13_virtio_rng::census_literals_rederived` (`rows == 577`
literal predates this lane's END row), and
`r_w13_virtio_rng::evidence_and_bookkeeping` (`rows == 576`
literal, already red at the rev tip) -- the last-row/last-mod
asserts are covered by the `successor_admits` hatches.
