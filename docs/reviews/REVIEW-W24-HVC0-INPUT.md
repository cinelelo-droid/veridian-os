# REVIEW: w24-hvc0-input (rev-w24-hvc0-input)

Hostile independent review of `feat/w24-hvc0-input` (impl tip
`063654d8db0323816b66ff35b1d6d2f8ff5db42f`, merged into
`wave1/integration` at `21bae1ee8`; impl's own base = branch point
`5161d98bf`; PR #356). Lane doc `docs/tracku/W24_HVC0_INPUT.md`;
impl sidecar `kernel/logs/solo-integration/w24-hvc0-input.cmd.txt`;
canonical evidence
`kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log`
(sha256 `f21348554935c8e8cdaeb4efd30f66b9c3fa78da271e77699ccf1bcc563ae7eb`,
132,540 lines -- both match the committed `.cmd.txt`
`iter1_log_sha256` + `iter1_terminal_marker=observed` and the impl
sidecar's records).

Basis: this lane re-derives every claim from committed bytes and the
canonical log only -- never from the lane doc's own say-so. Evidence
slices in `kernel/logs/rev-w24-hvc0-input/`; host pins
`kernel/tests/r01a-host/src/r_rev_w24_hvc0_input.rs`. Read-only vs
production: zero kernel/src/shared/init/vmm_smoke/tools bytes
authored by this lane; zero edits to impl pins/doc/sidecar/row.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 3 notes

Every claim re-derives byte-exact from the committed carrier: the
exchange is verbatim on the wire, the persona is honest, the
`can't access tty` bound is honestly named, the w12_cfg_write
pin_slot heal is a real pre-existing tip break, and the census is
exact to the byte. The three findings are doc-wording defects only
(n-class), pinned expected-red for a corr lane.

### Claim 1 -- the exchange is verbatim on the wire -- VERIFIED

* Staged once, one door: `[vmm_smoke] w24 hvc0in staged n=34`
  (:12658) inside `if w22_present` behind the W22_RX_GREET push_rx;
  `push_rx refused` never printed. Mid-run census at :37448 shows
  `rxst=26 rxpend=60` -- all 60 staged bytes still pending, the
  console at `st=1` (ACKNOWLEDGE only, not yet bound).
* The guest's line discipline echoes all three staged lines onto
  `[VMM][hvc0]` at receive time: `w22-con-rx e2e-mark-0x022`
  (:48035), `echo w24hvc0-ok` (:48132), `cat /proc/version`
  (:48487) -- 57 text bytes + the 3 terminators = all 60 bytes,
  before any userspace reader existed.
* The shell executes them: `sh: can't access tty; job control
  turned off` (:87455), `~ # echo w24hvc0-ok` -> `w24hvc0-ok`
  (:87576/:87608), `~ # cat /proc/version` -> the full
  `Linux version 7.1.13 (buildroot@buildroot) ...` banner
  (:87728/:87854), and the trailing `~ # ` tail flushed at teardown
  (:132520). The `~ # cmd` lines are busybox's line-edit re-echo of
  the canonical-buffered input; the banner is a real kernel banner
  consistent with the buildroot-2026.08 toolchain the pack script
  names.
* Census exact to the byte: `W22ConSink::emit` counts every byte
  (guest `\r\n` line endings land `\r` in the line buffer, `\n`
  flushes). txb = 27+17+19+46+21+12+23+197 across the 8 terminated
  sink lines + 4-byte `~ # ` tail = **366**; lines=9; rxb=60
  (26+34 staged); cmdst=34; rxpend=0; used=106 = rxc(1)+txc(105);
  serr=0; nrst=0; bell=2; txk=1; rxk=1. Nothing inflated, nothing
  fabricated.

### Claim 2 -- the persona is honest -- VERIFIED

* The swap was used by the boot: `veridian-ldd guest: w24 hvc0init`
  markers exist at all only because the packed initramfs ran --
  the stock /init cannot emit them. `begin` (:46601, garbled
  `begiwn`), `mounts=0` (:59910), `hvc0 open` (:67202), `rx n=26
  data=w22-con-rx e2e-mark-0x022\x0a` (:80030), `shell exec`
  (:81284, mirror copy :87296), all on `[guest]` (the UART door).
* com1_raw does not masquerade as hvc0: `mark()` writes COM1 raw
  (ioperm 0x3f8 + outb) FIRST, then an O_NONBLOCK /dev/console
  mirror -- zero `hvc0init`/`veridian-ldd` text appears on any
  `[VMM][hvc0]` line. The doubled `shell exec` and the ` egin`
  fragment (:52753) are the /dev/console mirror copies landing
  delayed behind the tty path -- benign, mechanism-consistent with
  `console=ttyS0,115200` on the guest cmdline (:17363).
* The persona cannot fake the greeting: `w24-hvc0-init.c` embeds
  none of `w22-con-rx`, `w24hvc0-ok`, `e2e-mark`, `/proc/version`
  (grep-clean). The `data=` it reports was read off the port.
* The pack is honest: the newc walk re-emits every non-`init`
  member byte-verbatim (`data[m_off:m_next]`) and swaps only the
  `init` member body -- /bin/sh is the recipe's own busybox.

### Claim 3 -- the `can't access tty` bound -- VERIFIED

The persona opens `O_RDWR|O_NOCTTY|O_NONBLOCK` -- hvc0 is
deliberately never the controlling terminal, so busybox `sh -i`
prints exactly `can't access tty; job control turned off`. Prompt,
echoed commands, and answers are all live; the bound is disclosed
in the doc and honest.

### Claim 4 -- the w12_cfg_write pin_slot heal -- VERIFIED real

At the impl's branch point `5161d98bf` the `w12_cfg_write`
signature already carried `pin_slot: &mut u64` (grown at
w21-cf9-reset) while the w22 Con call site still passed 16 args --
a live featured-only E0061, pre-existing, not lane-caused. Sibling
w24-init-progress (`b3db53025`) landed an identical heal
mid-flight; the union kept one copy. Both `cargo check -p
vmm_smoke --target x86_64-unknown-none` directions compile clean at
`21bae1ee8`.

### Claim 5 -- stage_span + bookkeeping -- VERIFIED

`init/src/loader.rs` carries `base: 3888, limit: 4018` with the
comment chain documenting 4014 -> 4017 -> 4018 (the tip literal is
the union's own 130-demand line). TRACK-U impl row present, impl
pin 9/9 green (10,041 filtered), abi-freeze PASS (one pre-existing
provenance FAIL line the sidecar discloses), `.gitignore` negation
present, lib.rs x3 admits sorted.

## Findings

* **F-W24HCI-REV-1 (n)** -- the doc (:21) calls the receiveq "a
  device-readable queue per spec" -- the direction is backwards:
  the receiveq carries device-WRITABLE buffers per spec (the same
  sentence correctly says "writable descriptor chains");
  device-readable is the transmitq. FIXED: the parenthetical names
  the rxq device-writable (or drops the wrong direction label).
* **F-W24HCI-REV-2 (n)** -- the doc (:105-107) claims "the echoes
  precede userspace": literally falsified -- the persona is
  userspace and its `begin` marker lands at :46601, BEFORE the
  first echo at :48035. What the echoes precede is the hvc0 open
  (:67202) and the shell exec (:81284); the load-bearing clause
  ("input was consumed at fill time") is true. FIXED: the
  chronology names what the echoes actually precede (the port
  open / the shell), not userspace.
* **F-W24HCI-REV-3 (n)** -- the doc (:133) calls the :37448 census
  "the pre-boot census pair": it is mid-boot (guest cmdline
  :17363; inside the `w4 guest halt` dump at exits=4855). It is
  pre-fill (rxpend=60 proves nothing delivered), not pre-boot.
  FIXED: the census is named for what it actually precedes (the
  first fill/delivery).

## Checked and waived

* `timestamp_start == timestamp_end` in the `.cmd.txt` is a runner
  artifact (`tools/run-w3-linux-guest-r2.sh` echoes the start stamp
  at record-write time post-iteration); same shape in committed w14
  records. `features=` records kernel features; the carrier env is
  honestly recorded in the sidecar's CARRIER section and the feature
  is self-proved by the log (`w22 virtio-console present` :12659).
* The third `w22con done:` source site (:14249) never fired this
  run -- two census pairs in the log is consistent with the pin's
  sites=3 source claim, not a missing print.
* The persona `park` marker is unreachable after a successful
  `execl`; its absence is correct, not a missing marker.
* `rxst=26` records only the greeting push by design; the cmd push
  lands in `cmdst=34` -- no double-count, no omission.
* Sibling census/literal drift across earlier lanes (the base reds)
  is integrator-owned and not this lane's.

## Defect pins

Expected-red until corr; each asserts the FIXED state:

* `defect_n_w24hci_rev1_rxq_direction_label` -- the lane doc no
  longer calls the receiveq "a device-readable queue" (the spec
  direction fixed or the label dropped).
* `defect_n_w24hci_rev2_echo_timing_label` -- the lane doc no
  longer claims the ldisc echoes "precede userspace" (the chronology
  names the port open / shell instead).
* `defect_n_w24hci_rev3_census_label` -- the lane doc no longer
  calls the mid-boot census "pre-boot" (pre-fill/pre-delivery is
  the honest name).

## This lane's pins

Green re-derivation: carrier identity (sha256 + line count vs
`.cmd.txt`/sidecar); wire exchange verbatim (all 9 sink lines,
ordering stage < echo < open < answer, txb byte-exact arithmetic);
persona honesty (markers on `[guest]` only, com1_raw-first source,
no embedded content strings, verbatim member-swap pack); tty bound
(O_NOCTTY vs the job-control notice); pin_slot heal provenance
(signature-vs-callsite E0061 at `5161d98bf`, healed at HEAD);
stage_span ledger; staging one-door shape + 3 census sites +
final-only flush; zero `console.rs` bytes in the impl delta;
impl/rev scope diffs; impl docs/sidecar/pin records; rev
bookkeeping (doc, evidence dir, TRACK-U row, lib.rs x3,
.gitignore, US-ASCII). Plus the 3 `defect_n_w24hci_*` pins above.

## Corrective addendum (corr-w24-hvc0-input)

All three findings are addressed on `corr/w24-hvc0-input`
(branched off the `wave1/integration` tip carrying this
review's merge, `1876154ed`). Finding text above is unchanged;
the rows name where each correction landed. All three are
record corrections on the impl lane doc
`docs/tracku/W24_HVC0_INPUT.md` -- spec-direction, chronology,
and census-naming wording only; the mechanism was never in
doubt (the verdict is SOUND). Zero `kernel/src`/`shared`/
`init`/`libveridian`/`tools`/`vmm_smoke` bytes; the frozen
review pin file carries zero bytes in the lane delta. No
corrective carrier re-run is owed: the findings are
doc-wording defects whose evidence is already on the
committed carrier (`persona begin` :46601 < first echo
:48035 < `hvc0 open` :67202 < `shell exec` :81284; the
mid-boot census `st=1 ... rxpend=60` :37448 inside the `w4
guest halt` dump at exits=4855), so the committed carrier
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w24_hvc0_input.rs` (the queue directions re-parsed
off `vmm_smoke/src/virtio/console.rs`, the carrier's
chronology + census lines re-asserted, and the corrected
doc surfaces re-read).

| id | status | closure |
| --- | --- | --- |
| F-W24HCI-REV-1 | CLOSED | `docs/tracku/W24_HVC0_INPUT.md` no longer calls the receiveq "a device-readable queue per spec" -- the parenthetical now names the rxq "a device-writable queue per spec" (the guest posts writable descriptor chains the device fills; device-readable is the transmitq). Re-derived in `corr_rev1_rxq_direction_label_fixed` (the directions re-parsed off `console.rs` -- receiveq chains all-writable / `RxDescNotWritable`, transmitq chains all-readable / `TxDescWritable` -- plus the doc surface re-read with the wrong label gone doc-wide). |
| F-W24HCI-REV-2 | CLOSED | The lane doc no longer claims the ldisc echoes "precede userspace" -- the chronology now names what the echoes actually precede: "the echoes precede the persona's own hvc0 open and the shell" (persona `begin` :46601 < first echo :48035 < `hvc0 open` :67202 < `shell exec` :81284); the load-bearing clause "input was consumed at fill time" is kept. Re-derived in `corr_rev2_echo_chronology_fixed` (the carrier's persona/echo/open/exec ordering re-asserted off the log, then the doc surface re-read). |
| F-W24HCI-REV-3 | CLOSED | The lane doc no longer calls the :37448 census "the pre-boot census pair" -- it is now "the pre-fill census pair", named for what it actually precedes (the first fill/delivery; `rxpend=60` proves nothing delivered) and disclosed as a mid-boot snapshot inside the `w4 guest halt` dump. Re-derived in `corr_rev3_census_label_fixed` (the census line's fields + its position after the guest cmdline at :17363 re-asserted off the carrier, then the doc surface re-read). |

Defect pins: `defect_n_w24hci_rev1_rxq_direction_label`,
`defect_n_w24hci_rev2_echo_timing_label`, and
`defect_n_w24hci_rev3_census_label` assert the corrected
states and flip green on this branch with zero edits to
this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_hvc0_input.rs`.
