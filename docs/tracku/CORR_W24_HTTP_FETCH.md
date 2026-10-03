# CORR-W24 HTTP-FETCH -- corrective leg

Lane `corr-w24-http-fetch` (corr/w24-http-fetch off
origin/wave1/integration @6cea376ba, the tip carrying the
review's merge) closing all eight findings of the hostile
review `rev-w24-http-fetch`
(`docs/reviews/REVIEW-W24-HTTP-FETCH.md`, verdict REVISE --
0c/0M/4m/4n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. Seven closures are doc/record-side: the impl lane
doc, the impl sidecar, the impl TRACK-U row, the impl pin
file's comment, and `.gitignore`. F-W24HF-REV-7 is a real
state-machine fix in the :80 peer walk
(`vmm_smoke/src/linux_leg.rs`, the lane's declared test
domain). Zero `kernel/src`/`shared`/`init`/`tools` bytes.

No corrective carrier re-run is owed: the exchange stays
unreached under the same pre-existing guest-tick bound the
w24-guest-tick lane owns (the impl stays honest-PARTIAL; the
tick machinery is explicitly out of scope), and the
committed canonical carrier
(`kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log`)
stays the runtime evidence under the frozen pins. Each
fix's obligation is re-derived host-side by
`r_corr_w24_http_fetch.rs` -- the committed logs are
re-censused live and the corrected state walk is re-read
off the leg source, not paraphrased.

## Finding -> fix map

**F-W24HF-REV-1 (m) -- every surface now narrates the
frozen probe's committed trace.** The complete status-port
io trace on the carrier is five accesses: `wr v=0x0`
(reset), two reads, `wr v=0x1` (bare ACKNOWLEDGE), one
readback -- `v=0x3` (DRIVER) was never written and the
guest sysfs readback prints `status=0x00000001`, so `st=5`
is the pre-DRIVER stall exactly as the review charged.
"ACK|DRIVER written" is corrected on all three surfaces:
`docs/tracku/W24_HTTP_FETCH.md` (the stall bullet),
`kernel/logs/solo-integration/w24-http-fetch.cmd.txt`
(both status lines), and the impl pin file's tick-block
comment. Re-derived live in
`corr_rev1_stall_narrated_honestly` (the carrier's io
trace is re-walked in order and the absent `v=0x3` write
is asserted).

**F-W24HF-REV-2 (m) -- the `.gitignore` comment now names
what the committed carrier actually records.** The
carrier's :80 ledger is all-zero (`hcn=0 ... hdp=0`) with
no `w24` guest marks -- it records the env-blocked stall
verbatim (the frozen probe's five status-port accesses,
the yield-spin ifindex fail, the parked pid1, the clean
teardown) plus the two discrimination carriers proving the
stall pre-existing. The comment now says exactly that
instead of claiming "the full HTTP exchange". Re-derived
live in `corr_rev2_gitignore_names_stall` (the all-zero
ledger is re-censused off the committed log).

**F-W24HF-REV-3 (m) -- both miscounted surfaces now name
the real count, 13.** The impl pin file carries 13
`#[test]`s, re-counted live; the impl sidecar's suite line
and the TRACK-U `| w24-http-fetch |` row's pin cell both
said "11 tests" and now say 13. Re-derived live in
`corr_rev3_test_count_recounted`.

**F-W24HF-REV-4 (m) -- the TRACK-U row now names the
committed outcome for the w23 chain.** The row claimed the
w23 session's own chain ran in the same carrier
("regression: both pass"); the committed carrier's :7
ledger is all-zero (`tsy=0 ... tdp=0`) -- the `w19 netinit
fail ifindex` yield-spin parks the whole net roster before
either session's chain runs, so the w23 session is equally
unreached on this carrier. The row now names that (both
exchanges post-tick-lane targets riding the same unblock)
instead of asserting a regression pass that never ran.
Re-derived live in `corr_rev4_row_names_committed_outcome`
(the last `w15net done:` census is re-checked for the
all-zero :7 ledger and the roster-park fail).

**F-W24HF-REV-5 (n) -- the `due=` needle now names the
carrier's own value.** The sidecar's EVIDENCE bullet cited
`due=15339`, which is the stall-tip discrimination log's
value (`stall-tip-567084fe9.log`); the committed carrier's
`w23 done` line prints `due=15654`. The bullet now cites
`due=15654` -- the LAPIC-deadline commits on the carrier
under review. Re-derived live in
`corr_rev5_due_needle_own_value` (both logs re-grepped:
carrier has `due=15654` and no `due=15339`, stall-tip has
`due=15339`).

**F-W24HF-REV-6 (n) -- the endpoint-blind :80 RST arm is
named.** The `flags & W23_RST` arm fires before the
`http_lport`/`http_gip` endpoint match inside the :80
branch, so a served-port RST from any endpoint resets the
live session -- the same exposure class the w23 review
named. The lane doc's RST bullet now names it
endpoint-blind verbatim. Re-derived live in
`corr_rev6_rst_arm_named_blind` (the arm ordering is
re-derived from the leg source: RST position < endpoint
match position).

**F-W24HF-REV-7 (n) -- a FIN riding the completing ACK is
really consumed now.** This was a true state-machine gap
in the :80 peer, inherited from the :7 shape: the
`http_st == 1` (syn_rcvd) arm accepted the completing ACK
but the `http_st == 2` serving walk was `else if`-bound to
it, so a FIN flag riding the completing segment went
unconsumed and the guest's next segment landed beyond the
live edge -> `hux`. The fix in `vmm_smoke/src/linux_leg.rs`
unbinds the chain: `if self.http_st == 2` is a standalone
check following the st==1 arm, so a segment that just
completed the handshake flows through the serving arms in
the same pass -- the riding FIN is consumed into
`http_gnxt` (+1), staged FIN|ACK, st=3 (the empty-close
shape), and a riding payload would likewise reach the
request arm. The failed-completing-ACK `unx` count is
preserved: the st==1 arm's own `else` counts it, and the
catch-all is guarded `else if self.http_st != 1` so it
cannot double-count. The lane doc's completing-ACK bullet
names the corner, the fix, and the consumed shape.
Re-derived live in
`corr_rev7_fin_on_completing_ack_consumed` (the arm
structure is re-read off the leg source: no
`else if self.http_st == 2` remains, the st==2 empty-close
arm consumes gnxt + stages FIN|ACK + st=3, and the
catch-all guard is asserted).

**F-W24HF-REV-8 (n) -- the bound that fired is named
verbatim.** "The post-init park bound" named no bound that
exists. The doc now names the real one: `w15 post-userspace
bound: 8192 kernel exits`, which tripped while pid1 sat
parked in `pause()` (`nr=34` on the w18 frame) -- both
verbatim on the committed carrier. Re-derived live in
`corr_rev8_fired_bound_named` (both needles re-grepped off
the carrier; the doc asserted to name the bound and the
parked pid1, and to no longer carry the invented name).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_http_fetch.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming the assertions.
- Zero `kernel/src`/`shared`/`init`/`tools` production
  bytes; the only code touch is `vmm_smoke/src/
  linux_leg.rs` -- the declared test domain, and the
  review explicitly put the :80 peer fix in scope
  ("vmm_smoke-side, in scope").
- The w24-guest-tick lane owns the jiffies machinery -- no
  tick was implemented; the exchange stays unreached under
  the pre-existing bound and the impl stays honest-PARTIAL.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; the eight `defect_*_w24hf_rev*` pins flip green on
  the committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean; the built ELF's PT_LOAD demand re-measured against
  the `stage_span` window (`init/src/loader.rs`,
  base 3888 limit 4010) after the linux_leg change.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file and linux_leg.rs -- clean; lib.rs is
  NOT rustfmt-normalized (the crate tree is not
  rustfmt-clean at tip; authored hunks follow file house
  style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The eight defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit
  (TRACK-U row counters, decl-count censuses,
  `successor_admits`-class last-row/last-mod pins on other
  lanes) -- integrator-owned, re-aimed at the next fuse.
- `r_rev_w24_http_fetch::zero_production_bytes` -- the
  frozen review pin asserting the lane carries zero
  vmm_smoke bytes goes red by design: this lane's mandated
  F-7 fix touches `vmm_smoke/src/linux_leg.rs`. The review
  itself put the peer fix in scope; classified, not chased.
- Head-relative self-purity pins on prior lanes reading
  this lane's doc/record/vmm_smoke edits as a production
  touch of their own scope -- classify per the frozen
  predicates, never chase.
