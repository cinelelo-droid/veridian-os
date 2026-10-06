# CORR-W25 SCM_RIGHTS -- the corrective lane closing the three findings of rev-w25-scm-rights

`corr/w25-scm-rights` closes the three findings of the
hostile review `rev-w25-scm-rights`
(`docs/tracku/reviews/w25-scm-rights.md`, verdict REVISE --
0C/0M/0m/3nn; the review merged at `91283b8ca` on
`wave1/integration`, and this lane branched off that tip --
the review merge was already in, so no fuse was needed).
All three findings are record-honesty nits on the impl
sidecar `kernel/logs/solo-integration/w25-scm-rights.cmd.txt`:
a stale init sha, a fabricated nxh control-length gloss, and
an unqualified foreign-census zero-claim. The frozen
`defect_*_w25sr_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_scm_rights.rs` assert
the corrected states; this lane's fixes flip all three
green, and the lane's own pins re-derive each healed state
independently (pack re-run, host-kernel probe re-run,
frozen-carrier re-parse).

Scope: record surfaces only. Zero kernel/src, shared,
libveridian, vmm_smoke, init, pm, or tools bytes; the rev
pin, impl pin, impl doc, carrier pair, and both
`kernel/logs/{w25,rev-w25}-scm-rights/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-scm-rights)`; the TRACK-U
delta is exactly the `| corr-w25-scm-rights |` END row; the
impl sidecar delta's removed lines are confined to the
three fix sites; lib.rs and .gitignore deltas are add-only.
No corrective carrier re-run is owed: nothing on the wire
was wrong -- only the record was.

## Finding -> fix map

- **F-W25SR-REV-1 (nn)** -- sidecar `init ELF sha256
  d2cded30..` is a stale needle off a pre-final persona
  build. CLOSED: the sidecar now records the verbatim
  pack-emitted init sha256
  `40d9870703b81b58bdd4680fdb3e4cd6cda07f7fca914ccb03bd78d8c32275c0`
  -- the lane's own pack invocation re-run on this tree
  emits exactly this init and reproduces the recorded cpio
  sha `1c300c3e..` byte-exact, proving the toolchain -- and
  keeps the stale `d2cded30..` only inside an explicit
  correction note naming it a stale needle. The review's
  own `pack-rerun.txt` measured the same sha.
- **F-W25SR-REV-2 (nn)** -- sidecar nxh read-out `cl=40 =
  CMSG_SPACE(8)` fabricated: the mark carries no `cl` field
  and the ABI produces 24, not 40. CLOSED: the read-out now
  records ncm=1 with no cl field and the received
  msg_controllen 24 = CMSG_LEN(8) -- one coalesced 2-fd
  cmsg, the host-kernel probe's verbatim measure
  (`host-probe.txt`: controllen=24, ncmsgs=1, cmsg0len=24;
  re-compiled and re-run on the corr box to the same
  numbers). The fabricated claim is fully gone from the
  sidecar.
- **F-W25SR-REV-3 (nn)** -- the foreign-census sweep's
  "every counter 0" claim is falsified by `w25rtc`'s
  undisclosed device-ambient counters. CLOSED: the sweep
  now scopes the claim to mark-driven counters and names
  `w25rtc done:` verbatim (`idx=32 drd=30 dwr=2 uip=6` --
  the kernel's own rtc_cmos boot probe on the emulated door,
  not persona marks) next to the already-disclosed w25mf
  -1 sentinels; re-parsed off the frozen carrier in-pin.

## Closure table

| id | severity | status | healed surface |
|----|----------|--------|----------------|
| F-W25SR-REV-1 | nn | CLOSED | impl sidecar init-sha block records `40d98707..` + stale-needle disclosure |
| F-W25SR-REV-2 | nn | CLOSED | impl sidecar nxh bullet records ncm=1 / no cl / controllen 24 |
| F-W25SR-REV-3 | nn | CLOSED | impl sidecar foreign-census sweep names w25rtc ambient counters |

Defect pins flipped green:
`defect_1_w25sr_rev1_sidecar_init_sha_stale`,
`defect_2_w25sr_rev1_nxh_cl40_fabricated`,
`defect_3_w25sr_rev1_rtc_ambient_undisclosed`
(`kernel/tests/r01a-host/src/r_rev_w25_scm_rights.rs` --
frozen, untouched).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=/tmp/<leg>-target
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- paired base-vs-head run (base detached at `91283b8ca`,
  head this branch); sorted FAILED-name comm = base-only
  the three `defect_*_w25sr_rev*` pins flipping green
  lane-side; head-only = sanctioned sibling-scope classes
  only (frozen-scope/self-purity pins reading this lane's
  new files, integrator-owned). Verbatim logs + sorted
  lists under `kernel/logs/corr-w25-scm-rights/`.
- `bash tools/check-abi-freeze.sh` -- PASS (record-only
  lane, zero ABI surface drift).
- Pack re-run under
  `tools/linux-guest/pack-w25-scm-rights-initramfs.sh` --
  init ELF sha256 `40d98707..`, cpio sha256 `1c300c3e..`
  byte-exact (in-pin, also used to close F-1).
- Host-kernel 2-cmsg coalescing probe re-compiled + re-run
  -- `controllen=24 SPACE8=24 cmsg0len=24 ncmsgs=1`
  (in-pin, used to close F-2).
- `rustfmt --edition 2021` on `r_corr_w25_scm_rights.rs`;
  US-ASCII on every authored surface.

See the sidecar
`kernel/logs/solo-integration/corr-w25-scm-rights.cmd.txt`
for the verbatim gate tails, the paired attribution, and
the EXPECTED-RED classification.
