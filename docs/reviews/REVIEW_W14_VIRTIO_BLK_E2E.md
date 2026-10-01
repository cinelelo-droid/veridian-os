# REVIEW: W14-VIRTIO-BLK-E2E -- hostile independent review

Lane reviewed: `feat/w14-virtio-blk-e2e` (PR #180) -- the
virtio-blk datapath "proven end-to-end" by a real guest plus a
run ledger. Reviewed at fused head `cf0289def` (impl head
`4b6c694b5` merged with the `origin/wave1/integration` review-start
tip `8331c706f`; OURS-additive union, both sides kept sorted).
Read-only on production + lane files; this lane adds review
files only.

## Verdict: REVISE -- 0c / 1M / 0m / 3n

The model-side core is sound: zero new device-model bytes
re-derives (the merge-base..impl diff touches no `blk.rs` /
`pci.rs` / `queue.rs` byte), and the merged w11 `VirtioBlk`
genuinely is the spec 5.2 datapath -- queue notify, chain walk,
direction gates, status byte, FLUSH latch, IOERR-as-completion
all verified in code AND re-driven end-to-end host-side. The leg
wiring (shared census, staged feed, halt-arm ordering, the
400-byte latch-window fix) re-derives verbatim from committed
source. What does NOT hold: the carrier evidence itself is not
committed (the lane's own `carrier_log_verbatim` pin panics on a
clean checkout -- 11/12, not the claimed 12/12), so every
log-side claim is asserted rather than re-derivable; the census
carries two structurally dead fields; and two coverage claims
overstate what the pins assert.

## Re-derivations (zero trust, against committed artifacts)

### Claim: "zero new device-model bytes" -- SOUND

`git diff --name-only f0f833ca6..4b6c694b5` (merge-base..impl
head): zero bytes in `vmm_smoke/src/virtio/{blk,pci,queue}.rs`,
`vmm_smoke/src/boot/*` except `uart16550.rs` (+9: the
`queue_staged` thin wrapper), zero `kernel/src/**`, zero
`shared/src/**`. The lane's diff is `linux_leg.rs` (census +
staged feed) + uart wrapper + pin file + docs/sidecar. The claim
holds verbatim.

