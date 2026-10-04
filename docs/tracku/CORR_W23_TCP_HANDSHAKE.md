# CORR-W23 TCP Handshake -- corrective leg

Lane `corr-w23-tcp-handshake` (corr/w23-tcp-handshake off
origin/wave1/integration @61851b2f5, the tip carrying the
review's merge) closing all three findings of the hostile
review `rev-w23-tcp-handshake`
(`docs/reviews/REVIEW-W23-TCP-HANDSHAKE.md`, verdict REVISE --
0c/0M/2m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w23_tcp_handshake.rs`) and
zero edits to the review doc's findings (append-only corrective
addendum) -- the defect pins flip green via real fixes:
narration/record corrections on the impl lane's own surfaces
(impl doc, impl pin header comment, impl sidecar, impl TRACK-U
row) plus the census-admit restore in
`kernel/tests/r01a-host/src/lib.rs` the review surfaced. Zero
`kernel/src`/`shared`/`init`/`vmm_smoke`/`tools` bytes.

No corrective carrier re-run is owed: all three findings are
narration/record defects (one is integrator-owned census drift
the review surfaced) -- the committed canonical carrier log
stays the runtime evidence under the frozen pins. Each fix's
behavioral obligation is re-derived host-side by
`r_corr_w23_tcp_handshake.rs` instead.

## Finding -> fix map

**F-W23TCP-REV-1 (m) -- "close() emits the final ACK"
misattributed the emission.** The committed carrier log
falsifies the attribution by order: `[vmm_smoke] w23 tcp
closed` lands at :262892 -- BEFORE `w23 shutw rc=0` (:263910),
`w23 eof rc=0` (:264912), and `w23 close rc=0` (:265771). The
final ACK is the guest TCP stack's automatic ACK of the peer's
FIN on FIN|ACK receipt -- the TIME_WAIT transition, which the
guest's own `/proc/net/tcp` dump shows at :274035 (state `06`);
`close()` on a TIME_WAIT socket emits no segment. Guest marks
drain byte-wise through COM1 VM-exits, so the wire's `closed`
lands ~1000 mark-lines before the drained post-shutdown marks.
Corrected on all four surfaces: `docs/tracku/
W23_TCP_HANDSHAKE.md` (the session narrative now names the
guest stack's emission on FIN|ACK receipt and the drained-marks
ordering), the impl TRACK-U row's close chain,
`kernel/logs/solo-integration/w23-tcp-handshake.cmd.txt`'s
EVIDENCE chain (re-chained to the logged order `fin -> finack
staged -> closed -> shutw -> eof -> close`), and the
`r_w23_tcp_handshake.rs` header comment. Re-derived live in
`corr_rev1_final_ack_is_stack_emission` (the log positions are
re-parsed and the four surfaces re-checked against the
misattribution needles and the stack-emission naming).

**F-W23TCP-REV-2 (m) -- the audit-merge-24 MODS/ROWS census
admits were lost at tip.** The `pub mod r_audit_merge24;` decl
survived, but heal `305b65309` rebuilt `lib.rs` from a
pre-audit-24 snapshot and the `34071fa66` merge resolution kept
that shape -- `"r_audit_merge24"` and `"| audit-merge-24 |"`
were absent, leaving `r_audit_merge24::lane_bookkeeping`
panicking on its census expects. Both strings are restored
verbatim from the canonical `c5101edab` state, in their sorted
positions (`"r_audit_merge24"` between `r_audit_merge23` and
`r_audit_pmint`; `"| audit-merge-24 |"` between
`| audit-merge-23 |` and `| audit-mm-1 |`), which also returns
the lane's `Re-aim (audit-merge-24)` marker census to its
asserted 3 (MODS insert + ROWS insert + END decl).
Integrator-owned drift the review surfaced; the restore is a
real fix. Re-derived in
`corr_rev2_audit_merge24_census_restored` (the canonical state
is re-read via `git show c5101edab`, the loss is re-verified on
`305b65309`, and both sorted positions plus the marker census
are re-asserted).

**F-W23TCP-REV-3 (n) -- the endpoint-blind SYN-restage/RST arms
were unnamed.** In `vmm_smoke/src/linux_leg.rs` the SYN arm
(`flags & W23_SYN != 0 && flags & W23_ACK == 0 &&
self.tcp_st <= 1`) overwrites `tcp_lport`/`tcp_gip`
unconditionally -- ANY served-port SYN in listen/syn_rcvd
re-learns the tracked endpoint, so a foreign SYN hijacks the
session -- and the RST arm fires before the endpoint match, so
a served-port RST from any endpoint resets `st=0`/`trs`. Both
are defensible inside the one-tracked-connection bound but were
unnamed while the doc narrated a "faithful peer".
`docs/tracku/W23_TCP_HANDSHAKE.md` now names both arms
endpoint-blind at their own bullets and in the named-bound
sentence. Re-derived in `corr_rev3_endpoint_blind_arms_named`
(the unconditional re-learn and the arm ordering are re-parsed
from the leg; the doc is re-checked for the naming).

## Discipline kept

- Zero edits to `r_rev_w23_tcp_handshake.rs` -- the
  `defect_*_w23tcp_rev*` pins assert the corrected states and
  flip green on this branch; `corr_defect_pins_verbatim`
  re-checks all three names verbatim plus the review doc's
  finding ids and the addendum CLOSED count (exactly 3).
- Zero edits to the review doc's findings -- the closure is an
  append-only `## Corrective addendum (corr-w23-tcp-handshake)`
  with `| id | status | closure |` rows and a Defect pins
  paragraph.
- Edits bounded to record/doc surfaces plus one integrator-owned
  census restore: `docs/tracku/W23_TCP_HANDSHAKE.md`, the impl
  TRACK-U row, the impl sidecar, the impl pin header comment,
  and the two `lib.rs` census strings (canonical `c5101edab`
  lines verbatim). Zero `kernel/src`/`shared`/`init`/
  `vmm_smoke`/`tools` bytes.
- Every correction was re-derived from committed artifacts, not
  the review's paraphrase: the log positions are re-parsed, the
  canonical census state re-read via `git show`, and the
  endpoint-blind arm ordering re-parsed from the leg source.

## Gates

- serial r01a-host suite (paired clean trees, run from /tmp):
  this lane's 5 pins green; all three `defect_*_w23tcp_rev*`
  pins flipped green; residual red classified in the sidecar
  `kernel/logs/solo-integration/corr-w23-tcp-handshake.cmd.txt`
  (paired base-vs-head FAILED-name comm).
- `bash tools/check-abi-freeze.sh`: PASS (zero kernel/src +
  shared bytes).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean (no mechanism-file edits this lane).
- rustfmt: this lane's pin file formatted + `--check` clean;
  lib.rs never formatted wholesale (mod-declaring file -- own
  lines match sibling style).
- US-ASCII: all lane-authored + corrected files clean.
