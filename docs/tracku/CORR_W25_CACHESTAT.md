# CORR-W25-CACHESTAT -- corrective leg of rev-w25-cachestat

The corrective leg closing the findings of
`docs/tracku/reviews/w25-cachestat.md` (VERDICT REVISE --
0C/0M/3m/1nn; the review merged at `63e8ef7ba` onto
`wave1/integration`, the tip this lane branched off; rev pin
`kernel/tests/r01a-host/src/r_rev_w25_cachestat.rs`, review
evidence `kernel/logs/rev-w25-cachestat/`). The four
`defect_F_w25cs_rev{1..4}_*` pins assert the FIXED states;
this lane lands the remedies with zero edits to the review
pin, the review doc's findings, the review sidecar, and the
review evidence -- closure rides the corr pin
`kernel/tests/r01a-host/src/r_corr_w25_cachestat.rs`, this
doc, and the append-only `## Corrective addendum
(corr-w25-cachestat)` at the END of the review doc.

The review's mechanism verdict was SOUND: every finding is a
record-surface heal on committed text, re-verified against
the wire and a fresh host probe rather than trusted.

## F-W25CS-REV-1 (m) -- secretmem host record falsified -- CLOSED

The recorded claim ("memfd_secret returns -ENOSYS on this
host/box, secretmem disabled at boot, the leg carries
rc=-38") was falsified on this host (6.8.0-1061-aws):
`memfd_secret(0)` returns a valid fd bare AND under the
lane's own `sudo -n unshare -Urn --fork --pid --mount-proc`
envelope, and cachestat on that fd answers rc=0 with zero
counts. `/proc/cmdline` carries no secretmem knob -- the
kernel default is enabled. The door belongs to the PRESENT
family here.

- `kernel/logs/w25-cachestat/host-probe.log` -- the fd
  taxonomy parenthetical re-narrated: memfd_secret returns a
  valid fd on this host (bare + envelope) and cachestat on
  it answers rc=0 zero counts; the persona's both-families
  sec-stage binding stays (it is honest).
- `kernel/logs/solo-integration/w25-cachestat.cmd.txt` --
  DISCLOSURE 5 re-narrated to the same measured truth.
- Receipt: `kernel/logs/corr-w25-cachestat/corr-reprobe.txt`
  -- this lane's own raw nr-447 + nr-451 probe transcript,
  bare and under the lane's envelope, plus the /proc/cmdline
  knob absence. The guest wire `sec rc=0 c=0` is untouched
  (the guest's 6.6 door genuinely exists).

## F-W25CS-REV-2 (m) -- fabricated wire field -- CLOSED

The wire's frk mark is `w25cs frk cp=374 rc=0 c=3 wst=0
ok=1` (carrier :68748): it carries `c=3` and `wst=0` and NO
dirty field -- the persona's frk stage never prints one.
The narrated `frk` dirty value was projected from wr4's
shape and is off both surfaces:

- `kernel/logs/solo-integration/w25-cachestat.cmd.txt`
  CARRIER PROOF -- the GUEST DELTA parenthetical now records
  the verbatim wire fields: the genuine tmpfs-dirty legs
  wr4/rd4/dn4/mmw carry d=4; the frk mark carries c=3 wst=0
  with no dirty field.
- `kernel/logs/w25-cachestat/host-probe.log` -- the
  GUEST-VS-HOST DELTA parenthetical records the same
  verbatim fields.

## F-W25CS-REV-3 (m) -- "each appears 2x" multiplicity falsified -- CLOSED

The committed carrier is a one-boot, single-iteration wire:
cmd.txt records `iteration=1 of 1` /
`iter1_terminal_marker=observed`, every `w25cs <stage>` mark
appears exactly once in the 120,450-line log, and the
`w25cs done:` census carries all `=1` stage fields. The
sidecar's "guest iterates twice -> each appears 2x" claim
was false (the "=1s" half was true) and is healed:
`kernel/logs/solo-integration/w25-cachestat.cmd.txt`
CARRIER PROOF now narrates the singleton wire honestly.

## F-W25CS-REV-4 (nn) -- denial-record filename mislabel -- CLOSED

The verbatim loader denial lives in
`kernel/logs/w25-cachestat/carrier-denied-at-tip.log` (:217)
-- the release log is the 120,450-line LANDED wire and
carries zero `denied` hits. Both mislabeled surfaces are
healed:

- `kernel/logs/solo-integration/w25-cachestat.cmd.txt` GOAL
  EVIDENCE -- the release log is now labeled the landed
  wire, and `carrier-denied-at-tip.log` is listed as the
  verbatim loader-denial transcript (:217).
- `kernel/logs/w25-cachestat/host-probe.log` -- the carrier
  run evidence citation now names
  `carrier-denied-at-tip.log` for the loader's verbatim
  denial verdict.

## Scope + gates

Corr pin `kernel/tests/r01a-host/src/r_corr_w25_cachestat.rs`
(one pin per finding + defect-pin-verbatim + declared-scope +
heal-confinement + bookkeeping); lib.rs x3 (sorted MODS +
pair-adjacent ROWS + END decl). Sidecar
`kernel/logs/solo-integration/corr-w25-cachestat.cmd.txt`
records the verbatim gates: filtered pin runs
(`r_corr_w25_cachestat`, `r_rev_w25_cachestat`), the paired
suite (base `63e8ef7ba` detached vs head) with the FAILED-list
comm and EXPECTED-RED -> GREEN attribution, and `bash
tools/check-abi-freeze.sh` PASS. Evidence + suite tails under
`kernel/logs/corr-w25-cachestat/` (.gitignore negations:
.log/.txt). US-ASCII throughout; rustfmt applied to the pin
file.

ZERO bytes in kernel/, shared/, libveridian/, pm/,
vmm_smoke/, tools/; the lone init/src byte is the
`init/src/loader.rs` `heal (corr-w25-cachestat)` clause
grafted LAST inside the mega-line comment chain (the armed
`limit:` field stays ONE line, untouched). The healed record
surfaces are `kernel/logs/w25-cachestat/host-probe.log` and
`kernel/logs/solo-integration/w25-cachestat.cmd.txt` only --
the review pin file, the review doc's findings text, the
review sidecar, and the rev evidence dir are byte-frozen
(`corr_defect_pins_verbatim` asserts the pin's base bytes).