And the merged model really honors the spec datapath (re-derived
against `vmm_smoke/src/virtio/blk.rs` + `pci.rs` + `queue.rs`,
then re-driven host-side through the leg's own helpers):

- notify: `doorbell` -> `notify_decode` -> `service`; the leg's
  NPF arm routes `(p0 & !0xFFF) == notify_bar_base()` -- the
  doorbell GPA is `queue_notify_gpa(Q_REQ)`, same page.
- chain walk: split-ring desc/avail/used over driver-written
  GPAs; `BlkChain{head, descs, req_type, sector, bytes, status}`.
- direction gates: whole-chain check before any byte moves --
  IN/GET_ID require writable data descs, OUT requires
  non-writable; violation -> `fail()` (NEEDS_RESET latch), never
  a partial transfer.
- status byte: `tail.addr + tail.len - 1`; `written` =
  `bytes+1` for IN/GET_ID else 1 -- matches spec `used.len`.
- FLUSH gated on negotiated `VIRTIO_BLK_F_FLUSH`;
  GET_ID serves `serial()` padded to `GET_ID_LEN` = 100.
- IRQ path: `complete_and_raise` -> used post +
  `raise_queue_irq` -> `needs_irq` -> spec 2.7.10
  `vring_need_event` (wrap-aware `(old,new]` window) under
  EVENT_IDX, `avail.flags` NO_INTERRUPT otherwise ->
  `InjectDecision{Inject|Masked|Unmapped|Disabled}`; `Ok(None)`
  = suppressed. The PBA bit sets on Masked -- the census's `held`
  bucket.
- errors: routed violations latch `needs_reset`; backend
  failure returns `S_IOERR` as a status byte -- a completion,
  never a violation.

### Claim: "12 pins drive the REAL model end-to-end" -- PARTIAL (F-3, F-4)

Re-run on the committed tree (`r_w14_virtio_blk_e2e` filter):
11 pass, `carrier_log_verbatim` panics on the absent log
(F-1). Of the 12, exactly 7 drive the real `VirtioBlk` +
`GuestMem` + queue engine end-to-end; 5 are source/evidence
anchors (`leg_census_and_feed_anchors`, `script_is_real_guest_work`,
`model_surface_unchanged`, `carrier_log_verbatim`,
`evidence_and_bookkeeping`). The lane doc's own table claims
"12 tests, all driving the real VirtioBlk" -- an over-claim
(F-4a). Within the 7, every asserted shape is code-real: driver-set
GPAs land `queue_engine(..).is_some()`; the doorbell GPA routes
into `service`; IN returns image bytes `{head:0, descs:3,
bytes:512, status:S_OK}` + used `(0,513,1)`; unwritten sectors
zero-fill; OUT->FLUSH->readback lands the probe bytes and
`flushed` counts; GET_ID lands `veridian-w11-scratch` + zero pad;
armed MSI-X yields `Inject{0xFEE0_0000,0x51}`, masked yields
`Masked`; a failing backend completes `S_IOERR` with no reset
latch. No pin asserts model behavior the code cannot do.

The one coverage lie inside the table: the door pin's doc row
claims "EVENT_IDX suppresses the spec-conformant second kick" --
but the test negotiates EVENT_IDX *out* ("so every completion
lands a decision") and asserts only `Inject`/`Masked`. The
suppression machinery is real (`needs_irq` -> `vring_need_event`
-> `Ok(None)`) and this review drives it (see
`eventidx_suppression_live_rederived`) -- but no committed pin
asserts it. F-3.

`model_surface_unchanged` asserts presence of 13 symbol needles
only -- a model edit that keeps the needles passes it; the
"unchanged" property it names is only true via the zero-byte
diff, which the pin cannot see. F-4b.

### Claim: carrier tail dead-parks in `pv_native_safe_halt` before `virtio_blk_init` -- UNVERIFIABLE (F-1)

`kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.log`
is absent from the impl tree. `.gitignore:11` carries a blanket
`*.log`; every sibling carrier lane adds a `!kernel/logs/<lane>/**`
negation (w13-pci-hostbridge :26, w14-userfault-thread7 :28) and
commits the log. This lane committed only the `.cmd.txt`. On a
clean checkout `read_anchor(KLOG)` panics
("[R01A-HARNESS-ENV] ... not readable") -- the lane's own
`carrier_log_verbatim` fails; the lane's claimed "own pins 12/12
green" is 11/12 on committed artifacts. The sidecar's "RESULT:
carrier-release.host-smp1-m768.log committed verbatim under
kernel/logs/w14-virtio-blk-e2e/" is false as written -- the
`.cmd.txt` is committed, the `.log` is not.

Mechanism side re-derives: the "exit-debited interrupt model"
attribution is derivable from committed leg source -- each
serviced exit runs `pit2.tick()` + `lapic.tick()` and the PIT
IRQ0 feeder, so a guest parked in `safe_halt` accrues exits
without progress. The census plumbing also re-derives:
`w14_census_print` is a bare call at the halt arm and again at
teardown, so the all-zero `q_live=0 maps=0 ...` ledger would
print had the guest never kicked the door. But the log-side
assertions themselves -- dead-park RIP inside
`pv_native_safe_halt`, `virtio_blk_init` initcall6 never running,
the `No irq handler` lines, both `w14 done:` lines, the park
marker -- cannot be checked against any committed artifact.
Asserted, not re-derivable.

### Claim: run record + log pairing, timestamps distinct -- PARTIAL (F-1)

`carrier-release.host-smp1-m768.cmd.txt` is committed: 18 lines,
`iter1_terminal_marker=observed`, `iter1_marker_misses=0`,
`exit_status=0`, `mode=linux-guest-carrier`, `smp=1`,
`memory_mib=768`. `timestamp_start` == `timestamp_end` =
2026-10-01T14:15:10+00:00 is honest runner shape, not a defect:
`tools/run-w3-linux-guest-r2.sh` writes both fields post-`run_one`
in its record block (~L424-478). But `iter1_log_sha256=
d6420d8936642ae2bc951e63e62daac171e25cf4d8f9b7fc1d433aa1bfdcbe46`
pairs with nothing -- the artifact it hashes is absent. The
marker observation is unverifiable for the same reason.

### Claim: the one fixed failure (rev pin 400-byte latch window) -- SOUND

The fix is in the committed diff: the halt arm carries a bare
`w14_census_print(w11_present, &w11_blk, &w14_cen);` call before
`w9_halt_census(&gmap, vcpu_cptr)`. On the impl branch the latch
needle lands at arm+291 B (< 400); on the fused tree the w13
comment carries it inside the window at ~arm+230. The
"narrative" matches the code.

### Claim: zero kernel/src/shared bytes -- SOUND

merge-base..impl diff: zero `kernel/src/**` and `shared/src/**`
bytes. vmm_smoke is test-domain.

## Findings

### F-W14BE-REV-1 (M) -- the carrier evidence is not committed

`kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.log`
is absent: `.gitignore`'s blanket `*.log` applies and the lane
never added the `!kernel/logs/w14-virtio-blk-e2e/**` negation
every sibling carrier lane carries (w13-pci-hostbridge :26,
w14-userfault-thread7 :28 -- and their logs are tracked).
Consequences on the committed tree: (a) the lane's own
`carrier_log_verbatim` pin panics -- the claimed "12/12 green"
is 11/12, verified by re-run; (b) the run record's
`iter1_log_sha256` + `iter1_terminal_marker=observed` pair with
nothing; (c) every carrier-side claim (the pv_native_safe_halt
dead-park, virtio_blk_init initcall6 ordering, `No irq handler`
lines, the all-zero `w14 done:` census at halt arm and teardown,
the park marker) is asserted, not re-derivable; (d) the lane
sidecar's "log committed verbatim" sentence is false.
Correct state: the log committed AND the `.gitignore` negation
landed AND the record's sha256 pairs the committed bytes (the
sibling-lane convention verbatim).
Defect pin: `defect_m_w14be_rev1_carrier_log_uncommitted`.

### F-W14BE-REV-2 (n) -- `wsec` and `other` are structurally dead census fields

`cen.sec_w += u64::from(c.bytes) / 512` sits in the REQ_OUT arm,
but `BlkChain.bytes` is never set on the OUT path -- `service()`
increments `bytes` only in the REQ_IN else-branch
(`blk.rs:~556`); the field's own doc says "Data bytes moved
(IN/GET_ID: written to guest; OUT: read)" yet OUT leaves it 0
by construction. `wsec` can never be nonzero; sectors written are
recorded nowhere. Second, `cen.req_other` can never be nonzero:
every type outside {IN,OUT,FLUSH,GET_ID} returns `Err` in the
dispatch (`FeatureNotNegotiated`/`UnknownType`) before a chain
completes, so the `_ =>` census arm is unreachable -- those hits
surface only as `serr`. Worse, the lane's own
`leg_census_and_feed_anchors` pins `cen.sec_w += u64::from(c.bytes)
/ 512` verbatim, entrenching the dead line. Same class as
w13phb's write-only `malformed` ledger (F-3 there).
Correct state: the OUT chain reports bytes moved per the model's
own doc (or the leg drops/stops feeding `sec_w` from a dead
field), AND `req_other` is dropped or named unreachable in the
docs.
Defect pin: `defect_n_w14be_rev2_dead_census_fields`.

### F-W14BE-REV-3 (n) -- EVENT_IDX suppression claimed, never pinned

The lane doc's pin table claims
`completions_post_used_ring_and_door_decides` binds "EVENT_IDX
suppresses the spec-conformant second kick", and ADR section 7
claims "EVENT_IDX is negotiated -- with the driver's used_event
gate armed, spec-conformant IRQ suppression applies". No
committed pin asserts it: the door test negotiates EVENT_IDX out
"so every completion lands a decision". The machinery is real
and pinnable -- this review's `eventidx_suppression_live_rederived`
drives it: with EVENT_IDX negotiated and `used_event` armed past
the next publish, a completed chain posts used AND returns
`step.irq == None`. The claim names coverage the pins do not
provide.
Correct state: a pin (in the lane's pin file or the corr lane's)
arms `used_event` and asserts a suppressed completion, OR the
lane doc table + ADR scope the claim to armed/masked.
Defect pin: `defect_n_w14be_rev3_door_coverage_overclaimed`.

### F-W14BE-REV-4 (n) -- pin-coverage claims overstate what pins assert

(a) "12 tests, all driving the real `VirtioBlk` + `GuestMem` +
queue engine" -- 7 do; 5 are source/evidence anchors (the doc
itself lists them as anchors). (b) `model_surface_unchanged`
names a property it cannot detect -- it asserts 13 symbol
needles exist; a model edit that preserves them still passes.
The "unchanged" claim is real only via the zero-byte diff.
Correct state: the doc scopes the driving count honestly (e.g.
"7 drive the model end-to-end; 5 anchor the leg/evidence
surface"), AND the pin is renamed to what it asserts (presence
anchor) or deepened to a distinguishing invariant.
Defect pin: `defect_n_w14be_rev4_pin_claims_overcount`.

