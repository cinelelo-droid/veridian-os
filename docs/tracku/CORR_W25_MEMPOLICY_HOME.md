# CORR-W25-MEMPOLICY-HOME -- corrective leg of rev-w25-mempolicy-home

The corrective leg closing the findings of
`docs/tracku/reviews/w25-mempolicy-home.md` (VERDICT REVISE
-- 0C/0M/0m/2nn; the review merged at `b8e1c55b3` onto
`wave1/integration`, the tip this lane branched off; rev
pin `kernel/tests/r01a-host/src/r_rev_w25_mempolicy_home.rs`,
review evidence `kernel/logs/rev-w25-mempolicy-home/`). The
two `defect_F_w25mh_rev{1,2}_*` pins assert the FIXED
states; this lane lands the remedies with zero edits to the
review pin, the review doc's findings, the review sidecar,
and the review evidence -- closure rides the corr pin
`kernel/tests/r01a-host/src/r_corr_w25_mempolicy_home.rs`,
this doc, and the append-only `## Corrective addendum
(corr-w25-mempolicy-home)` at the END of the review doc.

The review's mechanism verdict was SOUND: all 37 `w25hn`
marks `ok=1` on the committed carrier wire, the strace
tally honest door-for-door, the healed ELF fence clause
armed on the merged tree, zero unauthorized production
bytes. Both findings are narrative defects on committed
record text -- one stale measure presented as tip current,
one mark seated ahead of its true wire position -- healed
verbatim and re-derived against the committed leg, the
committed wires, and the elf-measure log rather than
trusted.

## F-W25MH-REV-1 (nn) -- the lane doc presented the superseded pre-heal measure as the lane tip -- CLOSED

`docs/tracku/W25_MEMPOLICY_HOME.md`'s census-graft paragraph
was written when the lane sat on the w25-faccessat2 union:
it carried the pre-heal tip's graft pair (the
w25-faccessat2-derived baseline/grafted shas, 193->193
PT_LOAD, demand 212->212, +44 headroom) as the current
measure, and named `w25ft` the graft's immediate census
predecessor where the committed tree's `w25pw` census sits
immediately before `w25hn` (`w25hn_arm` bare-called right
after `w25pw_arm` at both uart sites, `w25hn done:` :33851
printed right after `w25pw done:` :33822 in
vmm_smoke/src/linux_leg.rs; on the committed carrier wire
`w25hn done:` :116916 follows `w25pw done:` :116915). The
impl sidecar's FENCE block and the TRACK-U impl row carried
the same stale figures/phrasing. The pre-heal sha literals
are superseded provenance that belongs only in
`kernel/logs/w25-mempolicy-home/elf-measure.txt` under
"Prior measures (superseded on rebase)".

Heal: all three surfaces now record the healed-tip measure
-- BASELINE sha256 `1da3267b..` 193 PT_LOAD (163+18+12)
demand 212 -> GRAFTED sha256 `1db528ca..` 194 PT_LOAD
(164+18+12) demand 213, DELTA +1 page via the LOAD1 chain
push 0xa3000->0xa4000 (the w25pw union's thinned tail slack
stops absorbing the graft), +43 headroom inside the frozen
3840..4096 band -- and name `w25pw` the immediate
predecessor. The lane doc carries none of the superseded
literals forward; the sidecar keeps the pre-heal pair only
under a "Superseded provenance" label;
`defect_F_w25mh_rev1_stale_graft_narrative` flips green.

## F-W25MH-REV-2 (nn) -- `prc` seated inside the ENOENT bullet ahead of `mix` -- CLOSED

The lane doc's "measured chain, in wire order" listed `prc`
inside the ENOENT-family bullet ahead of `mix`; the wire
(and W25HN_STAGES_B, the committed carrier log, and
host-probe.log's P-table/`all` line) emit `prc` AFTER
`mix` -- position 30 of 37, the ENOENT family's fourth
verdict discovered late in the wire (the
process-policy-never-attaches leg). The TRACK-U impl row's
chain repeated the same early seat.

Heal: the doc gives `prc` its own bullet immediately after
`mix` ("the ENOENT family's fourth verdict, seated here in
true wire order strictly after `mix`"), and the impl row
re-seats the pair `mix` -EOPNOTSUPP -> `prc` -ENOENT in wire
order. The impl sidecar's probe block and
`kernel/logs/w25-mempolicy-home/host-probe.log` already
listed `prc` after `mix` -- verified, untouched;
`defect_F_w25mh_rev2_prc_wire_seat` flips green.

## Scope + gates

Corr pin
`kernel/tests/r01a-host/src/r_corr_w25_mempolicy_home.rs`
(one pin per finding with the healed states re-derived
against linux_leg.rs + elf-measure.txt + the carrier log +
host-probe.log + the STAGES_B blob + defect-pin-verbatim +
declared-scope + heal-confinement + bookkeeping); lib.rs x3
(sorted MODS + pair-adjacent ROWS `| w25-mempolicy-home-corr
|` after `| w25-mempolicy-home-rev |` + END decl). Sidecar
`kernel/logs/solo-integration/corr-w25-mempolicy-home.cmd.txt`
records the verbatim gates: filtered pin runs
(`defect_F_w25mh`, `r_rev_w25_mempolicy_home`,
`r_w25_mempolicy_home`, `r_corr_w25_mempolicy_home` -- one
filter per run), `bash tools/check-abi-freeze.sh` PASS, and
`cargo check -p init` clean (the loader comment graft).
US-ASCII throughout; rustfmt applied to the pin file.

ZERO bytes in kernel/src, shared/, libveridian/, pm/,
tools/, vmm_smoke/, bootloader/, crates/. The only touched
surfaces are the lane's own record surfaces: the
census-graft paragraph + mark chain of
`docs/tracku/W25_MEMPOLICY_HOME.md`, the FENCE/CENSUS
blocks + appended CORR ADDENDUM of the impl sidecar
`kernel/logs/solo-integration/w25-mempolicy-home.cmd.txt`,
the TRACK-U `| w25-mempolicy-home |` row text, and ONE
grafted clause comment inside `init/src/loader.rs` (clause
text only -- the armed `base: 3840`/`limit: 4096` literals
and the `limit:` line shape untouched). The review pin
file, the review doc's findings text, the review sidecar,
and the rev evidence dir are byte-frozen
(`corr_defect_pins_verbatim` asserts the pin's base bytes;
the review doc heal is append-only at END).

## Discipline kept

- Zero edits to `r_rev_w25_mempolicy_home.rs` -- the defect
  pins assert FIXED states and flip green only via the
  heals.
- Zero edits to the review doc's findings -- closure is the
  append-only addendum with the `| id | status | closure |`
  CLOSED table + the Defect pins paragraph.
- Every heal is record-text only, inside the surfaces the
  dispatch named; every graft/code byte stands, the loader
  graft is comment text alone.
- The healed text carries no falsified literal forward: the
  superseded measure pair and the `w25ft` predecessor
  phrasing are gone everywhere current; `prc` seats after
  `mix` on every mark-enumerating surface.
