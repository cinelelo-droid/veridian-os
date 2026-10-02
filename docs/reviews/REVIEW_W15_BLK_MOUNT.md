# REVIEW: W15-BLK-MOUNT -- hostile independent review

Lane reviewed: `feat/w15-blk-mount` (PR #198) -- the
virtio-blk bind / block-I/O boundary walk: the sibling lanes
parked the Alpine guest at the post-userspace #DF bound, and
this lane instruments the blk transport's bind progression
(`W15BlkBind` on the device status byte + guest-line token
census), commits the canonical carrier run, and reads the
boundary verdict off it: the guest never created a PCI root
bus, never wrote the status byte, never negotiated features,
never formed a virtqueue chain, and the payload could not have
bound anyway (virtio_blk absent from the Alpine 6.6.14-0-virt
image, zero-module initramfs, scratch-only `W11Disk`, no
`root=`). Reviewed at the lane tip `1083bad30` -- impl
`6dbed7ecc` + sidecar `676f0c7fc` over
`origin/wave1/integration` `52d048e41` (already an ancestor --
the fuse is a no-op on this branch). Read-only on production +
lane files; this lane adds review files only.

## Verdict: REVISE -- 0c / 0M / 0m / 5n

Every load-bearing claim re-derives SOUND from committed
artifacts: the census mechanism + wiring (per-exit poll beside
the w11 block, park-service poll, vlines at both guest-line
flush sites, `w15 blk:` printed at both census sites gated on
`w11_present`), the run-end ledger verbatim off the committed
log (`w15 blk: st=0x0 bits=0x0 trans=0 resets=0 fok=0
facc=0x0 offered=0x130000200 vlines=0`, `w14 blk done:
cfg=5,0`, `w13 pci done: cf8_wr=55 cfc_rd=52 blk=5 absent=31`,
`chains=0 in=0 out=0 rsec=0 wsec=0`), the census arithmetic
closure (8+5+4+4+31=52=cfc_rd; 54 latch writes + 1 byte-3
write = 55=cf8_wr), the zero-write verdict, the offered-bitmap
decode (0x130000200 = VERSION_1 | INDIRECT_DESC | EVENT_IDX |
VIRTIO_BLK_F_FLUSH re-derived against the committed
constants), the 7-byte empty `Scope(\_SB_)` DSDT, virtio_blk
absent from the payload (0 hits in the extracted vmlinux; the
log's own `Modules linked in:` prints empty; the committed
initramfs parses to 6 newc entries, zero `.ko`, one static
init), the scratch-MBR disk + absent `root=`, the whole boot
path verbatim (`Run /init as init process`, `w15 userspace:
rip=0x402f02 @exit=30950`, `user_exits=43 init_exits=43`), the
#DF park (`error_entry+0x14`, `CR2: 00007ffec8157ff8`,
`Fatal exception in interrupt`, `halt_entries=0` -- the
halt-arm site never fired, so the single `w15 blk:` print is
the run-end one), the committed + .gitignore-negated +
sha256-paired canonical log (201,886 lines; `43aa6f65`...),
zero `kernel/src`/`shared`/`tools` bytes on the lane delta,
sorted lib.rs admits + END decl, and the base-tip
conflict-block heal correctly disclosed in the sidecar. Five
notes: the `w15_blk_line_hit` token set is unbounded
(`virtio1` would match `virtio10`..`virtio19`, `vda` matches
`drvdata` and any `*vda*` path -- the instrument is looser
than the lane's own bounded `vda:` absence proof), the doc's
"OVMF preboot or the guest's own probe walk" hedge is already
resolved by committed evidence (every conf1 exit RIP is guest
kernel text; the guest printed `PCI: Using configuration type
1 for base access`), `resets` counts observed
transitions-into-0 -- not reset writes -- contra the docs'
"is visible" phrasing, the sidecar's "gated on `w11_present`
like the sibling" is imprecise (sibling census lines print
unconditionally; `w15 blk:` is the only line elided), and the
doc's verbatim excerpt reorders the run-end block
(`w14 blk done:` shown before `w15 blk:`; the log prints
`w14 done:` -> `w15 blk:` -> `w14 blk done:`).

## Re-derivations (zero trust, against committed artifacts)

### Claim 1: the census mechanism is real and correctly wired -- SOUND

`vmm_smoke/src/linux_leg.rs`: `W15BlkBind { last, bits,
trans, resets, vlines }` (:2479); `w15_blk_bind_poll` (:2491)
samples `tp.device_status()`, ORs into `bits`, counts `trans`
on change and `resets` on transitions into 0 (see F-3 for the
semantics the docs assign it). `w15_blk_line_hit` (:2509) is
the six-token guest-line census. `w15_blk_bind_print` (:2523)
emits `st= bits= trans= resets= fok= facc= offered= vlines=`
-- the live status byte, the accumulator, the FEATURES_OK
latch, both feature bitmaps, the line count.

