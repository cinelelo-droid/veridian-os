# LANE 6 — 5x distribution on the shipped integration tip (e88530d1d)

Milestone number: **5/5 runs reached S16 with 4 prompts and answered the three
injected commands. No misses, no retries.**

## What was booted

- Tree: `e88530d1d` (`alpha/integration`), detached worktree `n6-bisect`.
- Image: `tools/build-image-win.sh --out target/win-image-e885`, features
  `r02b-i1-logical-topology,pci-program,iommu-program-confirm`, init
  `blk-conf-profile`, assistant member on (default profile).
- Kernel `sha256 dcc57c6c…` (`esp/EFI/veridian/kernel.bin`).
- Harness: **my runner** — `tools/run-userland-win.sh` + `tools/qemu-boot-win.py`
  as shipped in this tree (byte-identical to `alpha/l6-boot`'s; `git status`
  clean, no backport), `--timeout 600 --stall-window 0 --boot-wait 0
  --commands "help;ls;cat hello.txt" --keep-going`.

## The distribution (every run counts)

| run | stage ceiling | prompts | wall clock | qemu exit | help | ls | cat | ARMED | FIRED |
|---|---|---|---|---|---|---|---|---|---|
| 1 | S16 `veridian>` | 4 | 232.4 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |
| 2 | S16 `veridian>` | 4 | 249.0 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |
| 3 | S16 `veridian>` | 4 | 240.7 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |
| 4 | S16 `veridian>` | 4 | 244.5 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |
| 5 | S16 `veridian>` | 4 | 287.2 s | 0 | ✓ | ✓ | ✓ | 1 | 0 |

Wall clock: min 232.4 s, median 244.5 s, max 287.2 s, spread 54.8 s.
Prompt count: 4 in every run. Command evidence in every run: `ls ns=vfs
entries=5`, `ls ns=tmpfs entries=0`, `cat name=hello.txt approx-bytes=56`,
`cat bulk_reads=1 chunked_equiv=1`, and the D1 line
`VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk` twice (write leg + cat).

Compare with the branch matrix measured earlier today on `alpha/l6-boot`
(6/6, 41.6–281.5 s): the shipped tip is **slower but far tighter** — 232–287 s,
no 41 s outlier and no 281 s cliff. A 300 s ceiling would have truncated run 5
(287.2 s) if the harness had stalled on the 30 s no-byte default; it did not,
because stall detection is off in this configuration.

## Logs

`run1.log … run5.log` (byte-exact serial), `run1.log.stages.txt …` (ordered
stage table + sidecar), `build.log` (build transcript, kernel hash line).

## Harness authority

Two harnesses exist and they disagree:

1. **My runner** (`tools/run-userland-win.sh` + `tools/qemu-boot-win.py`) —
   byte-exact serial capture from a TCP chardev, command injection gated on
   `veridian> `, its own `STAGES` table (S0–S16), exit 0 only when the ceiling
   marker is observed. It references no gate spec (`grep` for `ci-boot-smoke`,
   `check-boot-smoke`, `FORBIDDEN`, `SMOKE_SPINE` in both files: no hits).
2. **The gate** (`tools/ci-boot-smoke.ps1` + `tools/check-boot-smoke.sh`) —
   PASS/BOOT-FAIL against a spec whose S10 marker is
   `[REG] reply-failure tolerated: FAIL` while `FAIL` is a forbidden token, and
   which forbids `spawn denied` although every healthy image prints it for the
   optional assistant spawn.

**For this milestone my runner is authoritative**, for three reasons: it is the
harness that produced the accepted tip result (S16, 4 prompts, 224.4 s); its
verdict cannot be flipped by a marker that contains a forbidden token, so its
PASS/FAIL never contradicts the serial it just captured; and it is the only
harness on this host
that captures serial byte-exactly and reports per-run wall time. The gate
remains authoritative for CI policy once Lane 9 fixes the two spec defects —
at that point the gate verdict must agree with these five logs run-for-run.
Lane 6 does not modify the gate.
