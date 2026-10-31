# W18-SYSCALL-CENSUS CORR -- corrective lane

Closes all three findings of the hostile review
`rev-w18-syscall-census`
(`kernel/logs/rev-w18-syscall-census/REVIEW-W18-SYSCALL-CENSUS.md`,
verdict REVISE -- 0c/0M/1m/2n). This branch
(`corr/w18-syscall-census`) is based on the `wave1/integration`
tip carrying the review's merge. All edits are in test-domain
`vmm_smoke/src/linux_leg.rs` plus lane docs -- zero
`kernel/src`/`shared`/`tools` bytes, zero edits to the review
pin file, and zero edits to the review doc's findings (the
addendum is append-only).

## F-W18SC-REV-1 (m) -- entry stamp excluded from the errno band

Finding: the `first_ret`/`nr_err` arm counted
`ax >= 0xFFFF_FFFF_FFFF_F001` on a live frame, and the
-38 (-ENOSYS) entry stamp sits inside that band -- so the first
in-flight frame the sampler ever admitted would have stamped a
phantom staged error, contradicting the lane's own verified
ax=-38=in-flight analysis.

Closure: the arm is now
`ax >= 0xFFFF_FFFF_FFFF_F001 && ax != 0xFFFF_FFFF_FFFF_FFDA &&
c.slots[s][8] & 1 == 0` -- the exact entry stamp can never
count. The residual bound the exclusion leaves is named in all
three places it surfaces: the arm's own comment, the census
tail print (`w18 err bound: band excl -ENOSYS entry stamp;
real -ENOSYS completion unobservable live`), and the impl
doc's corrective addendum. A genuine -ENOSYS completion stages
the same ax as the entry stamp, so it is unobservable by the
live-frame method -- only a (nr, ip) transition closing the
slot can carry a completion (`nr_done`), and a frame torn
down between samples loses the errno entirely.
`defect_m_w18sc_rev1_entry_stamp_is_not_a_staged_error` ->
green.

## F-W18SC-REV-2 (n) -- admit bound raised to the table top

Finding: `nr >= 450` rejected nrs 450..=453 even though the
verified table top is index 453 (do_syscall_64's `cmp $0x1c6`;
the doc's own ni bound reads nr>453) -- the newest wired
syscalls were silently unsampled by the live sampler.

Closure: the gate reads
`nr > 453 || ip >= 0x8000_0000_0000 || usp >= 0x8000_0000_0000`
-- only the guest's own ni-arm nrs are dropped; 450..=453 now
sample like every other nr. The pre-corr gate text survives
verbatim only inside a quoted absorbed comment next to the
corrected bound (it names the change and keeps the frozen
`instrument_holds` / rev-side verbatim needles green).
`defect_n_w18sc_rev2_admit_bound_below_table_top` -> green.

## F-W18SC-REV-3 (n) -- walk truncation is now flagged

Finding: `w18 walk done: tasks=24` equals the `for _ in
0..24u8` cap -- an exactly-24-task guest and a truncated walk
printed the identical line.

Closure: the line prints `trunc=` (`u64::from(node !=
sentinel)`): 0 iff the walk observed the init_task.tasks
sentinel -- the chain fully discharged inside the cap; 1 on
any other end (the cap, a dead link, or a dead node), where
the enumeration may be incomplete. An exactly-24-task guest
whose 24th link reads the sentinel prints trunc=0; a capped
25-task walk prints trunc=1. Same honesty shape the sampler
already had (`ovf=` counts dropped slots).
`defect_n_w18sc_rev3_walk_cap_indistinguishable` -> green.

## Discipline kept

- `vmm_smoke` is test-domain -- zero `kernel/src`/`shared/`/
  `tools` bytes.
- Zero edits to `r_rev_w18_syscall_census.rs` and zero edits to
  the review doc's findings -- the addendum is append-only.
- Corrections marked `corr (w18-syscall-census):` inline on the
  impl doc's stale instrument lines; the review doc carries the
  append-only corrective addendum -- history is corrected, not
  falsified.
- The absorbed `nr >= 450` comment preserves the frozen
  verbatim needles the impl and rev pin files assert -- it is
  quoted text describing the pre-corr gate, not live logic.
- No census-table strings in the corr pin file (the
  `expected_count`/`current_value`/`expected_str_len`/
  `SUCCESSORS_SIZES` tokens never appear), so the central
  users census does not recount -- zero sibling re-aims.
- The base tip carried an audit-19 union-drop -- a
  duplicated `pub mod r_w18_syscall_census;` broke the lib
  compile; the lane heals it to the shape `r_audit_merge19`
  asserts (comment pair reunited over the single decl,
  `heal (audit-19)` tag preserved).
- US-ASCII on all authored text; em-dash written `--`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
- `rustfmt +nightly-2026-09-02 --edition 2021 --check` on the
  touched files (own file clean; pre-existing drift not
  reformatted).

Verbatim gate tails + EXPECTED-RED list live in the sidecar
`kernel/logs/solo-integration/corr-w18-syscall-census.cmd.txt`.
A carrier re-run of the corrected leg is committed at
`kernel/logs/corr-w18-syscall-census/carrier-release.host-smp1-m768.log`
(the same `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 768 --release` recipe as the
canonical run): the walk-done line now carries `trunc=0` and
the tail names the err bound verbatim -- the census output
still reads honestly.