Wiring re-derived, not trusted: `blk_bind` is a `W15Park`
field (:469) polled inside the park-service quantum (:609,
after `w14_poll`); `w15_blk_bind` is constructed beside
`w14_cen` (:3422) and polled per serviced exit inside the
`w11_present` block (:4320, beside the sibling `w14_poll`
:4319 -- cadence parity by construction); `w15_blk_line_hit`
runs at both guest-line flush sites (:4607 mid-line loop,
:6164 final flush); `w15_blk_bind_print` runs at both census
sites inside `if w11_present` (:5590 halt-arm, :6289 run-end).
The per-exit sample really can see every transition: the
status byte is an io-surface write that commits atomically
inside the model before the exit class lands.

### Claim 2: the run-end ledger is verbatim -- SOUND

Committed log tail `kernel/logs/w15-blk-mount/
carrier-release.host-smp1-m768.log` :201876-:201884, checked
line-by-line:

- `w13 pci done: cf8_wr=55 cf8_rd=2 cfc_wr=0 cfc_rd=52 hb=8
  blk=5 net=4 rng=4 absent=31 dis=0 mal=0 ro=0` (:201876)
- `w14 done: q_live=0 maps=0 bell=0 chains=0 empty=0 in=0
  out=0 flush=0 getid=0 other=0 rsec=0 wsec=0 ok=0 ioerr=0
  irq=0 held=0 serr=0 rxq=0 reset=0` (:201880)
- `w15 blk: st=0x0 bits=0x0 trans=0 resets=0 fok=0
  facc=0x0 offered=0x130000200 vlines=0` (:201881)
- `w14 blk done: cfg=5,0 bar=0,0 capwr=0 en=0 fm=0
  vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0
  dec=0,0,0,0 msi=0,0,0,0,0,0` (:201882)
- `w15 done: halt_entries=0 wake_deliveries=0
  resumed_exits=0 park_polls=0` (:201883)
- `w15 done: kernel_hi=1 user_exits=43 init_exits=43
  first_rip=0x402f02 @exit=30950 last_rip=0x402701` (:201884)

`w15 blk:` appears exactly once in the whole log (:201881) --
the halt-arm site never fired (`halt_entries=0`), consistent
with the parked-not-halted bound. The doc's claim that the
line is emitted at both SITES is true of the wiring; only the
run-end site is exercised in this run. (The doc's verbatim
excerpt misorders the block -- F-5.)

