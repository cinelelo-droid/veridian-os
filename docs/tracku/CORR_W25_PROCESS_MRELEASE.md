# CORR-W25-PROCESS-MRELEASE -- corrective leg closing all 4 rev-w25-process-mrelease findings

Lane: `corr/w25-process-mrelease` off
`origin/wave1/integration` tip `6479fc38a` (the review's own
merge commit -- the hostile review of the
`w25-process-mrelease` merge `6ea32d958` had already landed,
so no fuse was needed). Review:
`docs/tracku/reviews/w25-process-mrelease.md` (verdict
REVISE -- 0C/2M/0m/2nn). The `defect_F_w25mre_rev{1..4}_*`
pins in `kernel/tests/r01a-host/src/r_rev_w25_process_mrelease.rs`
assert the FIXED states; the closures land with zero edits
to the review pin file, zero edits to the review doc's
findings (an append-only `## Corrective addendum
(corr-w25-process-mrelease)` section closes the report),
and zero kernel/src/shared/libveridian/pm/vmm_smoke/tools
bytes -- the lone init/src byte is the sanctioned loader
clause graft for F-3.

## F-W25MRE-REV-1 [M] -- the "prm = 0 under strace" claim is falsified by the committed strace itself

The records claimed the narrated FIFO+affinity cover sealed
the v2 trio under ptrace, but the committed
`dry-run.strace` records `process_mrelease(9, 0) = -1 ESRCH`
at :320 between the `k2l` and `prm` mark writes -- that IS
the prm measurement, and under ptrace all three fused trios
lose the kill->release window (rel/dup/prm = -ESRCH, the
review's re-probe reproduces -3/-3/-3).

CLOSED: all four record surfaces now carry the honest
per-envelope table verbatim -- strace -3/-3/-3, un-straced
0/-3/0 (dry-run.out), guest 0/0/0 (carrier) -- and none
claims the strace measured prm=0:
`kernel/logs/w25-process-mrelease/host-probe.log` (ADDENDUM
item 2 rewritten), the impl sidecar
`kernel/logs/solo-integration/w25-process-mrelease.cmd.txt`
(DISCLOSURE 2 rewritten), `docs/tracku/W25_PROCESS_MRELEASE.md`
(race-honest paragraph + dry-run evidence bullet
rewritten), and the TRACK-U `| w25-process-mrelease |` impl
row (DISCLOSURE 2 rewritten).

## F-W25MRE-REV-2 [M] -- committed host dry-run evidence produced by an uncommitted persona variant

The committed `dry-run.strace` records the persona
executing `open("/tmp/w25mr-wire.out",
O_WRONLY|O_CREAT|O_TRUNC) = 4` (:140) followed by 40
`write(4, "<mark line>")` calls, each paired with the
failing `ioperm(0x3f8, 0x8, 1) = -1 EPERM` -- a mark-mirror
build that exists in no committed source revision (every
committed emit is `w25_com1_raw` ioperm+outb only, so the
committed binary under the documented -Urn envelope emits
ZERO marks -- reproduced on the review's
committed-binary-reprobe.strace). `dry-run.out` is the
mirror file renamed, captured from the variant's un-straced
run.

CLOSED on the records surfaces (the sanctioned heal class
for this lane -- zero tools bytes): the mirror variant is
named on host-probe.log (new ADDENDUM item 3), the impl
sidecar (new DISCLOSURE 4 + the host-dry-run gate tail),
the lane doc (dry-run evidence bullet), and the TRACK-U
impl row (new DISCLOSURE 3). The sibling dry-patch
convention (`dup2(1,300)` + `w25_write(300)`, the
w25-memfd-secret "dup'd fd 300") is named for contrast; the
door ledger (12 mrelease + 4 pidfd_open door-for-door in
both traces) is genuine and unaffected.

## F-W25MRE-REV-3 [nn] -- the frozen loader clause records pre-rename literal names

The clause's "new .rodata literals 24B ("w25mr " + " pf=" +
"w25mr done:")" carried the pre-rename `w25mr` tag; the real
literals are `w25mre `/`w25mre done:` (verified in the
merged ELF -- the done print's literal is
`print("w25mre done:")` in linux_leg.rs).

CLOSED: the clause's literal names re-recorded in place
inside the same clause window -- `("w25mre " + " pf=" +
"w25mre done:")` -- the 24B figure is true under the real
names; every other clause byte identical, and a
`Re-aim (corr-w25-process-mrelease)` graft clause appended
to the lane's own clause region records the heal. Lone
init/src byte in the lane delta.

## F-W25MRE-REV-4 [nn] -- dangling cross-reference for the superseded attempt-1 carrier sha

The sidecar's CARRIER OUTCOME cited "the lane doc's
DISCLOSURE" as holding the superseded attempt-1 carrier
log's sha256; no surface records one -- the artifact was
never committed (superseded inside the same carrier-proof
commit e8fbe2a3d).

CLOSED: the citation is re-anchored to the truth on
`kernel/logs/solo-integration/w25-process-mrelease.cmd.txt`
-- CARRIER OUTCOME now records that the superseded
attempt-1 log was never committed and that no committed
sha256 exists for it (pointing at DISCLOSURE 3 + the lane
doc's stale-binary paragraph for the narrative);
DISCLOSURE 3's own "recorded under CARRIER OUTCOME"
forward reference is corrected the same way, and the lane
doc's stale-binary paragraph records the sha256's
non-existence.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_process_mrelease.rs` (defect pins frozen --
  verified byte-identical vs `BASE_SHA` in
  `corr_defect_pins_verbatim`).
- Zero edits to the review doc's findings -- closure lands
  via the append-only `## Corrective addendum
  (corr-w25-process-mrelease)` section.
- Heals confined to the declared surface set (lane doc,
  impl sidecar, host-probe.log, TRACK-U impl row, the
  loader clause region, plus corr record surfaces); the
  `corr_scope_*` pins diff the frozen `BASE_SHA..LANE_HEAD`
  window.
- No re-run of the carrier or persona owed: all four
  findings are record-class; the race-honest machinery, the
  door ledger, the census, and the fence claims all verified
  substantive by the review itself.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/
  Cargo.toml --lib` -- paired base-detached `6479fc38a` vs
  head; the 4 `defect_F_w25mre_rev*` pins flip green at head
  and every `r_corr_w25_process_mrelease` pin green; comm
  classification in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the pin file; US-ASCII on all
  authored surfaces.
