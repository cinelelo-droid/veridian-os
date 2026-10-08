# CORR-W25-MOUNT-SETATTR -- corrective leg of rev-w25-mount-setattr

The corrective leg closing the findings of
`docs/tracku/reviews/w25-mount-setattr.md` (VERDICT REVISE --
0C/0M/2m/0nn; the review merged at `9dbfa5809` onto
`wave1/integration`, the tip this lane branched off; rev pin
`kernel/tests/r01a-host/src/r_rev_w25_mount_setattr.rs`,
review evidence `kernel/logs/rev-w25-mount-setattr/`). The
two `defect_F_w25sb_rev{1,2}_*` pins assert the FIXED states;
this lane lands the remedies with zero edits to the review
pin, the review doc's findings, the review sidecar, and the
review evidence -- closure rides the corr pin
`kernel/tests/r01a-host/src/r_corr_w25_mount_setattr.rs`,
this doc, and the append-only `## Corrective addendum
(corr-w25-mount-setattr)` at the END of the review doc.

The review's mechanism verdict was SOUND: every re-derived
technical claim held TRUE independently; both findings are
record-surface heals on committed text, re-verified against
the wire and the review's own four-tree ELF re-measure rather
than trusted.

## F-W25SB-REV-1 (m) -- fabricated carrier multiplicity -- CLOSED

The committed carrier is a one-boot, single-iteration wire:
every `w25sb <stage>` mark appears exactly once in the
125,929-line `carrier-release.host-smp1-m768.log`, the
carrier's own cmd.txt records `iteration=1 of 1`, and the
`w25sb done:` census carries all `=1` stage fields. The
sidecar's "guest iterates twice -> each appears 2x" claim was
false (the "=1s" half was true) and is healed:
`kernel/logs/solo-integration/w25-mount-setattr.cmd.txt`
CARRIER PROOF now narrates the singleton wire honestly --
all 38 counted marks ini..all present as singletons on the
one-boot wire. Same class as sibling F-W25CS-REV-3 (a
boilerplate claim copied from a multi-iteration leg).

## F-W25SB-REV-2 (m) -- stale/fabricated grafted sha256 -- CLOSED

The recorded grafted sha256
`88178f6ee093803f897c5c471eb0a14bdbb140275e5e23e4f17d43cd5331358a`
reproduces on no committed tree (the review rebuilt the ELF
deterministically on four trees: lane merge-base `b88e66b1c`
-> `1ed43aca..` byte-exact vs the recorded baseline, merge^1
`63e8ef7ba` -> `8f7cfa44..`, lane tip `4b529c9a8` ->
`41daf4ca..` 192p, merged tip `00cd0e573` -> `7e520db4..`
192p). Both stale surfaces now record the true sha verbatim:

- `kernel/logs/solo-integration/w25-mount-setattr.cmd.txt`
  GATES -- the grafted sha now records `41daf4ca36e21bcf
  b8e44f5c43c0f8ca9232b7dd62b1f134514c943efb44529e`, the
  lane-tip grafted measure the sidecar's FEATURED ELF
  re-measure describes (baseline `1ed43aca..` untouched --
  it re-derived byte-exact).
- `init/src/loader.rs` :2837 w25-mount-setattr clause -- the
  grafted sha256 now records `7e520db465205976deab322bcb9ee
  0d951d00915d190ea944ad8227daab2e83e`, the merged-tip union
  ELF the clause's "re-measured on this tree" describes (in
  place inside the mega-line comment chain; the armed
  `limit:` field stays ONE line, untouched).
- TRACK-U impl row -- carries no sha256 literal at all (it
  records page counts + "sha of merge-base" only); the
  defect pin's TRACK-U arm is green at base AND head. No
  edit needed, none made.

The load-bearing claim itself stays TRUE on both grafted
candidates: PT_LOAD delta +1 = 192 pages via LOAD3's 32B
tail-slack crossing (162+18+12), demand 211 <= 256 inside
the armed band.

## Scope + gates

Corr pin `kernel/tests/r01a-host/src/r_corr_w25_mount_setattr.rs`
(one pin per finding + defect-pin-verbatim + declared-scope +
heal-confinement + bookkeeping); lib.rs x3 (sorted MODS +
pair-adjacent ROWS + END decl). Sidecar
`kernel/logs/solo-integration/corr-w25-mount-setattr.cmd.txt`
records the verbatim gates: filtered pin runs
(`r_corr_w25_mount_setattr`, `r_rev_w25_mount_setattr`), the
paired suite (base `9dbfa5809` detached vs head) with the
FAILED-list comm and EXPECTED-RED -> GREEN attribution, and
`bash tools/check-abi-freeze.sh` PASS. Evidence + suite
tails under `kernel/logs/corr-w25-mount-setattr/`
(.gitignore negations: .log/.txt). US-ASCII throughout;
rustfmt applied to the pin file.

ZERO bytes in kernel/, shared/, libveridian/, pm/,
vmm_smoke/, tools/; the lone init/src byte is the in-place
grafted-sha256 heal inside `init/src/loader.rs`'s
w25-mount-setattr clause (a comment-chain literal swap, the
armed `limit:` field untouched). The healed record surfaces
are `kernel/logs/solo-integration/w25-mount-setattr.cmd.txt`
and the `init/src/loader.rs` clause only -- the review pin
file, the review doc's findings text, the review sidecar,
and the rev evidence dir are byte-frozen
(`corr_defect_pins_verbatim` asserts the pin's base bytes).
