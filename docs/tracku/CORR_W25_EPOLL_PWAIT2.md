# CORR-W25-EPOLL-PWAIT2 -- corrective leg of rev-w25-epoll-pwait2

The corrective leg closing the findings of
`docs/tracku/reviews/w25-epoll-pwait2.md` (VERDICT REVISE --
0C/0M/1m/1n; the review merged at `96630cbde` onto
`wave1/integration`, the tip this lane branched off; rev pin
`kernel/tests/r01a-host/src/r_rev_w25_epoll_pwait2.rs`, review
evidence `kernel/logs/rev-w25-epoll-pwait2/`). The two
`defect_F_w25pw_rev{1,2}_*` pins assert the FIXED states;
this lane lands the remedies with zero edits to the review
pin, the review doc's findings, the review sidecar, and the
review evidence -- closure rides the corr pin
`kernel/tests/r01a-host/src/r_corr_w25_epoll_pwait2.rs`, this
doc, and the append-only `## Corrective addendum
(corr-w25-epoll-pwait2)` at the END of the review doc.

The review's mechanism verdict was SOUND: all 21 counted
marks present exactly once on both wires, the strace door
tally honest door-for-door, the ELF fence numbers
byte-exact, zero production bytes. Both findings are
record-grade wording defects on committed log text --
one overclaiming ok=1 count, one undisclosed wait4
envelope pair -- healed verbatim and re-verified against
the committed wires rather than trusted.

## F-W25PW-REV-1 (m) -- sidecar claimed all 21 counted marks ok=1 -- CLOSED

`kernel/logs/solo-integration/w25-epoll-pwait2.cmd.txt`
carried the overclaim twice: the dry-run sentence read
"all 21 counted marks ok=1" and the CARRIER PROOF
sentence read "all 21 counted marks present exactly
once, ok=1". But `w25pw cnt` (carrier wire :55281,
dry-run.out :23) is the ledger line -- it carries the
door tallies `pw=22 ew=1 ct=3 tm=1 fr=2 kl=2 dl=2` and
no `ok=` field. 20 marks carry ok=1; the 21st counted
mark is the ledger itself.

Heal: the sidecar now reads "20 counted marks ok=1 (the
21st mark, `w25pw cnt`, is the ledger line and carries
no `ok=` field)" and "all 21 counted marks present
exactly once; 20 carry ok=1 -- the `w25pw cnt` ledger
line carries no `ok=` field". The same scoped claim
lands on the two other surfaces that overclaimed: the
lane doc's dry-run.out bullet ("20 marks ok=1 (the
`w25pw cnt` ledger mark carries no `ok=` field)") and
host-probe.log's PERSONA DRY-RUN paragraph ("20 of the
21 counted marks ini..all carry ok=1; the `w25pw cnt`
ledger line carries no `ok=` field"). Re-derived on
both committed wires: dry-run.out carries exactly 20
`w25pw ... ok=1` marks + the ok-free `w25pw cnt` line;
the carrier log's :55281 is the same ledger line;
`defect_F_w25pw_rev1_cnt_mark_ok1_overclaim` (both
overclaim literals absent from the impl sidecar) flips
green.

## F-W25PW-REV-2 (n) -- the wait4 envelope pair undisclosed -- CLOSED

The sidecar's strace itemization ended "+ 2 wait4 ==
ledger ... dl=2" -- presenting four `wait4(` text lines
as two calls and folding the unshare-envelope's wait
into the persona tally. The committed dry-run.strace
carries 4 `wait4(` text lines = 3 logical calls: the
persona's two reaps (:226 wait4(2) + :240 wait4(3) ==
ledger dl=2) plus the envelope's single wait4(10191)
rendered as an unfinished+resumed pair -- :120
`wait4(10191, <unfinished ...>`, :251 `resumed = ?
ERESTARTSYS` (restarted), :255 re-issued
`wait4(10191, <unfinished ...>` -- behind the
envelope's clone(:119) that forked child 10191.

