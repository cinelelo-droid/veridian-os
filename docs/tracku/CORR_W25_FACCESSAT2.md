# CORR-W25-FACCESSAT2 -- corrective leg of rev-w25-faccessat2

The corrective leg closing the findings of
`docs/tracku/reviews/w25-faccessat2.md` (VERDICT REVISE --
0C/0M/2m/0nn; the review merged at `2725f7394` onto
`wave1/integration`, the tip this lane branched off; rev pin
`kernel/tests/r01a-host/src/r_rev_w25_faccessat2.rs`, review
evidence `kernel/logs/rev-w25-faccessat2/`). The two
`defect_F_w25ft_rev{1,2}_*` pins assert the FIXED states;
this lane lands the remedies with zero edits to the review
pin, the review doc's findings, the review sidecar, and the
review evidence -- closure rides the corr pin
`kernel/tests/r01a-host/src/r_corr_w25_faccessat2.rs`, this
doc, and the append-only `## Corrective addendum
(corr-w25-faccessat2)` at the END of the review doc.

The review's mechanism verdict was SOUND: all 43 `w25ft`
marks `ok=1`, the strace door tally honest door-for-door,
the ELF fence numbers byte-exact on both legs, zero
production bytes. Both findings are doc-grade mislabels on
committed text -- one comment, one table column -- healed
verbatim and re-verified against the recorded fence math
and the committed wires rather than trusted.

## F-W25FT-REV-1 (m) -- linux_leg.rs comment mislabeled the .bss counter cost by 2x -- CLOSED

`vmm_smoke/src/linux_leg.rs` :15405 carried "the 47B of u16
counters ride .bss" inside the w25ft graft comment;
`[AtomicU16; 47]` is 94 bytes. The lane's own
`kernel/logs/w25-faccessat2/elf-measure.txt` ("the 94B
[AtomicU16;47] .bss ledger"), the review's
`kernel/logs/rev-w25-faccessat2/elf-remeasure.txt` ("94B
[AtomicU16;47]"), and the `init/src/loader.rs` fence clause
("94B u16") all recorded the true figure -- only the graft
comment understated it.

Heal: the comment now reads "the 94B of u16 counters ride
.bss" -- one line, in place, inside the w25ft graft. The
`W25FT_CTRS`/`W25FT_STAGES_B` statics, the `w25ft_arm` fn,
and every other graft byte are untouched;
`defect_F_w25ft_rev1_leg_comment_47b` (`!leg.contains("47B
of u16 counters")`) flips green.

## F-W25FT-REV-2 (m) -- init.c doc table `msk` expected `0` while the wire emits rc=18 -- CLOSED

`tools/linux-guest/src/w25-faccessat2-init.c` :60 listed
the `msk` row's expected column as a bare `0`. `umask(0)`
returns the PREVIOUS umask; the kernel's initramfs /init
default is 0022, so the wire legitimately emits `w25ft msk
rc=18 ok=1` (decimal 18 == octal 022) on BOTH
`kernel/logs/w25-faccessat2/dry-run.out` :6 and
`kernel/logs/w25-faccessat2/carrier-release.host-smp1-m768.log`
:34860. The code accepts `rc == 0 || rc == 022` -- the two
plausible kernel defaults -- so the mark was honest-green;
only the doc column understated.

Heal: the row's expected column now reads `0/022 (= rc=18)`
-- the accepted set in the table's own `X/Y` convention
(the sibling `gpd` row's `-2/-38`, `mnt`'s `0/0`) plus the
measured emission the committed wires carry. One line, in
place, inside the header doc table;
`defect_F_w25ft_rev2_msk_doc_understates` (the 140-byte
window after `msk  umask(000)` must carry `022` or `18`)
flips green.

## Scope + gates

Corr pin `kernel/tests/r01a-host/src/r_corr_w25_faccessat2.rs`
(one pin per finding + defect-pin-verbatim + declared-scope +
heal-confinement + bookkeeping); lib.rs x3 (sorted MODS +
pair-adjacent ROWS `| corr-w25-faccessat2 |` after
`| w25-faccessat2-rev |` + END decl). Sidecar
`kernel/logs/solo-integration/corr-w25-faccessat2.cmd.txt`
records the verbatim gates: filtered pin runs
(`defect_F_w25ft`, `r_rev_w25_faccessat2`,
`r_w25_faccessat2`, `r_corr_w25_faccessat2` -- one filter
per run), `bash tools/check-abi-freeze.sh` PASS, and
`cargo +nightly-2026-09-02 check -p vmm_smoke --target
x86_64-unknown-none --features w22-virtio-console` clean.
US-ASCII throughout; rustfmt applied to the pin file.

ZERO bytes in kernel/src, shared/, libveridian/, pm/, init/,
bootloader/, crates/. The only non-record surfaces touched
are the two sanctioned heal sites: one comment line inside
the w25ft graft of `vmm_smoke/src/linux_leg.rs` and one
doc-table row of `tools/linux-guest/src/w25-faccessat2-init.c`
(the stage_span loader mega-line is a hard frozen surface --
untouched). The review pin file, the review doc's findings
text, the review sidecar, and the rev evidence dir are
byte-frozen (`corr_defect_pins_verbatim` asserts the pin's
base bytes; the review doc heal is append-only at END).

## Discipline kept

- Zero edits to `r_rev_w25_faccessat2.rs` -- the defect
  pins assert FIXED states and flip green only via the
  heals.
- Zero edits to the review doc's findings -- closure is the
  append-only addendum with the `| id | status | closure |`
  CLOSED table + the Defect pins paragraph.
- Both heals are single-line, in place, inside the surfaces
  the dispatch named; every other graft/code byte stands.
- The healed text carries no falsified literal forward: the
  leg comment's understated figure is gone everywhere, the
  msk row now names the value the wire actually emits.
