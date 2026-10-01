# REVIEW - `w13-guest-oom` (PR #162 -> `wave1/integration`)

**Verdict: REVISE** - 0 critical / 1 major / 2 minor / 3 notes.

Reviewed at the fused head: lane `feat/w13-guest-oom` @ `af897e41c`
merged with `origin/wave1/integration` @ `02672b72b` (merge-base =
base tip, no fusion conflicts; review worktree head `39137806d` IS
the feat tip - the lane carries the union merges itself). Every
claim below was re-derived from the merged source and the committed
164,434-line carrier log; the w10 review family fabricated log
lines, so every verbatim claim was grepped against the log itself
and every arithmetic claim recomputed. Nothing in the PR text, ADR,
lane doc, or sidecar was trusted.

## Scope of the claim

The lane root-causes the Alpine guest's `Kernel panic - not
syncing: System is deadlocked on memory` park (the w13-self-ipi
m512 carrier log) to `plan_layout` deriving `ram_size` solely from
the payload footprint - 52 MiB e820, ~16.3 MiB buddy-managed -
and fixes it with `GUEST_RAM_FLOOR = 256 MiB` propagated
end-to-end: `AGENT_MEM_UNTYPED_SLOTS` [u64;24] -> [u64;72]
(+1065..1112, frozen-surface move under abi-freeze amendment),
pool 96 -> 288 MiB, grant band `child_base` 208 -> 512 / count
24 -> 72, probe-and-stop kernel carve, `--memory 768` canonical
runner, plus two follow-on holes (`GPA_BULK_BASE` 0x0400_0000 ->
0x4000_0000; `MAX_GMEM_MAPPINGS` 64 -> 192). Lane doc
`docs/tracku/W13_GUEST_OOM.md`, ADR `docs/adr/W13_GUEST_OOM.md`,
sidecar `kernel/logs/solo-integration/w13-guest-oom.cmd.txt`, run
record `kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.
cmd.txt`, carrier log `.../carrier-release.host-smp1-m768.log`,
pins `r_w13_guest_oom.rs` (12 `#[test]`).

## Re-derivation per axis

### 1. Root cause - evidence-cited, not post-hoc

- `plan_layout` at `vmm_smoke/src/boot/consumer.rs:201-203`:
  `need = max(pref_address + init_size, kernel_end) +
  initrd_end_len`; `ram_size = max(ceil4M(need), GUEST_RAM_FLOOR)`.
  Re-derived on the committed payload: bzImage `pref_address =
  0x1000000`, `init_size = 0x20d1000`; initramfs.cpio 817,664 B ->
  200 pages -> `0xC8000`; `need = 0x3199000` -> `ceil4M` =
  **52 MiB exactly** - the advertised span the m512 guest got. The
  floor's `max()` arm is the entire behavioral delta of the fix.
- Panic-log evidence holds verbatim: `Memory: 15640K/52860K
  available`, `managed:13084kB` + `managed:3644kB` (~16.3 MiB
  managed), panic at guest-t `248.121705`, 2,385 `untyped failure`
  lines ALL <= L5,140, zero `ept violation` lines in 210,921
  lines. The (a)+(c) inference follows: bounded spawn-time retype
  failures + zero EPT violations = designed starvation, not a
  leak. Not post-hoc.

### 2. Floor wiring - complete, no stale consumer

- `GUEST_RAM_FLOOR: u64 = 256*1024*1024` (consumer.rs:152); the
  only `let ram_size =` in the file is the max() (no second
  payload-bound assignment survives).
- `AGENT_MEM_UNTYPED_SLOTS: [u64; 72]` = 24..28 + 1040..1058 +
  1065..1112 (syscall_abi.rs:1502-1508); `AGENT_MEM_POOL_BYTES` =
  288 MiB (72 x 4 MiB). The 1065..1112 band is fenced below the
  tmpfs band 1130 - surveyed, not colliding.
- Loader: `pools` spans 0..71, `child_base: 512` (loader.rs:2339-
  2345); the 240+ zero/work/authored machinery makes 208's old
  base impossible - the fence argument is real.
- Follow-on holes: `GPA_BULK_BASE = 0x4000_0000` (main.rs:342 -
  above the floored guest RAM so the unmap-retained PD slot can't
  collide); `MAX_GMEM_MAPPINGS = 192` (vm.rs - the floored plan's
  ~121 hpa-disjoint 2 MiB leaves + ~50 small extents; the door
  prints `OutOfMemory(kind)` now).
