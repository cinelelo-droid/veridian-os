# CORR-W24 CPUHP-ONLINE -- corrective leg

Lane `corr-w24-cpuhp-online` (corr/w24-cpuhp-online off
origin/wave1/integration @f6e609bcf, the tip carrying the
review's merge) closing the two note-grade findings of the
hostile review `rev-w24-cpuhp-online`
(`docs/reviews/REVIEW-W24-CPUHP-ONLINE.md`, verdict SOUND --
0c/0M/0m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_cpuhp_online.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- both defect pins flip green via real
fixes. F-W24CH-REV-1 is a mechanism fix inside the
`vmm_smoke` LAPIC model (`vmm_smoke/src/boot/consumer.rs`,
`vmm_smoke/src/linux_leg/smp_entry.rs`,
`vmm_smoke/src/linux_leg.rs`); F-W24CH-REV-2 is a record
correction on the impl lane doc's AP-HLT bound text plus the
honest kick census (`docs/tracku/W24_CPUHP_ONLINE.md`,
`smp_entry.rs`). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`tools` bytes.

No corrective carrier re-run is owed: both fixes are on the
model + record -- the defect pins assert the FIXED state on
the committed tree and re-derive it host-side live
(`r_corr_w24_cpuhp_online.rs` drives the real `Lapic`: two
back-to-back Remote sends drain FIFO in order, the pending
set keeps distinct vectors in IRR order, repeated vectors
coalesce, queued entries carry their own producer, and a push
past either bound counts the named drops). The committed
carrier stays the runtime evidence under the frozen pins; the
census gains `kicks=`/`xipi_drop=`/`ipi_drop=` fields on the
`ext-smp done` line for the next run to print (zero on a
clean carrier -- each is the bound honest, not silent).

## Finding -> fix map

**F-W24CH-REV-1 (n) -- a second kick before the first lands
silently overwrites the pending xipi (no queue).** Two
overwrite sites shared the defect: the sender's
`remote_ipi = Some(..)` head slot dropped an undrained second
send, and `latch_remote_ipi` wrote `self.ipi = Some(..)`
unconditionally on the receiver. The review's FIXED clause:
"a counted/printed drop (e.g. a `w24 ipi_drop` census field)
or a queued latch that preserves distinct pending vectors."
This lane lands the queued latch AND the counted drop on both
ends: `remote_ipi` is now the head of a bounded FIFO
(`remote_ipi_q`, `REMOTE_IPI_Q_CAP` = 4) that
`take_remote_ipi` drains in arrival order, and the
fixed/Lowest arm routes through `latch_ipi_vec` -- an
IRR-style pending set where `ipi` holds the highest pending
vector, `ipi_q` (`IPI_Q_CAP` = 8) holds the rest, a repeated
vector coalesces on the already-set bit, and `take_ipi_kind`
promotes the next-highest entry on each consume (the r_w14
`ipi_source_attribution` ordering: last-writer for a NEW
vector rides the front; an already-pending lower vector
queues). A push past either bound counts
`remote_ipi_drop`/`ipi_drop` -- named, printed, never
silent. Re-derived live in `corr_rev1_xipi_queued_counted`
(the model driven: FIFO order on two sends, IRR order +
producer attribution on the pending set, coalescing, and the
drop counters).

**F-W24CH-REV-2 (n) -- the AP-HLT bound omits
`SYS_VCPU_KICK`.** The bound named "no vCPU-scoped inject"
but never tested whether the existing kick op delivers to a
parked AP; worse, the doc's own text said "the inject door
has no vCPU-scoped syscall" -- false: `vcpu_kick` exists
(`pub fn vcpu_kick(vcpu_cptr: u64)`,
libveridian/src/syscalls.rs). The review's FIXED clause:
"the doc/sidecar bound text names `SYS_VCPU_KICK` as the
scoped-but-vectorless door." The impl lane doc's corrective
addendum now names it: the kick IS vCPU-scoped but carries
no vector argument, so it cannot deliver a call-function
IPI at all; the leg issues it only to the BSP's vcpu (the
w15 watchdog twin); and the honest census lands on the AP's
run door -- `VCPU_RUN_EXIT_KICK` exits now count on `Ap`'s
`kicks` field, printed `kicks=` on the `ext-smp done` census
(zero on this carrier: no kick ever addressed the AP slot,
and even a delivered one tears the run span open with no
vector to ride). The bound's load-bearing conclusion stands:
no AP-targeted interrupt delivery exists on this model.
Re-derived live in `corr_rev2_kick_named_censused` (the
syscall's one-arg signature re-parsed, the doc naming
asserted, the census field + count site + no-op arm asserted
on the source, and the leg's only `vcpu_kick(` call site
verified BSP-targeted).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_cpuhp_online.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- Both defect pins assert the corrected state and flip green
  by real fixes, not by re-aiming the assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`
  production bytes -- the mechanism fix lives entirely in
  `vmm_smoke` (test-domain) plus the lane doc's addendum.
- The needle discipline holds: every source string the
  frozen sibling pins assert (`remote_ipi: Option<(u8, u8)>`,
  `self.remote_ipi = Some((dm as u8, vector));`,
  `pub fn take_remote_ipi`, `pub fn latch_remote_ipi`,
  `ipi: Option<u8>`, `ipi_from_msi`, `VCPU_RUN_EXIT_KICK => {}`,
  the xipi drain lines, `bound=AP-HLT-frontier`, ...) is
  byte-identical -- the fix builds around them.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_n_w24ch_rev1_remote_ipi_single_slot` and
  `defect_n_w24ch_rev2_bound_names_kick` flip green on the
  committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  and `--features ext-smp-ipi` -- both clean.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The two defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's vmm_smoke/docs/TRACK-U/lib.rs edits as a touch
  inside their frozen scopes -- the same class every later
  lane records; integrator-owned, green again at the next
  fuse.