Arithmetic closure re-derived: hb+blk+net+rng+absent =
8+5+4+4+31 = 52 = cfc_rd; cf8_wr=55 = 54 latch writes + 1
byte-3 write to 0xCFB (the type-1 probe's latch alias);
w13 `blk=5` and w14 `cfg=5,0` are the same five reads under
both attributions; `dis=0 mal=0 ro=0` say nothing malformed
was ever offered to the decoder.

### Claim 3: the five blk reads are the guest's own probe walk -- SOUND (stronger than the doc states; F-2)

All 109 conf1-door exits in the log (`qual=0xcf8/0xcfb/
0xcfc/0xcfe*`) carry `rip=0xffffffff8...` -- guest kernel
text, zero exceptions (re-derived: `grep qual=0xcf | grep -cv
rip=0xffffffff8` == 0). Two distinct guest phases are
visible: the early type-1 sanity latch at ~log :34402
(alternating `qual=0xcf80003`/`0xcfe0009`/`0xcfe0008` at
rip=0xffffffff819a24ab/24b5/2455 -- the `pci_check_type1`
signature) and the presence-walk burst (rip
0xffffffff82a21e.. -- the `pci_direct_*` slot loop). The
guest printed `PCI: Using configuration type 1 for base
access` (:112005) and never printed `PCI host bridge to bus`,
`PCI: Probing`, or `pci_bus` (all zero hits). OVMF
contributed no conf1 traffic at all -- the doc's hedge
("Whether the five blk reads are OVMF preboot or the guest's
own probe walk") is already resolved by the committed RIP
attribution and need not be hedged.

### Claim 4: the boundary verdict -- SOUND

`cfg=5,0` + `cfc_wr=0`: five config reads on the blk
function, zero config writes -- a conf1-class presence walk
only, no probe-drive of the device. `st=0x0 bits=0x0
trans=0 resets=0`: the virtio status byte was never written
through the whole run (bits OR-accumulates every observed
value; a reset-before-first-poll is the only invisible write
-- F-3). `fok=0 facc=0x0`: FEATURES_OK never latched, no
feature bitmap accepted. `offered=0x130000200` re-derived
against the committed constants: VERSION_1 (bit 32) |
INDIRECT_DESC (bit 28) | EVENT_IDX (bit 29) |
VIRTIO_BLK_F_FLUSH (bit 9 = 0x200) -- `TRANSPORT_FEATURES |
BLK_FEATURES` at vmm_smoke/src/virtio/pci.rs + blk.rs
verbatim. `chains=0 in=0 out=0 rsec=0 wsec=0` on the sibling
blk ledger: zero virtqueue chains, zero block I/O. `vlines=0`:
no guest line carried any of the six tokens. The composite
"never negotiated, never bound, never did block I/O" verdict
is exact.

### Claim 5: the empty DSDT stub -- SOUND

`vmm_smoke/src/boot/acpi.rs:42`: `pub const DSDT_AML: [u8; 7]
= [0x10, 0x06, 0x5C, 0x5F, 0x53, 0x42, 0x5F];` -- a 7-byte
`Scope(\_SB_)` with an empty body, the only ACPI content the
vmm authors. No `Device(PCI0)`/`\_SB.PCI0` model exists, so
the guest's ACPI enumeration finds no PCI root bus to create
(consistent with Claim 3's zero root-bus prints). Bound A
holds verbatim.

### Claim 6: virtio_blk is absent from the payload -- SOUND

Re-derived three ways. (a) The committed bzImage is Alpine
6.6.14-0-virt; extracted vmlinux (33.8 MB ELF, this review's
own offline extraction) carries zero `virtio_blk`/`virtblk`
symbol or string hits -- the driver is not built-in.
(b) The committed initramfs parses to 6 newc entries, zero
`.ko` modules, one static 0o100755 `/init` with no module
loader -- a `=m` build could not load anyway. (c) The
committed log's own panic frame prints `Modules linked in:`
with an empty list (:178273) -- consistent with a module-free
guest, so the absence is visible in the committed evidence
itself. Bound B holds verbatim.

### Claim 7: the disk is scratch-only, no root= named -- SOUND

`W11Disk` is the 16,384-sector scratch MBR image (created
per-run under target/, never a mountable Alpine root), and
the guest cmdline is `console=ttyS0,115200
earlycon=uart,io,0x3f8,115200 nokaslr rdinit=/init rodata=off`
-- no `root=`, so even a bound virtio_blk would have had no
mount target. Bound C holds verbatim.

### Claim 8: the boot path + park are verbatim -- SOUND

`Run /init as init process` (:160369), `w15 userspace:
rip=0x402f02 @exit=30950` (:160385), `RIP:
0010:error_entry+0x14/0x140` (:163131), `CR2:
00007ffec8157ff8 CR3: 0000000003cd6000` (:172611), `Modules
linked in:` empty (:178273), `Kernel panic - not syncing:
Fatal exception in interrupt` (:191248), repeated panic-frame
dumps through :192614+, `w15 done: halt_entries=0` (:201883)
-- the sibling post-userspace #DF bound on a user-VA entry
stack, parked verbatim as the docs claim. Bound D holds; the
fuse note correctly names that the wave advanced past it
(the LAPIC-door fix + serial8250 quiet halt landed in
w15-exception-delivery) without re-dating the lane's own
bound.

### Claim 9: guest-line honesty + vlines semantics -- SOUND verdict, loose instrument (F-1)

`vlines=0` in the committed run is trustworthy: zero guest
lines carry `virtio_blk`, `virtio-pci`, `virtio0..2`, or
`vda` at all (grep-verified: no `vda` substring anywhere in
the 201,886-line log). But the token set is unbounded --
`vda` matches `drvdata` and any `*vda*` path; `virtio1` and
`virtio2` would match `virtio10`-`virtio19`/`virtio20`+
device names on a busier guest -- and `virtioN` names are not
blk-attributable anyway (enumeration order, not function).
The instrument is looser than the lane's own absence proof,
which pins the bounded `vda:`/`vda1` forms.

### Claim 10: print-site gating -- mechanism SOUND, "like the sibling" imprecise (F-4)

`w15_blk_bind_print` sits inside `if w11_present` at both
sites (:5590, :6289) -- true. But the sibling
`w14_census_print` (:2415) is called UNCONDITIONALLY at both
sites (:5589, :6284); `present` only feeds the `q_live` bit
inside the line, and `w14_msix_done` prints unconditionally
too (:6295-:6297). `w15 blk:` is the only census line elided
entirely when the device is absent -- the sidecar's "gated on
`w11_present` like the sibling" misdescribes the parity.

### Claim 11: resets visibility -- mechanism SOUND, docs overclaim (F-3)

The poll counts `resets` only on transitions INTO 0
(:2497-:2502); a write of 0 while the byte is already 0 --
including a reset as the device's FIRST write -- produces no
transition and is invisible (indistinguishable from
never-touched). The doc's "reset writes (a probe that fails
visibly instead of silently)" and the ADR's "a probe that
writes `0` on failure is visible, not silent" assert a
visibility the field does not have. This run's verdict is
unaffected (`bits=0x0` covers every write that produced any
nonzero state; only the write-0-at-0 case is invisible, and
that case carries no bind progression), but the docs
overclaim the instrument's coverage.

### Claim 12: canonical log integrity -- SOUND

`kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768
.log` committed (201,886 lines), the .gitignore negation
`!kernel/logs/w15-blk-mount/**/*.log` present (:44), and the
run record pairs `iter1_log_sha256=
43aa6f65a088f64befdf4b7f3c2a0a1850e080ab5495aff3ef7c54dd292feebf`
to the committed file (recomputed here -- matches).
`marker_misses=0`; `timestamp_start==timestamp_end` is the
runner's own post-run stamp shape (same as the sibling's
record), not a lane artifact.

### Claim 13: zero production bytes + bookkeeping honesty -- SOUND

`git diff origin/wave1/integration...origin/feat/w15-blk-mount`
(merge-base `52d048e41`, the current tip -- impl already
carries it) touches only docs, the canonical log + cmd.txt,
the host pin file, lib.rs admits, TRACK-U, .gitignore, and
`vmm_smoke/src/linux_leg.rs` (test-domain census) -- zero
`kernel/src`/`shared`/`tools` bytes, as claimed. The lib.rs
MODS/ROWS admits are sorted and the END decl carries the
hatch comment; the impl's `rows==616` literal is the one pin
this review's own +1 END row legitimately stales
(integrator-owned expected-red; the last-row/last-mod hatches
absorb it). The base-tip heal (a committed unmerged conflict
block in linux_leg.rs on base `892c9e006`, healed to union)
is disclosed in the sidecar's BASE-TIP HEAL section -- the
disclosure class F-W15ED-REV-2 burned the exception-delivery
lane for is handled correctly here.

## Findings

### F-W15BM-REV-1 (n): the vlines token set is unbounded and not blk-attributable

`w15_blk_line_hit` (:2509-:2515) matches `line.contains("vda")`
-- `drvdata`, `/sys/.../vda*`, any `*vda*` path would count --
and `virtio0`/`virtio1`/`virtio2` would match `virtio10`+
device names on a guest with more virtio functions; the
`virtioN` names are enumeration-ordered and cannot attribute
a line to the blk function anyway. The lane's own absence
proof pins the bounded forms (`vda:`, `vda1`) -- the
instrument is looser than the proof. In this run the count
is honestly zero; on a busier guest the field inflates on
non-evidence lines. Correct state: bounded tokens (e.g.
`vda:`, `vda1`, `/dev/vda`, word-matched `virtio_blk`), or
the field documented as generic-virtio-activity rather than
blk-bind evidence.

### F-W15BM-REV-2 (n): the OVMF hedge is already resolved by committed evidence

Doc lines 99-100 hedge: "Whether the five blk reads are OVMF
preboot or the guest's own probe walk, the zero-write verdict
is identical." The hedge is unnecessary: every conf1-door
exit in the committed log carries a guest-kernel-text RIP
(`0xffffffff8...`, 109/109), the early `0xCFB`-write/`0xCFE`
burst at ~:34402 is the type-1 sanity signature
(`pci_check_type1`), the presence-walk burst's RIPs sit in
`pci_direct_*` text, and the guest itself printed `PCI:
Using configuration type 1 for base access` (:112005). The
reads are provably the guest's own. Correct state: the doc
states the attribution (RIP provenance + the type-1 print)
instead of hedging.

### F-W15BM-REV-3 (n): `resets` counts transitions-into-0, not reset writes

The poll increments `resets` only inside `st != c.last` when
the new value is 0 -- an observed transition INTO 0. A reset
write while the status byte is already 0 (including a reset
as the first-ever write) produces no transition and is
invisible to the census. The doc's "reset writes (a probe
that fails visibly instead of silently)" and the ADR's "a
probe that writes `0` on failure is visible, not silent"
overclaim: the invisible case is exactly the one the
verdict's `bits=0x0` reading relies on. Correct state: the
docs scoped (the field counts observed transitions into 0;
a write-0-at-0 is indistinguishable from untouched) or the
census counts write-door resets.

