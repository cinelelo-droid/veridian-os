# CORR-W25 SYSLOG-KMSG -- corrective leg

Lane `corr-w25-syslog-kmsg` (corr/w25-syslog-kmsg off
origin/wave1/integration @`2125d81f6`, the tip carrying the
review's own merge) closing the three findings of the
hostile review `rev-w25-syslog-kmsg`
(`docs/reviews/REVIEW-W25-SYSLOG-KMSG.md`, verdict REVISE --
0c/0M/1m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_syslog_kmsg.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke` bytes anywhere in the lane delta;
the tools delta is exactly the w25-kmsg persona
`tools/linux-guest/src/w25-kmsg-init.c` -- the
census-machinery source the vmm_smoke arm counts, inside
this lane's sanctioned fix scope.

No corrective carrier re-run is owed: every success-path
emitted wire byte is byte-identical on this tree (`w25km
opn fd=3 ok=1`, `w25km wrt n=27 ok=1`, `w25kz dbg pos=25343`
with the same ctx window -- the value is now honestly the
token's own offset instead of the scan-end sentinel, and
the two counted marks emit after checks that passed), and
the remaining fix is claim-text. The committed carrier
(`kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log`,
sha256 `344f251c267439c172dad456c630d7f00cd240130e90a0ff7ccfc6954210cb2a`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_syslog_kmsg.rs`.

## Finding -> fix map

**F-W25KM-REV-1 (m) -- the blanket FIRST claim was
falsified.** The doc (:38-42) and the `| w25-syslog-kmsg |`
impl row claimed no prior leg had touched the printk ring
-- but w19-rng-bind's `rng-probe` ran
`SYSLOG_ACTION_SIZE_BUFFER` + `SYSLOG_ACTION_READ_ALL`
inside its own guest leg (`rng-probe.c`:226-229) and
streamed the dumped ring lines verbatim as `[rngprobe]
dmesg:` onto its committed carrier (w19 carrier :16820
cmdline `rngprobe`, :59350+ stream), and `con-probe` opens
`/dev/kmsg` (con-probe.c :241). CLOSED in both surfaces:
the first-set is now derived honestly -- the ring's READ
side was exercised before; this lane stays the first
guest-side WRITE/consume boundary (`/dev/kmsg` `O_WRONLY`
record inject, the type-2 destructive READ cursor paired
with `SIZE_UNREAD` unread-byte accounting, byte-exact
`<pri>[ts] text` record verification, the `-EINVAL`/
`-ENOENT` errno doors). The invariant claims are
untouched. Re-derived in
`corr_rev1_first_write_boundary_named` (the w19/con
evidence re-anchored on committed bytes, the corrected
claims re-read on the doc AND the impl row).

**F-W25KM-REV-2 (n) -- `dbg pos=` printed the scan-end
sentinel.** The scan compared a fixed 24 bytes -- the
token's 23 chars plus its NUL terminator -- so `k == 24`
was unreachable on the NUL-free devkmsg dump and `pos=`
printed `n - 23` by accident-of-fit (carrier :60719
`pos=25343` == ral `n=25366` - 23 :63865). CLOSED in
`tools/linux-guest/src/w25-kmsg-init.c`: the scan now
derives `tlen` from `W25KM_TOKEN` itself and compares
`k < tlen` under `ti + tlen <= n`, so `pos=` is the first
byte offset where the token's own chars actually match --
25343 on this wire is honestly the token's own offset
inside its closing record. Emitted bytes unchanged. The
dead-24 compare is simulated side-by-side in
`corr_rev2_dbg_pos_real_match_offset` (mid-buffer token
-> real offset 40 vs dead sentinel n-23; recorded-wire
shape -> 25343 both ways, but now for the honest reason).

**F-W25KM-REV-3 (n) -- the counted marks emitted before
their checks.** `w25km opn fd=`/`w25km wrt n=` each
preceded their abort branches (init.c emit-then-check),
so an aborted leg still posted census=1 on the stage --
the arm's `!contains("<stage> fail")` excluded only the
fail line. CLOSED in the same file: both counted emits
now sit strictly after their abort checks; on an abort
the `<stage> fail` mark alone emits and parks, posting
census=0 on the stage. The arm exclusions stay as guards,
no longer load-bearing; the ` ok=` verdict fields are
unchanged. Re-derived in
`corr_rev3_opn_wrt_emit_after_check` (both emit>fail
orders re-anchored, the census arm predicate simulated
over abort/success wires -- post-fix abort counts 0,
pre-fix ordering counts 1 -- and the arm exclusions
re-anchored at both census sites).

## Discipline kept

- `defect_*` assertions byte-identical -- green by the
  real fixes, not by edit (`r_rev_w25_syslog_kmsg.rs`
  zero-diff vs the merge base).
- Review doc append-only: the `## Corrective addendum
  (corr-w25-syslog-kmsg)` section carries `| id | status
  | closure |` -- all three findings CLOSED; the findings
  and verdict text are untouched.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke` bytes; `tools` delta == exactly
  `w25-kmsg-init.c`; every other touched path is a
  declared record surface or a corr gate log
  (`corr_scope_census_machinery_only`).
- Emitted wire bytes on every run-exercised path are
  unchanged, so no corrective carrier re-emit is owed
  and no stage_span re-measure is owed (the lane touches
  no vmm_smoke/loader bytes; live literal `limit: 4043`,
  demand 155).
- TRACK-U: +1 END row `| corr-w25-syslog-kmsg |`
  chronological append + the impl row's first-set claim
  re-scoped in place; lib.rs sorted MODS/ROWS inserts +
  END decl; `.gitignore` +2 negations
  `!kernel/logs/corr-w25-syslog-kmsg/**/*.{log,txt}`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head; the FAILED diff is exactly the three
  defect-pin flips (verbatim tails + counts in the
  sidecar).
- `bash tools/check-abi-freeze.sh` -- clean on this tree.
- Persona rebuild:
  `gcc -static -nostdlib -ffreestanding
  -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra`
  -- compiles clean, same 10,904-byte size.
- rustfmt on `r_corr_w25_syslog_kmsg.rs`; US-ASCII on all
  authored surfaces.

Sidecar `kernel/logs/solo-integration/corr-w25-syslog-kmsg.cmd.txt`;
gate logs `kernel/logs/corr-w25-syslog-kmsg/`.
