# CORR-W25 NETLINK-ROUTE -- corrective leg

Lane `corr-w25-netlink-route` (corr/w25-netlink-route off
origin/wave1/integration tip `a989845f0` -- the merge that
landed the review) closing the four findings of the
hostile review `rev-w25-netlink-route`
(`docs/tracku/reviews/w25-netlink-route.md`, verdict
REVISE -- 0C/0M/0m/4nn). Zero edits to the review pin
file (`kernel/tests/r01a-host/src/r_rev_w25_netlink_route.rs`)
and zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-netlink-route)`). The
lane delta is record surfaces only: the impl lane
sidecar's net/skt glosses + cpio size + SECOND PASS comm
count, and the TRACK-U `| w25-netlink-route |` row's test
count -- no emit loop, wire byte, kernel, leg, init, or
tools byte.

No corrective carrier re-run or persona re-pack is owed:
every finding is a record-surface falsity -- the
committed carrier
(`kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.log`,
sha256
`ef8d55fd892e5775bec129849d562518f62ce91c8223668a1d3e143515af155a`,
120,397 lines) already carries the truth and stays the
runtime evidence under the frozen pins. The healed
states are re-derived host-side by
`r_corr_w25_netlink_route.rs`.

## Finding -> fix map

**F-W25NL-REV-1 (nn, record-only) -- the sidecar's
netinit gloss fabricated a three-socket story.** The
lane sidecar
(`kernel/logs/solo-integration/w25-netlink-route.cmd.txt`)
glossed `ctl=3` as "sockets opened (one per ioctls
batch)" and glossed `fd=4` as "after the three ioctls
sockets closed". The persona opens ONE control socket --
`ctl = w25nl_socket(AF_INET, SOCK_DGRAM, 0)` at
`w25-netlink-route-init.c` :609 returning fd 3 -- and
every ioctl in the stage rides it (lo addr/mask/flags +
eth0 index/addr/mask/flags/hwaddr), plus the `SIOCADDRT`
in the drt leg at :724; it stays open through the whole
netlink chain and closes dead last at :1057 (after
nlfd/nl2/nl3 at :1054-1056). `fd=4` is what the netlink
socket got BECAUSE fd 3 was still open. CLOSED: the net
bullet now names ctl=3 the single control socket's fd
value (one socket, all ioctls + SIOCADDRT, closed last),
and the skt bullet records fd=4 as BECAUSE the ctl
socket was still open. Re-derived in
`corr_rev1_ctl_one_control_socket` (init.c open/serve/
close sites re-walked + carrier `ctl=3`/`fd=4` marks
verbatim + sidecar fixed literals present + every stale
literal gone).

**F-W25NL-REV-2 (nn, record-only) -- the sidecar
recorded the cpio at the wrong size.** The same sidecar
recorded "initramfs.cpio (newc, 16,384 bytes)". The
byte-exact-reproducing artifact whose sha256 it records
(`224120bc..`) is 16,896 bytes -- 33 newc blocks, off by
exactly one 512-byte block. CLOSED: the cpio line
records 16,896. Re-derived in `corr_rev2_cpio_size_true`
(the pack script re-run this session emits a 16,896-byte
cpio whose sha256 matches the recorded `224120bc..`
byte-exact, with the init member 15,928 B /
`dc8fae1b..` -- the recorded sha was right, the recorded
size was not).

**F-W25NL-REV-3 (nn, record-only) -- TRACK-U claimed
"9 tests"; the pin file has 8.** The TRACK-U
`| w25-netlink-route |` END row described the host pin
as "9 tests"; `r_w25_netlink_route.rs` carries exactly
eight `#[test]` functions. CLOSED: the row records 8
tests -- surgical, the rest of the row verbatim.
Re-derived in `corr_rev3_tracku_row_eight_tests` (the
file's real `#[test]` census counted + the row's fixed
literal present + the stale count gone).

**F-W25NL-REV-4 (nn, record-only) -- the disclosed
paired-diff count was off by one.** The lane's PR body
disclosed "33 newly-red"; the committed record
`kernel/logs/w25-netlink-route/comm-head-only.txt`
carries 34 names (every one a foreign scope/census
guard pin plus the superseded
`r_w25_getrandom::stage_span_reaimed` literal; the
class, zero-own-module, and zero-healed claims all
true). The sidecar delegated the record to the PR
body, so the durable committed surface for the
correction is the sidecar's own SECOND PASS section.
CLOSED: SECOND PASS now binds the committed comm file
to its true 34-name count. Re-derived in
`corr_rev4_comm_count_true` (the committed file
recounted = 34 + the sidecar's binding literal
present).

## Discipline kept

- RECORD-DOMAIN ONLY: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, `init`, `tools` bytes --
  the whole lane delta is .gitignore negations, the
  TRACKER (impl-row count + new corr END row), the
  review doc's append-only addendum, the corr doc, the
  impl lane sidecar's three fix sites, this lane's own
  sidecar + pin file + lib.rs admits, and the paired
  gate logs under `kernel/logs/corr-w25-netlink-route/`.
  The scope pin `corr_scope_record_surfaces_only`
  asserts the committed delta name-list plus
  append-only on the review doc, row-confinement on
  TRACKER, and fix-site confinement on the impl
  sidecar.
- Frozen surfaces untouched: `r_rev_w25_netlink_route.rs`
  byte-identical; the review doc's findings stand (the
  addendum is END-appended); the impl pin, lane doc,
  persona sources, pack script, and carrier log are
  byte-identical.
- The defect pins flip green by the real fixes named in
  each finding's FIXED clause (the corrected records
  now hold), not by editing the pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run (base `/tmp/corr-w25nl-base` detached
  at `a989845f0`, head this branch); sorted FAILED-name
  comm = base-only exactly the four defect pins flipping
  green; head-only = sanctioned successor-scope classes
  only. Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-netlink-route/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- clean
  (this lane authors zero vmm_smoke bytes).
- `rustfmt` on `r_corr_w25_netlink_route.rs`; US-ASCII
  on every authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-netlink-route.cmd.txt`.