### F-W15BM-REV-4 (n): "gated on w11_present like the sibling" is not the sibling's shape

The sidecar claims the `w15 blk:` print is "gated on
`w11_present` like the sibling". The sibling census prints
unconditionally at both sites (`w14_census_print` :5589/:6284
and `w14_msix_done` :6295+); presence only feeds the `q_live`
field inside the sibling's own line. `w15 blk:` is the only
line skipped entirely on an absent device. The mechanism is
right (an absent device prints nothing); the parity claim is
wrong. Correct state: the sidecar states the asymmetry --
e.g. "gated on `w11_present`; unlike the sibling census
lines, the w15 line is elided when the device is absent".

### F-W15BM-REV-5 (n): the verbatim excerpt reorders the run-end block

The doc's excerpt block (:56-:59) prints `w13 pci done` ->
`w14 blk done` -> `w15 blk` -> `w14 done: q_live`; the
committed log's own order is `w13 pci done` -> `w13 done:
rng` -> `w14 done: q_live` -> `w15 blk:` -> `w14 blk done:`
(:201876-:201882). Every excerpted line is verbatim, but the
relative order is not the log's and the reorder is unmarked
-- material here only because the lane's stated reason for a
separate `w15 blk:` line was preserving sibling ordering
pins. Correct state: the excerpt in log order or marked as
reordered.

## What this review adds

Review files only -- zero production/lane bytes:
`docs/reviews/REVIEW_W15_BLK_MOUNT.md` (this file),
`kernel/tests/r01a-host/src/r_rev_w15_blk_mount.rs` (12 green
re-derivation pins + 5 expected-red `defect_*` pins asserting
the correct state), TRACK-U `| w15-blk-mount-rev |` END row,
lib.rs x3 admits (sorted MODS insert before
`r_rev_w15_exception_delivery`, ROWS insert after the impl
row -- pair-adjacent and sorted -- END decl with the
successor_admits hatch), sidecar
`kernel/logs/solo-integration/rev-w15-blk-mount.cmd.txt`.

## Corrective addendum (corr-w15-blk-mount)

The corrective lane `corr/w15-blk-mount` (branched off this
review's head `df2188721`, fused with the `wave1/integration`
tip `f252f4e15` -- union-merge; the rev head was already merged,
the fuse brought the w15-net-bind impl/rev rows in ahead) lands
the fix each defect pin names -- all five
`defect_*_w15bm_rev*` pins assert the correct state and flip
green with zero edits to this file's findings or the review
pin file.

| id | status | closure |
| --- | --- | --- |
| F-W15BM-REV-1 | CLOSED | `w15_blk_line_hit` now matches only bounded forms -- `virtio_blk`, `virtio-pci`, and the `vda` family as `vda:`/`vda1`/`/dev/vda` (the same forms the lane's own absence proof pins); the enumeration-ordered `virtioN` names are dropped entirely since they cannot attribute a line to the blk function |
| F-W15BM-REV-2 | CLOSED | the lane doc now states the attribution instead of hedging: every conf1-door exit RIP is guest kernel text (`rip=0xffffffff8*`, 109/109), the 0xCFB/0xCFE burst is the `pci_check_type1` sanity signature, the presence-walk burst sits in `pci_direct_*` text, and the guest printed `PCI: Using configuration type 1 for base access` |
| F-W15BM-REV-3 | CLOSED | the lane doc + ADR scope `resets` to observed transitions into 0 and name the invisible case (a write-0-at-0, including a first-write reset, is indistinguishable from untouched; `bits` covers every nonzero state) -- the "is visible" overclaim is gone from both files |
| F-W15BM-REV-4 | CLOSED | the impl sidecar now states the asymmetry verbatim: `w15 blk:` is gated on `w11_present`, and unlike the sibling census lines (which print unconditionally -- presence feeds only the `q_live` field) it is elided entirely when the device is absent |
| F-W15BM-REV-5 | CLOSED | the section-2 excerpt block now shows the run-end block in the committed log's own order: `w13 pci done` -> `w14 done: q_live` -> `w15 blk:` -> `w14 blk done:` |

Defect pins: `defect_n_w15bm_rev1_vlines_tokens_bounded`,
`defect_n_w15bm_rev2_ovmf_hedge_resolved`,
`defect_n_w15bm_rev3_resets_visibility_scoped`,
`defect_n_w15bm_rev4_sibling_gating_parity`,
`defect_n_w15bm_rev5_excerpt_log_order` -- green on the corr
tree via the artifact fixes above.
