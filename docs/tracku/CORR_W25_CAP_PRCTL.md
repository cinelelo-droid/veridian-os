# CORR-W25 CAP-PRCTL -- corrective leg

Lane `corr-w25-cap-prctl` (corr/w25-cap-prctl off
origin/wave1/integration tip `6e4860ef8` -- the review's
own merge, which already carried the F-4 diff3-marker
heal) closing the three open findings
of the hostile review `rev-w25-cap-prctl`
(`docs/tracku/reviews/w25-cap-prctl.md`, verdict REVISE --
0C/0M/0m/4nn). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_cap_prctl.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-cap-prctl)`). The lane
delta is record surfaces only: the lane doc's two falsified
clauses, the loader mega-line's `w25cp` arm count inside
the cap-prctl clause (one word, zero other bytes), the impl
pin's three stale comment sites, and the lane sidecar's
`get` bullet gloss -- no emit loop, wire byte, kernel,
init-logic, or tools byte.

No corrective carrier re-run or persona re-pack is owed:
every finding is a record-surface falsity -- the committed
carrier
(`kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.log`,
sha256
`0f0bcf7374032a571edbb536ae4912faf96fb23f2cfb9ba7e3bde81aeca3db1f`,
95,148 lines) already carries the truth and stays the
runtime evidence under the frozen pins. The healed states
are re-derived host-side by `r_corr_w25_cap_prctl.rs`.

## Finding -> fix map

**F-W25CAP-REV-1 (nn, record-only) -- "the sixteen w25cp
census arms" miscount on three surfaces.** The lane doc
(:93), the loader's armed-literal clause
(`init/src/loader.rs:2804`), and the impl pin's own doc
comment (:92, repeated :593) all claimed SIXTEEN census
arms. The committed machinery arms FIFTEEN mark scans per
site: the fourteen stage marks (ini..all) plus the `bnd`
refusal-door counter -- `grep -c 'contains("w25cp '` on
`vmm_smoke/src/linux_leg.rs` reports 30 arms across the two
drain sites (15 x 2), the eighteen counter decls are 15
stage+bnd + cg/cs/pc, and the pin's own machinery comment
at :138 already read "the same fifteen scans". CLOSED: the
lane doc and the loader clause record fifteen verbatim and
the impl pin's comments no longer contradict the :138
comment. Re-derived in `corr_rev1_census_arms_fifteen`
(the leg's 15x2 arm census re-counted + the counter decl
block re-parsed + all three surfaces carry the healed
literal + the miscount literal is gone from all three).

**F-W25CAP-REV-2 (nn, record-only) -- the sidecar's `get`
bullet glossed the capget masks as "a full bounding
set".** `kernel/logs/solo-integration/w25-cap-prctl.cmd.txt`
glossed `e=ffffffff p=ffffffff e2=000001ff p2=000001ff` as
"a full bounding set on the payload kernel's init, all 41
caps". The bounding set (`cap_bset`) is a separate kernel
object the `brd` stage reads via `PR_CAPBSET_READ` (rc=1
for CAP_SYS_BOOT, -EINVAL for cap 64); the capget datap
pairs are the effective and permitted masks. CLOSED: the
bullet names "the live effective+permitted mask pair on
the payload kernel's init, all 41 caps". Re-derived in
`corr_rev2_get_bullet_real_masks` (uart.h capget/capset/
prctl nrs + PR_CAPBSET_READ constant re-read + the healed
bullet's window carries the real mask names and no
bounding-set gloss + the `brd` bullet's true bounding-set
read stands verbatim).

**F-W25CAP-REV-3 (nn, record-only) -- the comm-door
novelty claim overreached.** The lane doc (:9-13) claimed
the comm name doors "were all unexercised until this
persona" and the impl pin's doc comment claimed "the
per-task prctl doors were unexercised" -- overbroad:
`tools/linux-guest/src/w25-acct-init.c` already ran
`w25_prctl(W25_PR_SET_NAME, "w25ackid")` (:171) with the
kernel's acct_v3 record verifying `comm=w25ackid ok=1`, and
w25-landlock + w25-seccomp ran `PR_SET_NO_NEW_PRIVS`. Only
the `PR_GET_NAME` read-back door was genuinely novel; the
mark-prefix novelty ("no capget/capset/prctl mark
existed") stays true. CLOSED: both surfaces scope the
claim to the comm-name read-back and disclose w25-acct's
prior `PR_SET_NAME` exercise plus the landlock/seccomp
`PR_SET_NO_NEW_PRIVS` exercise. Re-derived in
`corr_rev3_comm_door_scoped` (acct's SET_NAME call site +
the kernel-verified `w25ackid` string re-read + both
healed surfaces carry the scoped claim + the w25-acct
disclosure).

## Discipline kept

- RECORD-SURFACE-ONLY: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, `tools` bytes; `init/` delta
  is exactly the one-word heal inside the loader mega-line's
  cap-prctl clause (`sixteen` -> `fifteen` in the `w25cp`
  arm count, zero other bytes). The rest of the delta is
  the .gitignore negation pair, the TRACKER's new corr END
  row, the review doc's append-only addendum, this corr
  doc, the lane sidecar's `get`-bullet gloss, the impl
  pin's healed comments, the lane doc's healed clauses,
  this lane's own pin file + lib.rs admits + paired gate
  logs under `kernel/logs/corr-w25-cap-prctl/`, and the
  corr sidecar. The scope pin
  `corr_scope_record_surfaces_only` asserts the committed
  delta name-list plus append-only on the review doc,
  row-confinement on TRACKER, and fix-sites-only
  confinement on every healed surface.
- Frozen surfaces untouched: `r_rev_w25_cap_prctl.rs`
  byte-identical; the review doc's findings stand (the
  addendum is END-appended); the persona sources, pack
  script, uart headers, and the carrier log are
  byte-identical.
- The defect pins flip green by the real fixes named in
  each finding's FIXED clause (the corrected records now
  hold), not by editing the pins.
  `defect_n_w25cap_rev4_gitignore_markers`
  (F-W25CAP-REV-4) was already green at this lane's base
  -- the merge union dropped the committed diff3
  markers; no corr touch owed.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=/tmp/<leg>-target
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run (base detached at `6e4860ef8`, head this
  branch); sorted FAILED-name comm = base-only exactly the
  three defect pins flipping green; head-only = sanctioned
  successor-scope classes only. Verbatim logs + sorted
  lists under `kernel/logs/corr-w25-cap-prctl/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none` -- clean (this lane authors zero
  vmm_smoke bytes).
- `rustfmt --edition 2021` on `r_corr_w25_cap_prctl.rs`;
  US-ASCII on every authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-cap-prctl.cmd.txt`.