- Kernel carve is probe-and-stop (space.rs: `allocate(...) else {
  print ".../{carved} slots filled"; break }`) - graceful on a
  small host; the canonical log shows zero carve-stop lines
  (72/72 absorbed).
- `--memory 768` verified in the run record (`memory_mib=768`) and
  the sidecar's RUNNER line. The 768-vs-256 gap is named: pool
  288 + payload/VMM overhead + host headroom - the docs carry it.

### 3. Verbatim tail + before/after delta - mostly true

- Present at positions: `Memory: 222196K/261756K available`
  (L50,180); e820 `[mem 0x100000-0xfffffff] usable` (L11,636);
  `Freeing unused kernel image (initmem) memory: 2636K` (L164,414,
  guest-t 867.456102); `w4 guest halt after exits=31760`
  (L164,430); `grants=512..584` live.
- Absent (verified 0 hits): `deadlocked on memory`, `ept
  violation`, `agent-mem pool carve stopped`, `zero-huge
  gmem_map failed`. Boot reaches ~867 s guest time vs the former
  248 s panic - strictly further, panic gone.
- **BUT** the tail is not what the docs claim - see F-2, and the
  run record doesn't pair with the artifact - F-1.

### 4. Union merge + census literals - verified

- `stage_span { base: 3888, limit: 3970 }` = band 82 = demand
  77 PT_LOAD + 4 stack + DDENV (union-2 re-measure) - code and
  pins agree; the last comment in the chain contradicts both
  (F-5).
- `loader.rs` = 4,874 lines (live recount matches the cells);
  TRACK-U = 576 `| ` rows; central-table users = 107 (live
  recount); lib.rs MODS/ROWS sorted and END decl present.
- `.gitignore` negation for the lane log is a 2-line add,
  convention-consistent.

### 5. CI claims - in scope, honest

- `host.yml` gains `fetch-depth: 0` on the host-suite checkout
  with a justification comment (the lane-range pins diff fixed
  SHA spans in-test; a depth-1 clone can't resolve them - same
  provenance need abi-freeze.yml documents).
- `r_class_rev1`/`r_class2_corr_rev1` SYS_CALL body-sha re-aimed
  to `5a2762cf98eb04bf`, which matches manifest:787 verbatim; the
  abi-freeze amendment rows (w13-guest-oom + w13-guest-oom-2) are
  in `docs/ring0/ABI-FREEZE-1.0.md:595-596`. The drift source is
  the lane's own reflow + OutOfMemory arm - disclosed in commit
  `af897e41c` but not in the lane's record (F-6).

### 6. Scope - disclosed, kernel touches necessary

The work order probes a "zero kernel/src bytes" claim - the lane
makes no such claim; doc + ADR + sidecar each name the kernel/src
and shared/ touches individually (`syscall_abi.rs` slots,
`cap/space.rs` carve, `vm.rs` cap, `vmx.rs` + `syscall/mod.rs`
diagnostic prints). Each is a necessary part of the floor wiring
or the diagnostics that produced the evidence. No scope finding
on the touches themselves - but ~5k lines of rustfmt reflow ride
the same files undisclosed (F-6).

## Findings

### F-W13GO-REV-1 (M) - the canonical evidence chain doesn't close

`kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.cmd.txt`
does not describe the committed artifact:

- `iter1_log_sha256=064752d9...` vs the committed log's real
  sha256 `6ee62d345e381f2d4dbef1cf0c50f58cd193700120a141db4d099
  b200e4c8eff` - a different artifact.
