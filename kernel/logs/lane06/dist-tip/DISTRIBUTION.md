# LANE 6 — 5x distribution on the shipped tip, two tips side by side

Criterion 8 ("repeatable execution over repeated runs"): two independent
integration tips, same runner, same options, same injected commands, five boots
each. **The outcome agrees run-for-run: 10/10 boots reached S16 with 4 prompts
and answered every command. Wall-clock time does not agree, because the host
load does not.**

## Method (identical for both tables)

- Harness: my runner, as shipped in the tree under test
  (`tools/run-userland-win.sh` + `tools/qemu-boot-win.py`; no backport, no local
  edit — `git status` clean at both commits).
- Options: `--timeout 600 --stall-window 0 --boot-wait 0 --keep-going
  --commands "help;ls;cat hello.txt"`, one image built per tip, booted five times.
- Image: `tools/build-image-win.sh`, features
  `r02b-i1-logical-topology,pci-program,iommu-program-confirm`, init
  `blk-conf-profile`, assistant member on (default profile).

## Table A — tip e88530d1d, kernel `dcc57c6c…`

| run | ceiling | prompts | wall | exit | help | ls | cat | ARMED | FIRED |
|---|---|---|---|---|---|---|---|---|---|
| 1 | S16 `veridian>` | 4 | 232.4 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |
| 2 | S16 | 4 | 249.0 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |
| 3 | S16 | 4 | 240.7 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |
| 4 | S16 | 4 | 244.5 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |
| 5 | S16 | 4 | 287.2 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |

min 232.4 · median 244.5 · max 287.2 · spread 54.8 s

## Table B — tip a87a1028a, kernel `2767221d…`

| run | ceiling | prompts | wall | exit | help | ls | cat | ARMED | FIRED |
|---|---|---|---|---|---|---|---|---|---|
| 1 | S16 `veridian>` | 4 | 88.3 s | 0 | ✓ | ✓ | ✓ | 2 | 0 |
| 2 | S16 | 4 | 317.9 s | 0 | ✓ | ✓ | ✓ | 2 | 0 |
| 3 | S16 | 4 | 235.9 s | 0 | ✓ | ✓ | ✓ | 2 | 0 |
| 4 | S16 | 4 | 178.4 s | 0 | ✓ | ✓ | ✓ | 2 | 0 |
| 5 | S16 | 4 | 118.9 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |

min 88.3 · median 178.4 · max 317.9 · spread 229.6 s

## What agrees and what does not

**Agrees (the criterion):** 10/10 boots reached `veridian> `, 4 prompts each,
`qemu_exit=0` each, and in every run `ls ns=vfs entries=5`,
`ls ns=tmpfs entries=0`, `cat name=hello.txt approx-bytes=56`,
`cat bulk_reads=1 chunked_equiv=1` and the D1 line
`VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk` (twice: write leg + cat).
`IPC_TIMEOUT_FIRED = 0` in all ten. No run needed a retry; no run was discarded.

**Does not agree: wall clock.** Table B spans 88.3–317.9 s on one image — a
3.6x spread with identical inputs — while Table A sat at 232–287 s. The
difference is host contention (other lanes booting concurrently), not the tips:
Table B's own run 1 (88.3 s) is faster than anything in Table A, and its run 2
(317.9 s) is slower. Wall-clock on this shared host is therefore reported as an
observation bound, never as a per-tip performance claim.

**A minor difference, stated rather than smoothed:** `IPC_TIMEOUT_ARMED` is 1 in
Table A and 2,2,2,2,1 in Table B, with `FIRED = 0` throughout. The arming count
moved with the capability-path merges; the deadline never lapsed, so it remains
off the critical path, as reported earlier.

## Verdict

The merges between e88530d1d and a87a1028a (`cap/space.rs`, `reserved_window.rs`,
`wiring.rs`, `kernel/src/main.rs`) **did not perturb the boot outcome**: same
ceiling, same prompt count, same command evidence, zero misses, zero retries.
Criterion 8 is supported by ten boots across two tips, with the caveat that the
host, not the image, sets the observed wall-clock range.

## Logs

`kernel/logs/lane06/dist-tip/run1..5.log` (+ `.stages.txt`) — Table A.
`kernel/logs/lane06/dist-a87/run1..5.log` (+ `.stages.txt`) — Table B.
`build.log` in each directory carries the build transcript and kernel hash.
