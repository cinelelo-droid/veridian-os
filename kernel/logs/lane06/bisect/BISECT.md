# LANE 6 — integrated-tip boot bisect (33988f921) and the gate path

Question from the review: does the integrated tip boot, and if not, which merge
drops the ceiling? Method: build one image per effective point, boot every image
with the SAME harness, record the stage ceiling.

**Answer: the tip boots. There is no first-bad commit among the boot-relevant
points. The S14/S15 ceiling was a 300 s run ceiling, not a kernel regression.**

## Method (what is held constant, what varies)

- Images: `tools/build-image-win.sh` from a detached worktree at each commit,
  `--out target/img-<tag>`; feature set `r02b-i1-logical-topology,pci-program,
  iommu-program-confirm`, init `blk-conf-profile`, assistant member on (default).
- Harness: `tools/run-userland-win.sh` from 33988f921 for every image, with one
  backported option: `--stall-window 0` (the tip's runner predates that flag,
  and the harness default — abort after 30 s with no serial byte — cut a
  perfectly healthy boot at 36 s; see `tip-300s.log.stages.txt`, wall 36 s,
  `stalled=True (no serial byte for 30s)`). With `--stall-window 0` every run
  below is bounded only by `--timeout`.
- L1 base predates `tools/build-image-win.sh` (it is L6's script), so for that
  one point the tip's builder was backported for staging only; kernel, init and
  userland are built from 4a8e094ed's own sources and manifest.
- Commands injected on every run: `help;ls;cat hello.txt`.

## Ceiling table (same host, same harness, same options)

| point | commit | ceiling | prompts | wall | kernel sha (16) |
|---|---|---|---|---|---|
| L1 base | 4a8e094ed | **S16** `veridian>` | 4 | 243.7 s | daab0fdf965a377a |
| L7 merge | bece0533d | **S16** `veridian>` | 4 | 295.6 s | e4350f7bdd48af0f |
| L6 merge | 687724561 | (image built, not booted) | — | — | 51b54af28acb5592 |
| L9 merge | 15415a49a | no `kernel/src` or `crates/` change | — | — | — |
| L1 merge | 37266d98d | no `kernel/src` or `crates/` change | — | — | — |
| L5 merge | e639737f9 | no `kernel/src` or `crates/` change | — | — | — |
| **tip** | **33988f921** | **S16** `veridian>` | **4** | **224.4 s** | 51b54af28acb5592 |
| tip, same image, 300 s ceiling | 33988f921 | S15 `irq4 fired` | 0 | 300.1 s (timeout) | 51b54af28acb5592 |

The three "no change" rows are tree diffs, not assumptions:

```
git diff --name-only 687724561 15415a49a | grep -E '^(kernel/src|crates)/'   # empty
git diff --name-only 15415a49a 37266d98d | grep -E '^(kernel/src|crates)/'   # empty
git diff --name-only 37266d98d e639737f9 | grep -E '^(kernel/src|crates)/'   # empty
git diff --name-only 27d59557e 33988f921 | grep -E '^(kernel/src|crates)/'   # L2 only
```

The tip's kernel binary is byte-identical to 687724561's
(`51b54af28acb5592…`); L2 changed userland only.

## Why the tip looked dead at 300 s

`tip-300s.log.stages.txt`: `wall_clock_s=300.1`, `stalled=False (stream kept
moving until exit)`, `stage_ceiling=S15`, 0 prompts. The guest was not wedged —
it was still inside the boot. The same image, same options, 600 s ceiling:

```
wall_clock_s=224.4
ceiling_reached=True (veridian> )
stage_ceiling=S16
```

Command evidence in `tip.600.log` (all four from one boot):

```
[SHELL] cmd=help
[SHELL] ls ns=vfs entries=5
[SHELL] ls ns=tmpfs entries=0
[SHELL] cmd=cat
[SHELL] cat bulk_reads=1 chunked_equiv=1
[SHELL] cat name=hello.txt approx-bytes=56
VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk   (x2: write leg + cat)
```

Wall times on this host span 224.4–295.6 s for a healthy boot (and 41.6–281.5 s
across the six 5x-matrix runs earlier today). Any ceiling under ~300 s produces
false negatives at this variance; the gate's own default is 900 s, which is fine.

## The gate path is what disagrees with the boot

1. **A required marker contains a forbidden token.** The gate requires the S10
   marker and forbids `FAIL` (`tools/check-boot-smoke.sh`, FORBIDDEN_PATTERNS).
   The S10 line is literally `[REG] reply-failure tolerated: FAIL`. Both images
   that reach the prompt print it, so `P0-forbidden` fires on a healthy boot;
   the tip no longer prints that line at all, so S10 is simply missing. Either
   way the verdict is BOOT-FAIL, independent of the prompt.
2. **`spawn denied` is on the forbidden list and every image prints it** —
   the optional assistant spawn fails on all three images, including the two
   that reach the prompt.
3. **No serial file** (the review's second run) is the gate's launch order:
   QEMU starts with `-serial chardev:...,server=on,wait=on`, and the serial
   `FileStream` is created only after the TcpClient connect loop
   (`Invoke-Boot`, ~60 blocking `Connect` attempts). A stalled connect leaves a
   live QEMU with `wait=on` and no log file on disk.
4. The review's 130,051-byte capture corresponds, in this image, to a point
   **mid-loader** (`[TLB] stale-sweep ring full …`), before the console/shell
   stage — the capture ended early, the guest did not.

## Reproduce

```bash
# images (per point)
git worktree add --detach ../n6-bisect <commit>
cd ../n6-bisect && tools/build-image-win.sh --out target/img-<tag>   # .lck-build held

# boot (one at a time; the runner takes .lck-qemu itself)
tools/run-userland-win.sh --skip-build --out target/img-<tag> \
    --log target/bisect-logs/<tag>.log --timeout 600 --stall-window 0 \
    --commands "help;ls;cat hello.txt"
```

## Caveats, stated plainly

- 687724561 was built but not booted in this table; its kernel is byte-identical
  to the tip's, and its two neighbours (4a8e094ed, bece0533d) both reach S16.
- L7's boot is 295.6 s, the slowest of the three, so the L7 merge is the closest
  to the 300 s edge — timing, not the capability carve.
- The gate's exact stop rule for its 130 KB run was not reproduced here; the
  four mechanisms above are what is observed, and (1) and (2) alone force
  BOOT-FAIL on a booting image.