- `iter1_terminal_marker=observed` + `marker_misses=0` +
  `exit_status=0`, but the runner's marker (`tools/run-w3-
  linux-guest-r2.sh:334`: `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT`) has **zero hits** in the committed log - a
  marker-observed run is a different run.
- cmd.txt's run-root is `/tmp/w13-oom-run5` while the lane
  sidecar's RUNNER line records `--run-root /tmp/w13-oom-run6`.
- `timestamp_start` == `timestamp_end` (01:30:51 both) - an
  internally impossible record for a >=300 s stream that emitted
  164,434 lines; the signature of a post-hoc regenerated record.

The committed log itself is real evidence (the needles land), but
the lane's record of WHERE it came from is fabricated or
mis-paired - the exact class this review exists to catch. Correct
state: the committed run record pairs with the committed artifact.

### F-W13GO-REV-2 (m) - "designed HLT-exit stop" mischaracterizes the tail; the USERFAULT tail is undisclosed

- The consumer's HALT arm (`linux_leg.rs:3433-3456`) prints `w4
  guest halt after exits=`, runs `w9_halt_census`, and
  `continue`s - the leg's real stops are `halt_streak >= 48`,
  VCPU_RUN_EXIT_SHUTDOWN, `MAX_CONSUMER_EXITS`, or the runner's
  wall bound. There is **no designed first-HLT stop**; the lane's
  characterization invents one.
- The committed tail is L164,430 `w4 guest halt` -> L164,432
  `[#PF-EMERG] cr2=0x7ffffffeb430 rip=0x410092 ...` -> L164,434
  `[USERFAULT] ring-3 fault, no fault_handler - parking thread 7
  as Faulted` (a user WRITE fault at a stack-proximate address -
  the `w9_halt_census` stack hazard is documented in-file at
  linux_leg.rs:774-777). **Zero** `w9 halt: rip=` census lines
  ever landed; the designed census died mid-flight.
- The sibling rev sidecar (uart16550-rx) names its identical
  `USERFAULT tail` honestly; this lane's docs claim "Zero
  fabricated tail lines" while never naming the tail it shipped.
- What the run proves honestly is still real: the guest reached
  the end of kernel init and HLTed ~600 s past the panic point.
  The record just doesn't say what happened after.

### F-W13GO-REV-3 (m) - the exit-traffic citation is a triple misread

Lane doc L155-156: "The heavy `[HYP] VM-exit reason=0x1e` traffic
(~11k EPT-violation exits at gpa ~= 0x3f8xxxx-0x3fdxxxx)". Wrong
on all three axes: reason `0x1e` is **I/O instruction** (EPT
violation is `0x30`; the lane's own "zero ept violation" claim is
true), the live count is **31,105** not ~11k, and the
qualification field is the **port** (0x3F8 = COM1), not a gpa -
the traffic is the guest's serial-console writes, which is what
the doc intends to say but cannot land on the instrument.

### F-W13GO-REV-4 (n) - record literals drift

- Sidecar + TRACK-U row claim "164,430 lines"; the committed log
  is 164,434 (the wrong figure even equals the halt print's own
  line number - the field was lifted from a line number, not a
  count).
- `r_w13_guest_oom.rs:19` claims "2,386" bounded untyped failures;
  the panic log carries 2,385 (the lane docs say 2,385 correctly).
- ADR:21-22 claims the w13-self-ipi lane directory "is absent on
  `wave1/integration`" - true at the recorded base `00a3772a8`,
  stale at the union base `02672b72b` (it landed) - and calls
  commit `06e1b4f11` a "blob".
- Sidecar EVIDENCE labels the halt print "Terminal:" - the
  runner's terminal marker is `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT`, which never landed.

### F-W13GO-REV-5 (n) - the last stage_span comment contradicts the code

`init/src/loader.rs:2417-2421` (the bottom-most `Re-aim` comment
above the struct) still claims union demand 84 / band 3888..3972 -
the first-merge estimate `0752d69ab`. The union-2 re-measure two
comments above it and the code itself hold demand 82 / band
3970. The comment chain's last word is stale.

### F-W13GO-REV-6 (n) - the rustfmt reflow rides undisclosed

Commit `885c07049` carries ~5k lines of rustfmt/comment-dash
reflow across `kernel/src/cap/space.rs` (2,471 diff lines),
`syscall/mod.rs` (1,276), `vm.rs` (487) around ~20 semantic lines
(the carve fix, two prints, the cap raise). The reflow - not the
semantics - is what drifted the SYS_CALL body sha into the
w13-guest-oom-2 amendment + the `r_class*` re-aims; the CI-fix
commit names it, but the lane doc, sidecar, and pin file never
disclose that most of the kernel/src diff is formatting. A reviewer
checking "what did this lane change in kernel/" has to separate
it by hand.

## What holds up

The substantive fix is sound: root cause evidence-cited and
re-derived; the floor is genuinely end-to-end with no stale
consumer; the before/after delta is real (panic absent, boot
reaches ~867 s); pool/budget/cap arithmetic closes; every union
re-aim checked is live-true; the CI additions are scoped and
justified; the kernel/src + shared/ touches are individually
disclosed and necessary. The defects are all in the record, not
the mechanism - but in this codebase family the record IS the
deliverable, and its evidence chain must close.

## Corrective addendum (corr-w13-guest-oom)

Appended by the corrective lane `corr/w13-guest-oom` (branched
off the review head `3db3eb33f`, fused with
`wave1/integration`). The findings above stand byte-verbatim;
each is closed by a record or documentation fix and re-derived
by the corr pin file
(`kernel/tests/r01a-host/src/r_corr_w13_guest_oom.rs`). Lane
doc: `docs/tracku/W13_GUEST_OOM_CORR.md`. The GUEST_RAM_FLOOR
fix itself was verified sound and is untouched -- this leg is
record/doc honesty plus the tail characterization.

| id | status | closure |
| --- | --- | --- |
| F-W13GO-REV-1 | CLOSED | `kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.cmd.txt` regenerated honestly: `iter1_log_sha256=` now carries the committed log's real sha256 `6ee62d34...`, `iter1_terminal_marker=absent` matches the marker's real 0 hits (with the runner's `marker_misses=1` + `exit_status=1` semantics), `command=` carries `/tmp/w13-oom-run6` matching the lane sidecar, and `timestamp_start`/`timestamp_end` differ. Wall-clock bounds the live session never recorded are declared `-- bound:` annotations, not fabricated -- nothing claims values the artifact cannot back. |
| F-W13GO-REV-2 | CLOSED | The tail is named verbatim in `docs/tracku/W13_GUEST_OOM.md`, `docs/adr/W13_GUEST_OOM.md`, `kernel/logs/solo-integration/w13-guest-oom.cmd.txt` and the TRACK-U row: the `w4 guest halt after exits=` print is the HALT arm's census waypoint (it runs `w9_halt_census` and `continue`s under `halt_streak >= 48` / `VCPU_RUN_EXIT_SHUTDOWN` / `MAX_CONSUMER_EXITS` / wall bounds); the real tail is `[#PF-EMERG]` -> `[USERFAULT] ... parking thread 7 as Faulted` (zero `w9 halt: rip=` census lines; the runner's terminal marker never emitted). "designed HLT-exit stop" purged everywhere. |
| F-W13GO-REV-3 | CLOSED | `docs/tracku/W13_GUEST_OOM.md` names `reason=0x1e` as the I/O instruction exit class -- 31,105 exits recounted live, `qual >> 16` decodes the port: 29,929 COM1 0x3F8..0x3FF, 1,114 PCI-config 0xCF8..0xCFF, 42 RTC 0x70/0x71, 20 tail probes. EPT is reason 0x30. "EPT-violation exits" and the "~11k at gpa 0x3f8xxxx" framing are gone. |
| F-W13GO-REV-4 | CLOSED | Literals healed to the artifact's own counts: 164,434 (real `wc -l`) in the lane sidecar, the TRACK-U `| w13-guest-oom |` row and the lane doc; the lane pin header carries 2,385 `untyped failure` lines; the ADR footnote re-tensed (the w13-self-ipi log directory was absent at the recorded base and landed on `wave1/integration` at the union base `02672b72b`); the sidecar's tail line is labelled "Run tail" not "Terminal:". |
| F-W13GO-REV-5 | CLOSED | `init/src/loader.rs`: the last `// Re-aim` comment above `stage_span: SlotSpan {` re-tensed to the code's own union-2 measure -- demand 82 (77 PT_LOAD + 4 stack + DDENV), band 3888..3970. The stale 84/3972 first-merge estimate is gone. |
| F-W13GO-REV-6 | CLOSED | The ~4.2k-diff-line rustfmt/comment-dash reflow riding commit `885c07049`'s ~20 semantic lines (cap/space.rs 2,471, syscall/mod.rs 1,276, vm.rs 487, vmx.rs 8, shared/src/syscall_abi.rs 32) is disclosed in `docs/tracku/W13_GUEST_OOM.md` (`Kernel-diff shape (disclosure, corr-w13-guest-oom)`) and the lane sidecar. |

Defect pins: all six `defect_*_w13go_rev*` flip green with zero
edits to `kernel/tests/r01a-host/src/r_rev_w13_guest_oom.rs`
and zero edits to the findings above. Sibling drift newly
expected-red at this head, classified in the sidecar and not
chased: the usual rows/LoC literals predating this lane's END
row (`r_rev_w13_guest_oom` ledger-row literals and any
`rows ==`/`loc ==` pins on peer lanes) -- the last-row/last-mod
asserts are covered by the `successor_admits` hatches.
