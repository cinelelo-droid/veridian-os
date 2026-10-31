# CORR-W23 Post-Userspace -- corrective leg

Lane `corr-w23-post-userspace` (corr/w23-post-userspace off
origin/wave1/integration @355c4607d, the tip carrying the
review's merge) closing all six findings of the hostile review
`rev-w23-post-userspace`
(`docs/reviews/REVIEW-W23-POST-USERSPACE.md`, verdict REVISE --
0c/0M/3m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs`) and
zero edits to the review doc's findings (append-only corrective
addendum) -- the defect pins flip green via real fixes. Every
closure is doc/record-side: the impl lane doc, the impl
sidecar, the impl TRACK-U row, the lib.rs END-decl comment,
the .gitignore comment, and the second-pass lane's doc +
pin comment + TRACK-U row. Zero
`kernel/src`/`shared`/`init`/`tools`/`vmm_smoke` bytes.

No corrective carrier re-run is owed: every finding is a
documentation/record defect against already-committed
artifacts -- the committed canonical logs stay the runtime
evidence under the frozen pins. Each fix's obligation is
re-derived host-side by `r_corr_w23_post_userspace.rs` instead
(the committed logs are re-censused live, not paraphrased).

## Finding -> fix map

**F-W23PU-REV-1 (m) -- three committed surfaces asserted a
re-run outcome the committed AFTER log contradicts.** The
committed carrier records `resets=0`, `gen=0`, exactly one
`w15 userspace` print (boot-1's @exit=5394), zero bound
prints, and the guest poweroff at `exits=17250` -- no gen=2
commit, no boot-2 crossing, no cap shutdown exists to be
recorded. All three surfaces now name the committed outcome:
the TRACK-U `| w23-post-userspace |` row, the lib.rs
`r_w23_post_userspace` END-decl comment, and the `.gitignore`
lane comment each state that the re-run stalls pre-commit (the
w20 script frozen at 28/52) and that the close is verified by
the committed-log decomposition + the mechanism pins, not a
live second boot. The row's "4 tests" miscount is corrected to
5 (the impl pin file's real count). Re-derived in
`corr_rev1_committed_outcome_named` (the AFTER log is re-read
for the actual outcome and the pin file's `#[test]` census is
counted live).

**F-W23PU-REV-2 (m) -- the "945" anchor is relabeled and the
impossible sum is gone.** The streak's currency is kernel-rip
exits only (`w15_kernel_hi` clears solely at the commit reset,
so the 18 post-commit decompressor low-rip exits can neither
count nor reset): the bound's 8192 = **926** boot-1 kernel-rip
tail (last pre-commit CPL3 exit :120560, second banner
:125376] + **7266** boot-2 bring-up kernel-rip exits (banner,
bound :163253] -- exact. The "945" figure is re-anchored to
its true window: all exits [last CPL3 exit, banner] = 926 +
18 + 1 boundary CPL3. The `reboot: Restarting system` flush
(:121062) -> banner window measures 846. The doc's
decomposition, its "8192 = ..." line, the lib.rs comment, the
TRACK-U row, and the impl pin header prose now carry the
kernel-rip arithmetic; the sidecar's impossible
`945+7266=8211 >= 8192` is corrected (the bound prints the
`w15_post_streak` counter verbatim at exactly 8192). Re-derived
in `corr_rev2_streak_currency_rederived` (the windows and the
kernel-rip split are recomputed from the committed BEFORE
log's exit stream).

**F-W23PU-REV-3 (m) -- the second-pass ledger carries the
adjudicated truth.** `docs/tracku/W23_SECOND_PASS.md` now
carries an appended correction note (its findings history is
kept): the parked `nr=169` frame is boot-1's init in-flight
inside sys_reboot -- fee1dead/28121969/0x1234567 =
LINUX_REBOOT_MAGIC1/2/CMD verbatim, `ax=0xffffffffffffffda`
the -ENOSYS entry_SYSCALL_64 stamp, first sighted
@exit=20222 pre-commit and re-printed off the stale slot
table -- and boot-2 produced zero CPL3 exits (one crossing
print total, all 9 `w18 new nr=` sightings pre-commit,
`stage=console`, `user_exits=5054 init_exits=5054` all in
boot-1's init band). The two falsified sentences (the
Evidence chain and the successor-bound section) are corrected,
and the `| w23-second-pass |` TRACK-U row plus the
`r_w23_second_pass.rs` post-commit comment name the residue.
Re-derived in `corr_rev3_second_pass_ledger_corrected` (the
corollary evidence is re-censused from the committed BEFORE
carrier).

**F-W23PU-REV-4 (n) -- one committed run, named.** The doc's
Evidence bullet and residual-bound paragraph and the sidecar
now name the single committed run; the "two runs" /
"exits=17252" claims are gone. The committed run's artifact
is proven: `sha256(carrier-release.host-smp1-m768.log)` pairs
the `.cmd.txt` `iter1_log_sha256` record verbatim (recomputed
live in `corr_rev4_one_run_committed`).

**F-W23PU-REV-5 (n) -- the printed census fields, not a
"running task" label.** The doc's corollary point now reads
the printed fields: task-list head `w16 task pid=1
comm=swapper/0 st=0x102 oncpu=0` over a kernel-thread-only
table (kworker/kthreadd/...), every `w16 task` row
`oncpu=0`, `w15 pid1: not found in task list`, dead pid1
ptregs `cs=0x1f0f ip=0x0 usp=0x0`. No running-task marker
exists in the dump -- verified by re-reading every task row
in `corr_rev5_census_prints_named`.

**F-W23PU-REV-6 (n) -- park-poll cycles, not deliveries.**
The idle-churn line now names the 1266 boot-2 HLT exits as
park-poll cycles (inside the census's `park_polls=2030`) and
cites the real delivery count: `w15 done:
halt_entries=1995 wake_deliveries=4 resumed_exits=1995
park_polls=2030`. Re-derived in
`corr_rev6_park_poll_cycles_named` (the census line is
re-read and the boot-2 HLT count recomputed from the exit
stream).

## Discipline kept

- Zero edits to `r_rev_w23_post_userspace.rs` -- the
  `defect_*_w23pu_rev*` pins assert the corrected states and
  flip green on this branch; `corr_defect_pins_verbatim`
  re-checks all six names verbatim plus the review doc's
  finding ids and the addendum CLOSED count (exactly 6).
- Zero edits to the review doc's findings -- the closure is an
  append-only `## Corrective addendum (corr-w23-post-userspace)`
  with `| id | status | closure |` rows and a Defect pins
  paragraph.
- The second-pass doc's history is kept -- the correction is an
  appended note (same convention as the corr-w23-second-pass
  "Residual re-decoded" block); the falsified sentences are
  corrected in place so the ledger no longer asserts them.
- Every correction was re-derived from committed artifacts:
  the AFTER log's outcome census, the BEFORE log's exit
  stream (windows, kernel-rip split, buckets, HLT count), the
  bound-census task table, the `w15 done` delivery census, and
  the committed run's sha256 pairing -- not the review's
  paraphrase.
- Zero `kernel/src`/`shared`/`init`/`tools`/`vmm_smoke` bytes;
  the authored surfaces stay US-ASCII.

## Gates

- serial r01a-host suite (paired clean trees, run from /tmp):
  this lane's 8 pins green; all six `defect_*_w23pu_rev*` pins
  flipped green; residual red classified in the sidecar
  `kernel/logs/solo-integration/corr-w23-post-userspace.cmd.txt`
  (paired base-vs-head FAILED-name comm).
- `bash tools/check-abi-freeze.sh`: PASS (zero kernel/src +
  shared bytes).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean (vmm_smoke untouched this lane -- the check re-verifies
  the scope claim compiles).
- rustfmt: this lane's pin file formatted + `--check` clean;
  lib.rs never formatted wholesale (mod-declaring file -- own
  lines match sibling style).
- US-ASCII: all lane-authored + corrected files clean.
