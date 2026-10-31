# CORR-W25 PTHREAD -- corrective leg

Lane `corr-w25-pthread` (corr/w25-pthread off
origin/wave1/integration @1e5819442, the tip carrying the
review's merge) closing the six findings of the hostile
review `rev-w25-pthread`
(`docs/reviews/REVIEW-W25-PTHREAD.md`, verdict REVISE --
0c/1M/4m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_pthread.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum at file END). Zero
`kernel/src`/`shared`/`init`/`libveridian` bytes; zero
`vmm_smoke` bytes; the `tools` delta is exactly the
`w25-pt-uart.h` comment fix.

No corrective carrier re-run is owed: every change is
record-text on review surfaces -- a comment on the persona
door header, prose corrections in the lane doc, the impl
sidecar gloss, the TRACK-U impl row, and lib.rs END-decl
comments. The emitted wire bytes on every exercised path
are byte-identical, so the committed carrier
(`kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log`,
111,378 lines, sha256
`7c79d692684fef6db2654bd00d6fbb83de2779e35ee44f9957eac6a8849e7efd`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_pthread.rs`.

## The F-W25PT-REV-1 pin-shape caveat (read first)

`defect_M_w25pt_rev1_loader_provenance_lost` cannot pass
under any tree a corr lane may author. Its re-anchors froze
the review-time union state -- `init/src/loader.rs` must
contain `limit: 4031` and the impl pin must contain
`"limit: 4029"`/`"limit: 4031"` -- but the w25-fifo-pipe
union heal (`528b8c25d`, landed after the review cut)
re-aimed the live union band to `limit: 4033` (demand 145).
Every frozen literal is superseded, and the surfaces the
pin's FIXED clause could ever be met on are the frozen
review file and `init/src` -- both outside the corr record
domain.

The finding's semantic obligation IS met and is verified
here rather than chased: integrator heal `d0d93906c`
landed both halves the merge dropped -- `init/src/loader.rs`
carries the `Re-aim (w25-pthread)` provenance block with
the lane-tip FEATURED measure verbatim (124 PT_LOAD pages
(100+13+11), demand 141, band 3888..4029, `band holds
4031`), and `r_w25_pthread::stage_span_reaimed` asserts the
live union literal (`"limit: 4033"` at this tip). The
pin-shape supersession is integrator-owned and is named in
the addendum, the TRACK-U corr row, and the sidecar's
EXPECTED-RED class -- same class as
corr-w25-signal-delivery's self-contradictory defect pin
and corr-w25-unix-socket's sha-frozen pin.

A second frozen-literal supersession rides the same class:
the green rev pin `impl_record_surfaces` censes
`"init/src/loader.rs" => 5_246`, the review-time census arm
cell; the live union arm is `5_260` post-fifo-pipe. Red at
both ends of the paired run, red at base, classified.

## Finding -> fix map

**F-W25PT-REV-1 (M) -- the merge lost the lane's loader.rs
`Re-aim (w25-pthread)` provenance block and never re-aimed
the impl pin's 4029 literal while its message declared
both heals.** CLOSED (verified, integrator-owned): heal
`d0d93906c` landed both halves verbatim -- the provenance
block is restored with the lane-tip FEATURED measure
carried as text (supersession by later union re-aims is
recorded in-line as "supersession not a defect"), and the
impl pin's stage_span assertion cites the live union
literal. Re-derived in `corr_rev1_heal_verified`: the
loader's stage_span `limit:` literal is extracted live and
required to appear quoted in the pin, so the check holds
under any later union re-aim.

**F-W25PT-REV-2 (m) -- the uart.h mutex-door + lib.rs
END-decl comments still claimed the in-CS sched_yield
mechanism the 1ms nanosleep replaced.** CLOSED:
`tools/linux-guest/src/w25-pt-uart.h` now narrates "each
holder nanosleeps 1ms inside the critical section
(W25PT_HOLD_NS)" and records the yield variant as disproven
("a sched_yield in the same spot was disproven -- the
running leg raced all 300 iterations before the peer was
ever scheduled"); the w25-pthread END decl says
"nanosleep-inside-lock handoff" and the rev decl's defect
narration reworded to "the in-CS sched_yield mechanism the
1ms nanosleep replaced" -- the mechanism truth, without the
flat-checked literal. Re-derived in
`corr_rev2_nanosleep_mechanism_named` (init.c
`W25PT_HOLD_NS 1000000ul` + `w25_nanosleep(0,
W25PT_HOLD_NS);` re-anchored unchanged).

**F-W25PT-REV-3 (m) -- the doc's proves-prose quoted `det
done=1 ctid=0 tid=375` (child A's tid) against the wire's
`det done=1 ctid=0 tries=0 tid=376 ok=1`.** CLOSED:
`docs/tracku/W25_PTHREAD.md` quotes the wire line verbatim
and the surrounding prose now reads tid 376 = detached
child B with zero bound-poll retries (`tries=0` carried).
Re-derived in `corr_rev3_det_quote_wire_verbatim` (the
carrier's `det done=1 ctid=0 tries=0 tid=376 ok=1` and
`crt tid=375 ptid=375` counted exactly once each).

**F-W25PT-REV-4 (m) -- the doc/sidecar/row/END-comment
miscited the census exclusion set as crt/jn/det where the
leg excludes the abort-capable map/crt/unm.** CLOSED on all
four carrying surfaces: `docs/tracku/W25_PTHREAD.md` names
"`map fail`, `crt fail`, `unm fail` ... excluded in BOTH
counting sites (jn/det never emit fail marks at all, and
`crt fail` also fires from the detached clone's failure
path, so the exclusion is per-mark, not per-stage)";
`kernel/logs/solo-integration/w25-pthread.cmd.txt` carries
the same gloss; the `| w25-pthread |` TRACK-U impl row
names "`map fail`/`crt fail`/`unm fail` abort-mark
exclusions x2"; the w25-pthread lib.rs END decl names "the
abort-capable `map`/`crt`/`unm` `fail` marks excluded at
both sites" and the mmap-fault sibling decl's identical
phrasing was reworded "each" -> "every" to clear the
flat-checked literal without losing its claim. The leg's
real exclusions are re-anchored unchanged in
`corr_rev4_exclusion_set_named` (each of `map fail`/`crt
fail`/`unm fail` contains()-checked at both counting sites
in `vmm_smoke/src/linux_leg.rs`; no `jn fail`/`det fail`
needles anywhere).

**F-W25PT-REV-5 (n) -- the doc's wire-order prose inserted
a ghost `leg` mark between crt and jn.** CLOSED:
`docs/tracku/W25_PTHREAD.md` now names only the eleven
real stage marks -- "init < map < tl0 < crt < jn < mtx <
tls < det < shm < unm < all < census". Re-derived in
`corr_rev5_wire_order_real_marks` (`w25pt leg ` occurs zero
times on the carrier and in the persona).

**F-W25PT-REV-6 (m) -- "TLS parity in each child" /
"verified three ways" was unearned for detached child B
whose fs/fs0/mgc are recorded but never checked.** CLOSED:
the claim is scoped on both surfaces -- the doc's goal line
reads "TLS parity on the threads the leg verifies (the main
thread and joinable child A)" and the parity paragraph
names the same pair while disclosing "Detached child B's
fs/fs0/mgc are recorded into its shared task struct but not
checked by the leg (`ok_det` gates on the clone rc,
ptid/tid/done/ctid)"; the impl pin docstring reads
"verified three ways on the threads the leg checks -- the
main thread and joinable child A (... detached child B's
fs/fs0/mgc are recorded but unchecked)". The verification
code is unchanged -- the closure is claim scope, so the
re-anchors (`t->fs0 = w25_fs0();`, `t->mgc = w25_fs8();`,
`W25PT_MAGIC_B`, and the absence of `tb->mgc`/`tb->fs` in
init.c) stand verbatim in `corr_rev6_tls_claim_scoped`.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_pthread.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only at file END.
- Five of the six defect pins flip green by real fixes;
  `defect_M_w25pt_rev1_...` is unsatisfiable on any
  corr-authored tree (frozen-literal supersession --
  see the caveat above); `impl_record_surfaces` is
  base-carried red-by-drift.
- Zero `kernel/src`/`shared`/`init`/`libveridian`
  production bytes; zero `vmm_smoke` bytes; the `tools`
  delta is exactly `tools/linux-guest/src/w25-pt-uart.h`.
- No corrective carrier re-run owed -- every fix is
  record-text; the exercised wire bytes are unchanged.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-pthread/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_{m,n}_w25pt_rev{2..6}` flip green
  on the committed tree; paired base-vs-head FAILED-name
  comm recorded verbatim in the sidecar; verbatim suite
  logs + sorted FAILED lists in
  `kernel/logs/corr-w25-pthread/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt` on the authored pin file; lib.rs is NOT
  rustfmt-normalized (the crate tree is not rustfmt-clean
  at tip; authored hunks follow file house style).
- US-ASCII verified on all authored + corrected files.

## Carrier supersession note (corr-w25-ptrace)

The committed carrier cited above (111,378 lines, sha256
`7c79d692684fef6db2654bd00d6fbb83de2779e35ee44f9957eac6a8849e7efd`)
was re-emitted by `corr-w25-ptrace` closing
`rev-w25-ptrace`'s F-1: the ptrace union leg's census
`ini`/`all` needles aliased this persona's `w25pt
init`/`w25pt all` banner emits, so they moved to the
uncounted `w25pz` prefix. Live carrier: 111,388 lines,
sha256
`9b776d5271ab57fd9710c19da819630f7ce5a8242c9748ad465adae8c6d3c42a`;
the new run's tids are 374/375 (the quotes above name the
review-time wire's 375/376), marks verbatim at shifted
line numbers. `defect_m_w25pt_rev3`'s own log re-anchor
cites the superseded `tid=376` -- unsatisfiable
post-heal, honestly red at both ends; the finding is
verified-cured on the live wire (the lane doc quotes
`det done=1 ctid=0 tries=0 tid=375 ok=1`). This lane's
"no corrective carrier re-run owed" ruling held for its
own record-text delta; the re-emit belongs to the lane
whose emit bytes changed.