Heal: the sidecar itemization now reads "+ 4 wait4(
text lines = 3 logical calls: the persona's two reaps
(:226 wait4(2), :240 wait4(3) == ledger dl=2) plus the
unshare-envelope's wait4(10191) rendered as an
unfinished+resumed pair (:120 unfinished -> :251
resumed ERESTARTSYS -> :255 re-issued unfinished) ==
ledger pw=22 ew=1 ct=3 tm=1 fr=2 kl=2 dl=2"; the
host-probe.log itemization names the same
decomposition including the envelope clone(:119), and
the lane doc's dry-run.strace bullet discloses the
envelope lines as harness-side, not a persona door.
`defect_F_w25pw_rev2_wait4_envelope_undisclosed` (the
+-300-char window at the sidecar's wait4 itemization
must name `envelope` or `10191`) flips green.

## Scope + gates

Corr pin `kernel/tests/r01a-host/src/r_corr_w25_epoll_pwait2.rs`
(one pin per finding + defect-pin-verbatim + declared-scope +
heal-confinement + bookkeeping); lib.rs x3 (sorted MODS +
pair-adjacent ROWS `| w25-epoll-pwait2-corr |` after
`| w25-epoll-pwait2-rev |` + END decl). Sidecar
`kernel/logs/solo-integration/corr-w25-epoll-pwait2.cmd.txt`
records the verbatim gates: filtered pin runs
(`defect_F_w25pw`, `r_rev_w25_epoll_pwait2`,
`r_w25_epoll_pwait2`, `r_corr_w25_epoll_pwait2` -- one
filter per run), `bash tools/check-abi-freeze.sh`, and
the paired base(=96630cbde)-vs-head full-suite comm
classified under `kernel/logs/corr-w25-epoll-pwait2/`.
US-ASCII throughout; rustfmt applied to the pin file.

ZERO bytes in kernel/src, shared/, libveridian/, pm/,
init/, bootloader/, crates/, tools/, vmm_smoke/ -- the
dispatch's loader clause-comment grant went unneeded
(no finding touches loader.rs; the armed literal +
`limit:` line stand untouched). The only surfaces
touched beyond the corr bookkeeping are the lane's own
record surfaces: the impl sidecar, host-probe.log, and
the lane doc's dry-run bullets. The review pin file,
the review doc's findings text, the review sidecar,
and both `kernel/logs/{w25,rev-w25}-epoll-pwait2/`
evidence dirs are byte-frozen
(`corr_defect_pins_verbatim` asserts the pin's base
bytes; the review doc heal is append-only at END).

## Discipline kept

- Zero edits to `r_rev_w25_epoll_pwait2.rs` -- the
  defect pins assert FIXED states and flip green only
  via the heals.
- Zero edits to the review doc's findings -- closure is
  the append-only addendum with the
  `| id | status | closure |` CLOSED table + the
  Defect pins paragraph.
- The heals re-scope rather than re-utter: no surface
  carries the defected literals forward, and every
  corrected figure (20 ok=1 marks, 4 text lines / 3
  logical wait4 calls) is re-read on the committed
  dry-run.out + dry-run.strace wires.
- No carrier re-run is owed: the findings are wording
  defects on record surfaces, and the corrected text
  describes the committed wire verbatim.

## Corrective addendum (corr-integrator-union)

| id | status | closure |
| --- | --- | --- |
| F-UNION-REV-1 | CLOSED | Merge `a83d9fa47` (this lane's landing) claimed "orphan diff3 markers removed" in its message; the committed change was in truth a cosmetic `====`-banner tail restyle on the `corr-w25-fspick` END-decl comment line in `kernel/tests/r01a-host/src/lib.rs` (the banner's trailing `=` run trimmed 25 -> 18, glued by the `/* Re-aim (corr-w25-fspick): this lane's END decl */` comment riding onto the same line). No real diff3 marker line existed at either parent -- the banner restyle was the whole of it. Corrected provenance recorded at `docs/tracku/CORR_INTEGRATOR_UNION.md`. |
