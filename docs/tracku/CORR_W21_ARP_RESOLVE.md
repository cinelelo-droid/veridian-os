# CORR-W21 ARP Resolve -- corrective leg

Lane `corr-w21-arp-resolve` (corr/w21-arp-resolve off
origin/wave1/integration @be50377a1, the tip carrying the
review's merge) closing all three findings of the hostile
review `rev-w21-arp-resolve`
(`kernel/logs/rev-w21-arp-resolve/REVIEW-W21-ARP-RESOLVE.md`,
verdict REVISE -- 0c/0M/1m/2n, merged @b6a293528). Zero edits
to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w21_arp_resolve.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via
record/narration corrections only: the carrier `.cmd.txt`,
the impl pin file's formatting, the impl sidecar, the impl
doc, and the impl TRACK-U row. Zero
`kernel/src`/`shared`/`vmm_smoke`/`init`/`tools` production
bytes (the `.cmd.txt` edit is record text; the impl pin edit
is a formatting-only rewrap).

No corrective carrier re-run is owed: all three findings are
record/narration defects. The reviewed canonical log at
`kernel/logs/w21-arp-resolve/carrier-release.host-smp1-m768.log`
stays byte-identical -- the frozen review pins verify it
verbatim (sha256 `ef5d57263718d7f4...`, 233,218 lines).

## Finding -> fix map

**F-W21AR-REV-1 (m) -- the carrier invocation record did not
pair with the committed log.** The committed `.cmd.txt`
described run7 (`--run-root /tmp/w21-run7`,
`iter1_log_sha256=82d1e447...`) while the committed `.log` is
the run-8 carrier (sha256 `ef5d57263718d7f4...` -- the log the
sidecar calls "the run-8 carrier log" and whose CARRIER stanza
records `--run-root /tmp/w21-run8`). run8's own `.cmd.txt` was
never committed, so the record is now a CORRECTED
reconstruction attributed to this lane: `iter1_log_sha256=`
re-derived live off the committed artifact via `sha256sum`
(the defect's FIXED state -- recorded hash equals artifact
hash), the `command=` line names `/tmp/w21-run8`, and the
fields that cannot be re-derived for run8 (wall-clock
timestamps, load average, the per-run OVMF VARS filename
suffix) are marked `unrecorded` rather than silently carried
over from run7's values. `iter1_terminal_marker=observed` +
`marker_misses=0` + `exit_status=0` are retained because the
committed log itself verifies them (clean `SYS_PROCESS_EXIT`
teardown at :233218). Re-derived in
`corr_rev1_carrier_record_pairs_committed_log`.

**F-W21AR-REV-2 (n) -- the impl pin file was not
rustfmt-clean as claimed.** `rustfmt +nightly-2026-09-02
--edition 2021 --check` reported one hunk at :233 -- the
single-line `assert!(diag < fail, "the bind failure must
follow the stalled probe");`. The formatter's own emission is
applied (a four-line rewrap; formatting-only edit on the
lane's own pin file, zero other hunks -- `--check` now
reports no diff). The impl sidecar's claim
("r_w21_arp_resolve.rs clean") is corrected to the honest
record: the file carried one drift hunk at lane time and is
now clean via this lane. Re-derived in
`corr_rev2_impl_pin_fmt_clean_and_claim_corrected` (the pin
re-runs the gate's own toolchain on the committed file).

**F-W21AR-REV-3 (n) -- the attribution named a mechanism the
evidence does not isolate.** The impl doc, impl sidecar, and
impl TRACK-U row flatly named "the host's post-reboot
nested-VMX state" as THE stalling mechanism. The
discriminating evidence (identical stall on 6 lane runs +
base + w20-tip control on the impl box; the same stall shape
in w20-pdptr-shadow's committed log predating the lane;
sibling lanes probing to `v=0x3`+ on their own boxes; the
DRIVER-step status read correctly served) establishes the
environment-level class -- a guest-side probe stall,
host-state -- but does not isolate WHICH host mechanism
(no VM-entry failure and no vmcs/vmread anomaly is measured;
host CPU contention or QEMU/KVM drift are equally
consistent). All three surfaces now carry the scoped
attribution: environment-level with the specific mechanism
unresolved, post-reboot nested-VMX a consistent hypothesis.
Re-derived in `corr_rev3_attribution_scoped_environment_level`
(each surface re-read, the flat claims asserted gone, the
hedged scope asserted present).

## Discipline kept

- Zero edits to `r_rev_w21_arp_resolve.rs` -- the
  `defect_*_w21ar_rev*` pins assert the corrected states and
  flip green on this branch; `corr_defect_pins_verbatim`
  re-checks all three names verbatim plus the review doc's
  finding ids and the addendum CLOSED count (exactly 3).
- Zero edits to the review doc's findings -- the closure is
  an append-only `## Corrective addendum
  (corr-w21-arp-resolve)` with `| id | status | closure |`
  rows and a Defect pins paragraph.
- Zero production bytes: the lane diff carries only the
  corrected `.cmd.txt` record, the one formatting hunk on the
  impl pin file, the impl doc + impl TRACK-U row + impl
  sidecar attribution scope, this lane's pin file + lib.rs
  admits + TRACK-U END row + .gitignore negation, this corr
  doc, the review addendum, and the sidecar.
- Every corrected literal was re-derived from the committed
  artifacts, not from the review's paraphrase: the log's
  sha256 is computed live, the fmt-clean state is re-checked
  by the gate's own toolchain, and the attribution scope is
  re-read on all three lane-owned surfaces.

## Gates

- serial r01a-host suite (committed tree, run from /tmp):
  this lane's 5 pins green; all three `defect_*_w21ar_rev*`
  pins flipped green; residual red classified in the sidecar
  `kernel/logs/solo-integration/corr-w21-arp-resolve.cmd.txt`.
- `bash tools/check-abi-freeze.sh`: PASS (doc-side lane,
  zero kernel bytes).
- rustfmt: this lane's pin file formatted + clean; the impl
  pin file re-check clean (the one mandated hunk applied);
  lib.rs never formatted wholesale (mod-declaring file -- own
  lines match sibling style).
- US-ASCII: all lane files clean.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  skipped -- zero vmm_smoke bytes on this lane.
