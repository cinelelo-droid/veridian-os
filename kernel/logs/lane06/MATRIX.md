# Lane 6 — 5× repeat of run9's build: every run counted

Build: default features
(`r02b-i1-logical-topology,pci-program,iommu-program-confirm`, init
`blk-conf-profile`), F-L6-CLOCK v2, **no** `sched-clock-probe`, `uart-claim-mirror`
off. `kernel.bin sha256 = 2a04fcf51b5f85c6400814d079b6ec150252c54abc01307db4073d31c1d1dd06`.

This is run9's code. run9 itself was built from the same source two commits
earlier and its binary has a different symbol hash
(`4095da08…`) only because rustc folds the crate source hash into symbol names
and a doc comment moved: no code difference.

Runner: `tools/run-userland-win.sh --skip-build --repeats 5 --timeout 330
--stall-window 0 --keep-going --commands "help;ls;cat hello.txt"`, i.e. every
run gets the full 330 s budget — a run that has not reached the ceiling by then
counts as a miss, not a retry. All five ran; none were discarded.

| Run | Ceiling | Wall clock | `veridian> ` | IPC ARMED | IPC FIRED | Exit |
|---|---|---|---|---|---|---|
| run1 | **S16** | 41.6 s | 4 | 2 | 0 | 0 |
| run2 | **S16** | 83.4 s | 4 | 2 | 0 | 0 |
| run3 | **S16** | 113.9 s | 4 | 2 | 0 | 0 |
| run4 | **S16** | 61.5 s | 4 | 2 | 0 | 0 |
| run5 | **S16** | 281.5 s | 4 | 2 | 0 | 0 |

Logs: `matrix/run.run{1..5}.log` (+ `.stages.txt`, `.cmd.txt`, `.qmp.txt`),
launcher transcript `matrix/matrix.log`, `MATRIX_EXIT=0`.

## Distribution

* **Ceiling: 5/5 S16.** Together with run9 that is **6/6** on the v2 fix,
  against **0/6** on the pre-fix binary (round-1 runs 1–4, run5, run6) with the
  same feature set and the same runner.
* **Prompt census: 4 prompts in every run** — the initial prompt plus one per
  injected command, so `help`, `ls` and `cat hello.txt` were answered every
  time.
* **Wall clock spread 41.6–281.5 s is host contention, not behaviour:** the run
  with the highest wall time (run5, 281.5 s) has the same ceiling, same prompt
  count and same counters as the fastest (run1, 41.6 s). Nine lanes share
  12 vCPU; TCG single-vCPU boots are sensitive to that. No run needed more than
  the 330 s budget.
* **No retries, no discards.** `--keep-going` was on so a non-zero exit would
  not have stopped the loop; none occurred.

## ARMED vs FIRED, reported separately

`IPC_TIMEOUT_ARMED = 2` and `IPC_TIMEOUT_FIRED = 0` in **all five runs**, and
`FIRED = 0` in run9 as well. The two arms are the boot's reply-wait deadlines;
neither lapses because the boot never needs the lapse: every reply the shell and
vfs wait for arrives normally (`[SHELL] rc: no file`, `[SHELL] prompt up`,
`[VFS] serving` all print without a timeout verdict).

Plain statement, as the review asked: **the `IPC_TIMEOUT` lapse path is real and
still unreached, but it is off the boot's critical path.** It is exercised by
its own unit/self-test paths, not by this boot; no further lane-6 capacity
should go into it.

One caveat recorded on purpose: the `shell_rc_clean` counter added to the
analyzer is unreliable — run1 prints `[SHELL] rc: no file` but not the
`rc_lines=0 rc_err=0` summary, and run4 prints the summary truncated
(`[SHELL] rc_lines=`), because kernel `SYS_PRINT` output interleaves inside the
console domain's writes (the documented n-U-2 shape). The prompt census is the
signal; the rc summary is not.
