# L10 campaign runbook — continuous boot campaigns (orch3)

Lane: L10 Campanhas (`orch3/lane10-campaign`). L10 runs campaigns and
records rates/signatures; it does not change runtime code. The campaign
and slot scripts are owned by L9 (`tools/boot-campaign.sh`,
`tools/with-qemu-slot.sh`, plano v1 §6) and were used read-only.

## Status at first push (2026-12-10)

BLOCKED on host disk. Full worktree checkout from `origin/integration-next`
(`5eb7e7b75055fd71a5abf2e8cb93f2a86705855b`) failed with
`fatal: cannot create directory ... Sem espaço livre no dispositivo`
at ~60% of files. `df -h /` then showed 80G total, 2.0–2.3G free (98%).
Per plano-v2 §0.6 and the lane brief: below 8G free stop builds and
boots; below 5G stop everything and report. So no build or boot was run
in this round. The `orch3/lane10-campaign` branch was created with
`git worktree add --no-checkout` (empty tree, negligible disk) so the
lane exists and this runbook can be pushed as launch proof. Nothing
else was committed from that empty tree.

Passo 0 reference (same host, earlier SHA, for comparison only):
campaign `e6112a403525459a352d7de602d2b7b5f6d6da65`, N=3, slot 3,
0 pass / 3 boot-fail, all `banner-no-prompt+busy-streak`
(`target-boot/campaigns/e6112a403525-20261210-093348/campaign-summary.txt`).
That is the known P0 signature: banner `veridian shell (u4)`, no
`veridian>` prompt, `[CONSOLE] ERR streak suppressed=N`.

## Preconditions (check before every campaign)

1. Disk: `df -h /` — at least 8G free before builds/boots; stop and
   report below 5G. One full worktree checkout used ~4.9G observed on
   sibling lane worktrees; the build adds more under the group target.
2. Environment for every cargo invocation:
   `CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-boot`,
   `CARGO_BUILD_JOBS=3`. At most 3 cargo builds host-wide; expect
   cargo lock waits on the shared group target.
3. QEMU only through the slot wrapper, this lane's slot 3:
   `tools/with-qemu-slot.sh 3 ...` (plano v1 §3.5, slot 3 =
   boot/campaigns). `boot-campaign.sh` already wraps every boot in
   slot 3 (`--slot 3` default) and passes a per-run `RUN_ROOT`.
4. Tools live on `origin/orch3/lane9-ci` (`c946f3a4b...`, script commit
   `bbf9ffb1e`), not yet on `integration-next` tip `5eb7e7b75`. Run the
   campaign from a tree that contains them (lane9 branch/tree) while
   the ESP/artifacts are labelled with the campaign SHA; in `--esp`
   mode the tool records both the campaign SHA label and actual HEAD
   and requires the three provenance artifacts in `CARGO_TARGET_DIR`
   (bootloader `.efi`, kernel, init).

## Procedure

Build the ESP once on the target SHA (boot 1 of a build-mode campaign
does this with `--keep`), then reuse it:

```sh
export CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-boot
export CARGO_BUILD_JOBS=3
df -h /
# baseline campaign on the integration-next tip, N=3, timeout 180:
tools/boot-campaign.sh --sha 5eb7e7b75055fd71a5abf2e8cb93f2a86705855b \
  -n 3 --timeout 180 --slot 3
# subsequent campaigns on the same ESP (no rebuild):
tools/boot-campaign.sh --sha <sha> -n 3 --timeout 180 --slot 3 \
  --esp <esp-dir-from-build-boot>
```

Each campaign writes
`<CARGO_TARGET_DIR>/campaigns/<sha12>-<stamp>/` with
`campaign-summary.txt`, `results.tsv`, and per-run
`runs/run-NNN/{smoke.txt,serial.log,boot-smoke.cmd.txt,signature.txt}`.
Boots run sequentially by design (the P0 hang is load-sensitive; one
variable at a time — `boot-campaign.sh` header).

When L9/L15 checks land the KVM accel for the smoke, label evidence
explicitly: `TCG-local`, `KVM-local`, or `TCG-CI` (plano-v2 §2). A
local TCG red with the P0 signature (`banner-no-prompt+busy-streak`)
does not block while the P0 is open; any other signature blocks and
is reported with its `signature.txt` detail.

## Classification (from `boot-campaign.sh` header and `classify()`)

| Signature | Meaning |
|---|---|
| pass | smoke exit 0: banner, prompt, probes all observed |
| banner-no-prompt+busy-streak | known P0: banner, no prompt, busy streak |
| banner-no-prompt | banner, no prompt, no streak line |
| panic-or-fatal | `PANIC`/`FATAL` on the serial wire |
| harness-fail | smoke exit 3/4: tooling/env, not a guest verdict |
| other | see the run's `signature.txt` |

Campaign exit: 0 all pass; 2 completed with failures; 3 harness abort
before evidence.

## Queue

1. Baseline on `integration-next` tip: N=3, timeout 180, classified
   (this round; blocked on disk — see Status above).
2. After each architect merge batch: N=3 at the new tip, same command.
3. Candidate branches the architect/L18 validator indicates: N=3 each.
4. Second half of campaign 6.3 (L6 owns the first half): 100 TCG boots
   + 20 KVM boots total across L6+L10, target 0 failures after the P0
   fix; until the fix lands, record rate + signatures only.