## Pins

`kernel/tests/r01a-host/src/r_rev_w14_virtio_blk_e2e.rs` --
13 tests: 9 green re-derivations (integrated spec datapath pass;
notify decode + door decisions; IOERR-as-completion;
EVENT_IDX suppression driven live; leg wiring + staged feed +
the 400-byte window; script legality + zero model-byte anchors;
the exit-debited mechanism; run-record honesty; review
bookkeeping) and the four `defect_*` pins above, expected-red on
this tree and green when a corr lane lands the named fix.

## Corrective addendum (corr-w14-virtio-blk-e2e)

The corrective lane `corr/w14-virtio-blk-e2e` (branched off this
review's head `162a44e8d`; the `wave1/integration` tip `8331c706f`
is already inside via the review-start fuse `cf0289def`) lands
the fix each defect pin names -- all four `defect_*_w14be_rev*`
pins assert the correct state and flip green with zero edits to
this file's findings or the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W14BE-REV-1 | CLOSED | `!kernel/logs/w14-virtio-blk-e2e/**/*.log` negation landed in `.gitignore`; the carrier re-ran on the corr tree and `carrier-release.host-smp1-m768.log` is committed with the regenerated `.cmd.txt`'s `iter1_log_sha256` pairing its bytes |
| F-W14BE-REV-2 | CLOSED | `BlkChain.bytes` accumulates on REQ_OUT in `blk.rs` (the field's own "OUT: read" doc) so `sec_w` counts real sectors; `req_other` counts unhandled req_types on `w11_service`'s Err arm (`FeatureNotNegotiated`/`UnknownType` reject before completing) and the docs name the unreachable Ok `_` arm |
| F-W14BE-REV-3 | CLOSED | `eventidx_suppression_pinned` in `r_corr_w14_virtio_blk_e2e.rs` negotiates EVENT_IDX on, arms `used_event` past the publish window, and asserts `step.irq == None` with the used ring still posting |
| F-W14BE-REV-4 | CLOSED | the lane doc scopes "12 tests" to 7 model-driving + 5 leg/evidence anchors; `model_surface_unchanged` renamed `model_surface_presence_anchors` (a presence anchor, not a diff-property) |

Defect pins: `defect_m_w14be_rev1_carrier_log_uncommitted`,
`defect_n_w14be_rev2_dead_census_fields`,
`defect_n_w14be_rev3_door_coverage_overclaimed`,
`defect_n_w14be_rev4_pin_claims_overcount` -- green on the corr
tree via the artifact fixes above.
