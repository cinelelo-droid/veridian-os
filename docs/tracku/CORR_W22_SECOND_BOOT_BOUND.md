# CORR-W22 Second Boot Bound -- corrective leg

Lane `corr-w22-second-boot-bound` (corr/w22-second-boot-bound
off origin/wave1/integration @9de1617fd, the tip carrying the
review's merge) closing all four findings of the hostile
review `rev-w22-second-boot-bound`
(`kernel/logs/rev-w22-second-boot-bound/
REVIEW-W22-SECOND-BOOT-BOUND.md`, verdict REVISE --
0c/0M/2m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w22_second_boot_bound.rs`)
and zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes: one mechanism-side correction in `vmm_smoke` (the
`w22_push_dead` push-site discrimination) plus
record/narration corrections on the carrier `.cmd.txt`, the
impl doc, and the impl TRACK-U row. Zero
`kernel/src`/`shared`/`init`/`tools` production bytes; the
only mechanism file touched is `vmm_smoke/src/linux_leg.rs`.

No corrective carrier re-run is owed: REV-1/REV-3/REV-4 are
record/narration defects and REV-2's fix is bounded to the
carrier-side probe (the committed canonical log
`kernel/logs/w22-second-boot-bound/
carrier-release.host-smp1-m768.log` stays byte-identical --
the frozen review pins verify it verbatim, sha256
`86019bb1b228c882...`). The probe's behavioral obligation
the review charged is re-derived host-side by the corr pin
file instead.

## Finding -> fix map

**F-W22SBB-REV-1 (m) -- the committed carrier `.cmd.txt`
was a stale run record.** The committed record carried
run2's fields (`iter1_log_sha256=63cd77ab...` vs the
committed log's `86019bb1...`, zero-duration timestamps,
`--run-root /tmp/w22-run2`, a fabricated
`iter1_terminal_marker=observed` while the log ends mid
`w9 g[7]`). The run the log came from (`/tmp/w22-run`, per
the sidecar's CARRIER stanza) never had its own `.cmd.txt`
committed, so the record is now a CORRECTED reconstruction
attributed to this lane: `iter1_log_sha256=` re-derived
live off the committed artifact via `sha256sum` (the
defect's FIXED state -- recorded hash equals artifact
hash), `command=` names `/tmp/w22-run`, the terminal-marker
fact reads `absent` (verified: the committed log carries
no `w17r done` census and no `SYS_PROCESS_EXIT` teardown),
and the fields that cannot be re-derived for that run
(wall-clock timestamps, load average, the per-run OVMF
VARS suffix, marker_misses, exit_status) are marked
`unrecorded` rather than silently carrying run2's values.
Re-derived in `corr_rev1_carrier_record_pairs_committed_log`.

**F-W22SBB-REV-2 (m) -- `w22_push_dead` bound the current
rsp only.** Three honest defects in the probe, all fixed
in `vmm_smoke/src/linux_leg.rs` (the only production-scope
file this lane touches):

1.  *IST'd gates push on the TSS stack.* The review pinned
    vec 8's entry through the LMA branch: an IST'd gate's
    pushes land on `tss.istN`, not on the current rsp, so
    probing `rsp-8..rsp-0x28` was probing the wrong stack.
    New `w22_push_rsp` resolves the real push site before
    the probe runs: it decodes the IDT gate's IST field
    (`(lo >> 32) & 0x7` -- bits 34:32 of the gate's first
    qword, after a `w19_walk3`+`read_u64` of the gate and
    a `lo & (1<<47)` present check and an `idt_limit`
    bounds gate), returns the current rsp for `ist == 0`,
    and otherwise reads `VCPU_SREG_TR_BASE`/`TR_LIMIT`,
    bounds-checks `0x24 + (ist - 1) * 8` against the TSS
    limit, and walks+reads the istN qword through the same
    in-tree machinery. Any failure returns `None`, which
    keeps the cascade's inconclusive-means-reflect
    polarity (`Inject(vec)`), never arming escalation.
2.  *Fail-open CS_AR read.* `.map(|ar| (ar >> 5) & 3 ==
    0).unwrap_or(true)` armed the probe when the CS_AR
    read itself failed. Now `.unwrap_or(false)`: absent
    CPL0 evidence the probe is skipped and the delivery
    keeps its status-quo reflect -- fail-closed.
3.  *Five-qword window missed the error-code slot.* A
    code_carry frame pushes six qwords (ec at rsp-0x30).
    New `w22_push_dead_code` probes that sixth slot and
    is gated by `w19_code_carrying(vec)` at the call site
    -- non-code vectors keep exactly their five-qword
    coverage; code-carrying vectors (incl. #GP, #DF) get
    the full frame. The frozen call-site text
    `if cpl0 && w22_push_dead(gmap, cr0, cr3, cr4, efer, rsp)`
    and the pinned signature/`1..=5` loop are preserved
    verbatim -- the resolved push site shadows `rsp` at
    the call, so vector-awareness needed no new parameter.
    Re-derived in `corr_rev2_push_dead_binds_real_push_site`
    (call ordering, IST decode, TSS machinery tokens,
    fail-closed binding, and the covered-frame set are all
    re-parsed from the leg source and evaluated, not
    grepped).

**F-W22SBB-REV-3 (n) -- "4,106 same-rip exits" was a
string-count.** `rip=0x100264 -> stop` exit lines number
4,097; 4,106 counts every line naming the rip (the bound
machinery censused 4096). Corrected in
`docs/tracku/W22_SECOND_BOOT_BOUND.md` (`4,106x` ->
`4,097x`) and the `| w22-second-boot-bound |` TRACK-U row.
The rev row's `4,106` defect quote and the attempt logs'
`(x4096)` bound-census figure are frozen/uncharged text
and stay. The commit message carrying the old figure is
immutable ledger. Re-derived in
`corr_rev3_exit_census_is_exits` (the committed log itself
re-proves 4,097 vs 4,106 live).

**F-W22SBB-REV-4 (n) -- the impl row said `x7` yet "6
tests".** The pin file carries 7 `#[test]` fns; the row's
tail now says `7 tests`. Re-derived in
`corr_rev4_row_census_matches_pins` (the count is
recomputed, not quoted).

## Discipline kept

- Zero edits to `r_rev_w22_second_boot_bound.rs` -- the
  `defect_*_w22sbb_rev*` pins assert the corrected states
  and flip green on this branch;
  `corr_defect_pins_verbatim` re-checks all four names
  verbatim plus the review doc's finding ids and the
  addendum CLOSED count (exactly 4).
- Zero edits to the review doc's findings -- the closure
  is an append-only `## Corrective addendum
  (corr-w22-second-boot-bound)` with `| id | status |
  closure |` rows and a Defect pins paragraph.
- Mechanism edits bounded to `vmm_smoke/src/linux_leg.rs`
  (REV-2 only): zero `kernel/src`/`shared`/`init`/`tools`
  bytes. The review pin's green needles (`fn w22_push_dead`
  signature, `1..=5` loop, `wrapping_sub(i * 8)`, the
  `efer & 0x400`/`VCPU_SREG_CS_AR`/`(ar >> 5) & 3 == 0`/
  `W19Dlvry::Triple`/`W19Dlvry::Inject(vec)` slice, the
  pinned call-site text, `exception-frame push window`,
  `return W19Dlvry::Triple;`) are all preserved verbatim.
- Every corrected literal was re-derived from the committed
  artifacts, not from the review's paraphrase: the log's
  sha256 is computed live, the 4,097/4,106 census is
  recounted on the committed log, the test count is
  recomputed from the impl pin file, and the probe fix is
  re-parsed from the leg source.

## Gates

- serial r01a-host suite (paired clean trees, run from
  /tmp): this lane's 6 pins green; all four
  `defect_*_w22sbb_rev*` pins flipped green; residual red
  classified in the sidecar
  `kernel/logs/solo-integration/
  corr-w22-second-boot-bound.cmd.txt` (paired
  base-vs-head FAILED-name comm).
- `bash tools/check-abi-freeze.sh`: PASS (zero
  kernel/src+shared bytes).
- `cargo check -p vmm_smoke --target
  x86_64-unknown-none`: clean (REV-2 file compiles).
- rustfmt: this lane's pin file formatted + clean; the
  REV-2 hunk in `vmm_smoke/src/linux_leg.rs` hand-wrapped
  to the file's ~64-col comment/100-col code style and
  its green-pin byte windows re-verified; lib.rs never
  formatted wholesale (mod-declaring file -- own lines
  match sibling style).
- US-ASCII: all lane files clean.
