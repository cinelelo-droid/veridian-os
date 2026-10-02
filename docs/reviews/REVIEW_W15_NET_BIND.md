# REVIEW: W15-NET-BIND -- hostile independent review

Lane reviewed: `feat/w15-net-bind` (PR #199 -> `wave1/integration`)
-- the virtio-net driver-bind e2e leg: `W15NetCensus` register-class
counters + bounded `w15 cf8`/`w15 cfg rd|wr`/`w15 io rd|wr` traces
on the enumerated net function, a scripted wire (`W12Wire` +
`W15_RX_FRAME`, a 42B ARP reply armed at the first rxq doorbell), a
`W15_SCRIPT` staged guest console feed, and the `w15net done:`
transcript at the halt waypoint + teardown tail. Reviewed at impl
head `904c2ec15` (impl `43e782d3b` + its own fuse merge); this
review branch `rev/w15-net-bind` fuses `origin/wave1/integration`
tip `52d048e41` union-style. Read-only on production + lane files;
this lane adds review files only.

## Verdict: REVISE -- 0c / 0M / 2m / 2n

The evidence spine re-derives clean end-to-end: the canonical
carrier log is committed, sha256-paired to its run record, and
.gitignore-negated; every census figure quoted in the docs is in
the log verbatim (`cfg=5,0 io=0,0` + every zeroed class; the
`w13 pci done` per-function ledger closes arithmetically at
cfc_rd=84); the staged answers are honestly parked (the guest
enumerated the function with five cfg reads and died mid-initcall
before any write); the host pins prove the model serves each leg
the moment a guest reaches it; the base's committed conflict
markers were healed to the union with both `w15 done:` tails kept;
zero production bytes. Two material defects: the cfg-read offsets
are misidentified across both docs (the committed transcript is
decimal `off=10`/`off=14` = class-code/header-type, mislabeled
"BAR0" and hex-rewritten to `0x10`/`0x14` -- and BAR space was
never read at all), and the bound-(i) mechanism ("no usable ACPI
host-bridge MMIO window") over-asserts what the committed log can
support -- the guest parked before the cfg write phase on EVERY
function, so window usability was never exercised; the cited
`PCI: Using host bridge windows from ACPI` line literally records
windows consumed. Two notes: stale count literals ("9 tests" on
three surfaces vs 10 actual `#[test]`s) and a stale LOC figure
("+~330 lines" vs +423 insertions).

## Re-derivations (zero trust, against committed artifacts)

### Claim 1: the enumeration transcript + census arithmetic -- SOUND

- `kernel/logs/w15-net-bind/carrier-release.host-smp1-m768.log`:
  182,011 lines, sha256 `82a28f70a063e706bfbb5b9506c13cc26c26241c
  20e822470435d7cb13035ec2`, matching
  `iter1_log_sha256` in the committed run record;
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`. (The equal start/end timestamps are the
  runner's post-run record-write shape -- ruled honest in the
  init-runs review.)
- `[vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041`
  verbatim (line 12213); 24 bounded `w15 cf8 wr v= n=4` latch
  prints (cap `tr_c8 >= 24` in the leg).
- Five `w15 cfg rd` landings, all on the net slot: `off=0 n=4
  v=0x10411af4`, `off=10 n=2 v=0x200`, `off=0 n=2 v=0x1af4`,
  `off=2 n=2 v=0x1041`, `off=14 n=1 v=0x0` (lines 35923-38238).
  `w15 cfg wr` count: 0. `w15 io rd|wr` count: 0.
- `w13 pci done: cf8_wr=87 cf8_rd=2 cfc_wr=0 cfc_rd=84 hb=9 blk=6
  net=5 rng=5 absent=59 dis=0 mal=0 ro=0` closes exactly:
  9+6+5+5+59 = 84 = cfc_rd; net=5 = the five reads + zero writes
  = the census `cfg=5,0`.
- The decimal offsets are `print_u64` output (vmm_smoke/src/
  main.rs:167 -- base-10 division), so `off=10` is cfg byte 0x0A
  (class-code field, v=0x200 = 0x02 network / 0x00 ethernet) and
  `off=14` is 0x0E (header type, v=0). This is the ID-only probe
  set -- vendor:device dword, class word, vendor word, device
  word, header byte. (The docs mislabel it -- F-1.)

### Claim 2: the park -- SOUND

- Last `[guest]` line: `[  201.681498] Serial: 8250/16550 driver,
  4 ports, IRQ sharing enabled` (line 181721); `[vmm_smoke] w4
  guest halt after exits=33856` (181902); `w15 done: kernel_hi=1
  user_exits=0 init_exits=0 first_rip=0xffffffffffffffff @exit=0
  last_rip=0x0` (182008); `exiting; teardown via SYS_PROCESS_EXIT`
  (182011). `Run /init` never appears; `scq=0`.
- Same bound signature in the committed w14-virtio-blk-e2e Alpine
  carrier (Serial:8250 tail at 182173, halt after exits=33952) --
  the "same bound w14 named" cross-reference is committed-true.
- `park_polls=2049` sits inside the sibling halt-wake census
  (line 182007) -- that lane's arithmetic, not this lane's claim.

### Claim 3: all-zero negotiation/door legs, honestly built -- SOUND

- `w15net done:` prints verbatim at the halt waypoint (181905) and
  teardown tail (182009), identical census both times; the leg
  calls it exactly twice (5879 before `w9_halt_census`, 6648).
- `cfg=5,0 io=0,0 dfeat=0 acc=0 st=0 dok=0 fok=0 qpgm=0 qen=0
  vecw=0 isr=0 dcfg=0 txk=0 rxk=0 rxp=0 txc=0 txb=0 arm=0 rxf=0
  rxb=0 used=0 irq=0 held=0 serr=0 scq=0 nrst=0` -- every field
  present, all the negotiation/door classes zero, and the zeros
  are the honest record: the guest never reached the write phase
  (cfc_wr=0 across every function, not just net), so every
  downstream leg correctly shows zero. Nothing synthesizes a
  nonzero.
- `w15_io_class`'s register classes match the virtio-pci common-cfg
  layout (st@0x14/0x15, vecw@0x10/0x1A, qpgm@0x1C + <0x38, dfeat
  <0x0C, acc <0x10, isr <0x40 read-only, else dcfg) with correct
  match-arm precedence.

### Claim 4: scripted wire + staged script machinery -- SOUND

- `W12Wire` gained `rx_armed`/`rx_off`; the first rxq doorbell
  (buffers posted) latches the wire; `W15_RX_FRAME` is the 42B ARP
  reply 52:55:0a:00:02:02/10.0.2.2 -> 02:76:65:72:69:64/10.0.2.15
  (LEG_MAC at virtio/net.rs:97), drained once per arm (`rx_len`
  gates on armed; `rx_off` marks consumption).
- `W15_SCRIPT` (leg 4117) is the verbatim command list quoted in
  the docs; it rides `queue_staged` at both feed sites (4473
  serviced-exit feed, 569 park service); `queue_input(` remains
  single-producer at exactly 1 site (4439 -- the w13 feed).
- No fabrication channels: the two `unwrap_or(NetChain{...})`
  fallbacks sit AFTER `is_none()` early-returns (dead defensive
  code, never synthesized); serr paths count-and-print; census
  fields are all real counters.

### Claim 5: host pins prove the model -- SOUND

`r_w15_net_bind.rs` drives the real `VirtioNet` through the spec
sequence: `features_offered() == VERSION_1|INDIRECT|EVENT_IDX|MAC|
STATUS`, the status ladder to DRIVER_OK readback, two queues, the
tx chain `NetChain{descs:1,qid:Q_TX,bytes:42}` through `tx_write`,
rx fill into a posted writable chain with `num_buffers=1` header +
`used` entry `(0,12+42,1)` + `Inject{0xFEE0_0000,0x42}`/`Masked`
dispositions, hold-until-armed, `queue_input` == 1,
`w15net_done` == 2 call sites. `linux.fragment` carries
`CONFIG_VIRTIO_NET=y` + `VIRTIO_PCI=y` + `PCI_MSI=y` + `INET=y`.
All ten pins re-run green on this fused head.

### Claim 6: marker heal + bookkeeping -- SOUND

- The base carried committed `<<<<<<<`-class markers in
  linux_leg.rs (merge ab436d34f, unparseable at branch base
  892c9e006; healed on wave1 by 5b30bafb3 and independently by the
  lane's own commit 43e782d3b which kept both `w15 done:` tails --
  verified: no marker lines at line-start, both census prints
  present, "resolves to the union" claim is TRUE).
- `.gitignore` carries `!kernel/logs/w15-net-bind/**/*.log` in
  lane order; TRACK-U `| w15-net-bind |` sits at its authored
  position (612 at its head; four sibling rows have since
  appended); MODS `r_w15_net_bind` sorted after
  `r_w15_initramfs_console`, ROWS `| w15-net-bind |` sorted after
  `| w15-initramfs-console |`, END decl last; the impl diff is
  vmm_smoke/tests/docs/logs/.gitignore/TRACK-U/lib.rs only -- zero
  kernel/src + shared bytes; the stage_span band 3888..3989
  (demand 101) already contains the lane's stated demand 92, no
  re-aim owed. The committed Alpine carriers (w15-halt-wake,
  w14-console-echo) do record `cfc_wr=0` -- the cross-payload
  corroboration is true (its mechanism attribution is F-2).
- Payload literals (bzImage 14,513,152 B / initramfs.cpio
  1,881,600 B, buildroot-2026.08, linux 7.1.13) match the
  committed build-validation records from w1/w3.

## Findings

### F-W15NB-REV-1 (m): the cfg-rd offsets are misidentified in both docs

The committed transcript prints decimal offsets via `print_u64`:
`off=10` is cfg byte 0x0A (class-code field; v=0x200 = class 0x02
network, subclass 0x00 ethernet) and `off=14` is 0x0E (header
type; v=0). The lane doc annotates `off=10` as "(BAR0 u16)"
(docs/tracku/W15_NET_BIND.md:123) and the ADR re-quotes the
transcript as `off=0x10 n=2 v=0x200` / `off=0x14 n=1 v=0x0`
(docs/adr/W15_NET_BIND.md:111-112) -- non-verbatim AND pointing at
different registers entirely (0x10/0x14 are BAR0/BAR1, which the
guest never read). The real probe is ID-only: vendor:device dword,
class-code word, vendor word, device word, header-type byte --
consistent with enumeration stopping before BAR space was ever
touched. The mislabels actually UNDERSTATE the lane's own bound
claim. Correct state: quote the decimal offsets verbatim and name
the registers (0x0A class-code, 0x0E header-type); the PR body's
own evidence block already quotes `off=10`/`off=14` correctly.

### F-W15NB-REV-2 (m): the bound-(i) mechanism over-asserts committed evidence

ADR:118-119 + lane doc:143-144 + impl sidecar:21 attribute
`cfc_wr=0` to "the platform's ACPI host-bridge windows (no usable
MMIO window)". The committed log shows something weaker and
different: the guest's PCI init ran `PCI: Using host bridge
windows from ACPI` (windows consumed, not absent) + `PCI: Using
E820 reservations for host bridge windows`, then dead-parked
mid-initcall at `Serial: 8250` before ANY config-space write ran
on ANY function -- `cfc_wr=0` is fully explained by the park; the
guest never reached the BAR sizing/assignment phase where window
usability is exercised (zero BAR-space reads as well -- the probe
is ID-only, F-1). Whether the windows could have assigned is
untested on this run. Correct state: bound (i) stated as "zero cfg
writes -- the guest parked before the write phase; host-bridge
window usability untested" (or the mechanism evidenced from a
committed artifact).

### F-W15NB-REV-3 (n): stale test-count literal on three surfaces

Lane doc S.3:77 "Nine tests", impl sidecar:55 "9 tests", TRACK-U
row tail "9 tests" -- the committed pin file carries TEN `#[test]`
fns and the PR body/commit both say "10 passed"/"pins 10/10".
Correct state: recount to ten on all surfaces.

### F-W15NB-REV-4 (n): stale LOC figure in the sidecar's EXPECTED-RED note

Impl sidecar:134 says "linux_leg.rs LOC growth (+~330 lines)". The
impl commit's real diff vs branch base is +423 insertions / -29
deletions on vmm_smoke/src/linux_leg.rs. Correct state: re-derive
the figure or drop it (the drift class does not need a wrong
magnitude).

## Scope

Review files only: this doc,
`kernel/tests/r01a-host/src/r_rev_w15_net_bind.rs` (+END decl,
sorted MODS/ROWS admits), TRACK-U `| w15-net-bind-rev |` END row,
`kernel/logs/solo-integration/rev-w15-net-bind.cmd.txt`. Zero
bytes outside scope.

## Corrective addendum (corr-w15-net-bind)

The corrective lane `corr/w15-net-bind` (branched off this
review's head `45ce35383`, fused with the `wave1/integration`
tip `f252f4e15` -- the rev head was already merged, so the
branch fast-forwards) lands the fix each defect pin names --
all four `defect_*_w15nb_rev*` pins assert the correct state
and flip green with zero edits to this file's findings or the
review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W15NB-REV-1 | CLOSED | the ADR quotes the committed transcript's decimal offsets verbatim (`off=10 n=2 v=0x200` = cfg byte 0x0A, the class-code word: class 0x02 network / subclass 0x00 ethernet; `off=14 n=1 v=0x0` = 0x0E, the header-type byte) and names the probe ID-only (vendor:device dword, class word, vendor word, device word, header byte); the lane doc's annotation now names the same registers; the hex-rewritten offset forms and the BAR-field label are gone from the ADR, lane doc, impl sidecar, impl pins, and the impl TRACK-U row |
| F-W15NB-REV-2 | CLOSED | bound (i) re-scoped on all three named surfaces to what the committed log proves: `PCI: Using host bridge windows from ACPI` records windows consumed (plus the E820-reservations fallback), then the mid-initcall `Serial: 8250` park preceded ANY config-space write on ANY function -- `cfc_wr=0` is explained by the pre-write-phase park and host-bridge window usability is untested on this run |
| F-W15NB-REV-3 | CLOSED | the impl pin file's ten `#[test]` fns re-counted; the nine-count literal corrected to ten on the lane doc (S.3), the impl sidecar (SCOPE), and the impl TRACK-U row's pin cell |
| F-W15NB-REV-4 | CLOSED | the sidecar's EXPECTED-RED note re-derives the figure from `git diff --numstat 892c9e006..904c2ec15 -- vmm_smoke/src/linux_leg.rs` = +422 insertions / -28 deletions (the live re-derivation; the review's +423/-29 was off by one on each side) |

Defect pins: `defect_m_w15nb_rev1_cfg_offsets_verbatim`,
`defect_m_w15nb_rev2_acpi_window_scoped`,
`defect_n_w15nb_rev3_test_count_rederived`,
`defect_n_w15nb_rev4_loc_figure_rederived` -- green on the
corr tree via the artifact fixes above.
