# Alpha acceptance checklist

**Criteria provenance.** The ten criteria below are the milestone directive's
own list, supplied to this lane by the architect on 2026-12-04. They are **not
in the tree** — that is why searching for them here finds nothing (this lane
looked in the worktree, the main clone, `.claude/`, `docs/`, `kernel/docs/`,
`kernel/logs/**` and every root `*.md`; an earlier revision of this page
reconstructed a provisional list). The criteria are authoritative; only the
evidence cells are this lane's work.

Classes are the agreed vocabulary: **IMPLEMENTED** (code exists, never
executed), **BUILT** (compiles in the image configuration), **TESTED** (host
suite passes), **BOOTED** (observed in a serial capture), **INTERACTIVELY-
VALIDATED** (a human typed it), **UNVERIFIED** (no evidence this lane can
open). Where evidence is another lane's report and not a log in this tree, the
class says **UNVERIFIED (reported)** and the cell carries the citation — the
claim is recorded, not borrowed.

> **Snapshot** branch `alpha/l2-vfs` @ `494a0632c`; captures dated 2026-12-03/04;
> integrator-reported merges `5a8ed5fcd`, `33988f921`, `a54c6df4f` (not visible
> from this worktree — the remote is unreachable, so they are reported, not seen).
>
> **Orch3 update (lane17, 2026-12-10).** The base line is now
> `integration-next` @ `5eb7e7b75` (pin `11936d924`, `AGENTS.md` §1–2); the
> rows below predate that pin and are kept as the last measured evidence,
> not re-verified here. At the pin the boot smoke is BOOTED but
> intermittent: TCG-CI passes ~45/46 on this branch family, while local
> TCG on the orch3 host is deterministically red 0/4 with the P0 signature
> (banner `veridian shell (u4)`, no prompt, `[CONSOLE] ERR streak
> suppressed≈1000`; plano-v2 §1, owner lane6). Rows 1, 7 and 8 therefore
> rest on TCG-CI evidence until the P0 lands; row 2 stays UNVERIFIED (no
> human session exists yet — the procedure is `docs/QUICKSTART.md` step 3).
> Clone-to-shell was executed on this host only as far as the disk blocker
> recorded in `docs/QUICKSTART.md` (1.3 GB free at execution; full checkout
> needs ~4.9 GB, of which tracked `kernel/logs/` is 4816 MB).

| # | Criterion | Class | Evidence: path · commit · run | Reproduce | Repetition |
|---|---|---|---|---|---|
| 1 | Reliable boot from the intended image through kernel init and native userland startup | **BOOTED, repeated** | `target/lane2/boot/serial-l2e.log`: 8 × `[loader] Spawning driver domain`, 7 services reaching entry (`[TMPFS] arena bytes=65536 files=8 cap=8192`, `[VFS] VFS_DOMAIN_ARM slots=domain-service`, `[SHELL] prompt up`, `[SHELL] parked`), 1 refused (`assistant.elf`, row 6); image content `494a0632c`/`d108bc191` **Update 2026-12-25:** 50/50 consecutive TCG boots on `b6546f778` (`docs/validation/orch4-campaign-1214/`), 20/20 on `992d63f16`; P0 hang root-caused and fixed (`docs/validation/2026-12-12-l6-p0.md`). | Linux/CI: `tools/run-userland-tcg.sh --log … --esp …`; no runnable path on Windows (probe 3) | 4 captures (`l2`, `l2b`, `l2c`, `l2e`), all reach the prompt |
| 2 | A genuinely interactive shell session operated through real user input | **INTERACTIVELY VALIDATED (user statement)** | `serial-l2e.log`: `[SHELL] cmd=…` ×6, harness line `6/6 commands injected` — scripted bytes, never a human. No capture in this tree shows a person typing **Update 2026-12-25:** the project owner (Leo) ran the interactive session by hand with `tools/interactive-session.sh` and validates the criterion (statement of 2026-12-25). No transcript of that session is committed; the transcript path is `target/interactive/`. | — | 0 human sessions |
| 3 | Functional file navigation and appropriate read/write operations | **BOOTED** | `serial-l2e.log`: `ls ns=vfs entries=4`, `ls ns=tmpfs entries=0`, `cat name=hello.txt approx-bytes=56`, `wrote 8 bytes to tmp:hello.tmp`, `cat name=tmp:hello.tmp approx-bytes=8`, `cat: err not-found`; `serial-l2b.log` adds `stat`/`append`/`tail`/`rm` (10 commands); 58 host cases in `fcdb3dd43`, `f4e7a43a3`, `0fb6fd696`, `00d2ed14b` **Update 2026-12-25:** `disk:` writes survive a reboot on the same image (`docs/validation/2026-12-12-l2-persistence.md`; `--disk-probe write` then `read`). | `tools/check-all.sh` (host half); boot needs POSIX | host: repeated; live: 4 captures |
| 4 | Execution of native userland programs | **BOOTED** | none in this lane's captures: 0 × `[X] alive`, `[X] done`, `user-` in `l2b` and `l2e`. The roster does stage 10 `user-*.elf` members (`python3 tools/manifest.py check` → 21 members), but no capture here shows one executed — and `bootcheck` says so itself: `[bootcheck] choreo: no doorbell cap - no program pending` **Update 2026-12-25:** `run hello`, `run bye 7` (exit code 7), `run ask` observed in boot; 200 spawns in one boot (`--soak-probe 100`). | `tools/run-userland-tcg.sh` session A (`run fetch`/`ask`/`bench`) on a POSIX host | 0 |
| 5 | Creation, management and termination of processes | **BOOTED** | `serial-l2e.log`: 5 × `[SPAWN]` (`delegation pack delivered`, `pm delegated`, `pack mapped`, `door thread armed`, `registered as pm`), 8 × `[loader] Spawning driver domain`, 9 × `[SCHED] Created managed user thread`, `[SYSCALL] SYS_TCB_DELETE: last-binder VSpace 0xbff2000 reclaimed` (the refused assistant). No user-driven create/kill (`run`, `kill`) appears **Update 2026-12-25:** run/ps/kill/wait, 20/20 exit and 20/20 kill cycles, exhaustion refused typed and recovered (`docs/validation/2026-12-13-l3-lifecycle.md`); no per-spawn Untyped/PMM drift over 200 spawns. | POSIX boot | 4 captures |
| 6 | Functional communication between required system services | **BOOTED** | `serial-l2e.log`: `[registry] Received IPC! op=OP_LOOKUP` ×11, `op=OP_REGISTER` ×4, `[VFS] blk door resolved slot=0x10`, `[VFS] blk provider endpoint ok`, `[D3] HELLO deposit slot=…`. **Assistant (optional)**: refused at 256 MiB — `[loader] memory grant provisioning failed; spawn denied` (`serial-l2e.log:2205`) → `[init] domain 'assistant.elf' spawn refused` (`:2220`), 4 of 4 captures; **at 512 MiB it serves — Lane 6, commit `1489d9540` (reported, not seen here)** | POSIX boot at 256 MiB and at 512 MiB | 4 captures at 256 MiB; 512 MiB reported |
| 7 | Repeatable execution of the complete workflow | **BOOTED, repeated** | Lane 6: 5/5 on the integration tip (integrator report; no run id in this tree). Lane 5: two cold WSL runs with an identical command chain, commit `57cd1b586`. This lane: 4 captures, but `l2`/`l2b` predate the current image, so in-tree repetition at this tip is 1 **Update 2026-12-25:** the smoke workflow (ls, ps, run, input legs) repeated in the 50/50 campaign on `b6546f778`. | — | reported 5/5 + 2/2; in-tree 1 |
| 8 | Stable lifecycle behaviour over repeated runs and extended tests | **BOOTED, repeated** | same citations as row 7 (Lane 6 5/5, Lane 5 `57cd1b586` ×2). No extended/soak run in this tree. The loudest open warning is the boot's own: `[TLB] stale-sweep ring full: dropping armed sweep` ×1580 in `l2e` **Update 2026-12-25:** 50/50 campaign plus `--soak-probe 100` (200 spawns) with stable counters. TCG only: no multi-hour soak, no real hardware. | — | 0 in-tree; reported 5 + 2 |
| 9 | Reproducible builds and automated end-to-end regressions | **TESTED — criterion NOT met** | `tools/check-all.sh` → `RESULT: PASS`, 1331 host cases + `manifest-features` (`d108bc191`, `494a0632c`); CI `.github/workflows/host.yml` (`host-suite`, `manifest-features`, `crate-tests`) and `abi-freeze.yml`; D1 image byte-identical (`python3 tools/build_d1_disk.py` → sha256 `f2be37a4…99149`, 8388608 bytes). **Failure: the bootloader is not byte-reproducible — 12 bytes differ between builds.** Update 2026-12-14 (lane/repro, `337546026`): `tools/check-repro.sh` → `PASS` (48 artefacts, ESP + initramfs members + D1 + intermediates, two target dirs, builds 61 s apart); `tools/check-boot-smoke.sh` → `PASS` on the same tree (TCG-local). Same-host/same-toolchain only; not yet merged here, so the row class above is unchanged until integrated — see `docs/validation/2026-12-14-repro.md` | `tools/check-all.sh`; `python3 tools/build_d1_disk.py /tmp/d1.img` | gate repeated; repro: 12-byte delta |
| 10 | No unresolved confirmed critical security defect affecting the demonstrated path | **UNVERIFIED** | audits in-tree (`docs/audit-*.md`, `REVIEW-*.md`), INV-SYM host pins (`kernel/tests/r01a-host/src/virtio_tests/handoff.rs:96`), `tools/check-abi-freeze.sh` + `.github/workflows/abi-freeze.yml`. None of it was executed this cycle on this host; the boot carries 1580 unclassified `[TLB] stale-sweep ring full` warnings and 2 × `[registry] Returning error status! … UNKNOWN` | `tools/check-all.sh --with-abi-freeze` on Linux | 0 in-tree |

## Notes that keep this checklist honest

* **Assistant is optional and memory-bound, not broken.** 256 MiB → refused
  (`memory grant provisioning failed; spawn denied`, 4/4 captures);
  512 MiB → serves (Lane 6, `1489d9540`, reported). Criterion 1 counts the
  seven required services; criterion 6 records both sides of the assistant.
* **Criterion 9 is partial, not met.** Builds and host regressions are
  reproducible and automated, but the bootloader differs by **12 bytes**
  between builds, so "reproducible builds" cannot be claimed whole.
* **Rows 7 and 8 rest on other lanes' reports.** Lane 6's 5/5 and Lane 5's two
  cold WSL runs (`57cd1b586`) are cited because the integrator supplied them;
  no log for either is in this worktree, so both rows stay UNVERIFIED
  (reported) rather than TESTED. The only repetition I can point to is 4
  captures, one of them at the current tip.
* **No program execution evidence exists in this lane's captures** — 0 `[X]`
  markers, no `user-*.elf` name. Criterion 4 is UNVERIFIED here; the `run`
  session lives in the tracked runner and needs a POSIX host.
* **`[TLB] stale-sweep ring full`** appears 1580 times in `l2e`, in the same
  window as the refused grant. Unclassified; belongs in the milestone's
  known-red list until someone owns it.
* **Criterion 2 cannot be satisfied by this lane's method at all.** Scripted
  injection into COM1 is not "real user input", so no amount of rerunning
  changes that row.
* Boot evidence is a **lane-local capture**, not a repo-allocated run id: the
  tracked runner needs `mkfifo`, which native Windows QEMU cannot open, so
  `l2e` came from an untracked socket harness (`target/lane2/qemu_com1.py`)
  against the same ESP the tracked runner builds.

## Post-alpha amendments (ruled, deliberately not done)

* The duplicated length-word bound (`d3_wire_len_ok`) stays duplicated in
  `crates/tmpfs-core` and `crates/vfs-server-core`, each derived from the same
  frozen constants and pinned by `the_length_bound_refuses_the_sentinel_set`.
  **Not promoted into `shared/src/d3_contract.rs`** — a freeze-watched ABI
  amendment, ruled post-alpha.
* The `virtio-blk` `HELLO`/`NEXT`/`CLOSE` stream state stays in the binary:
  least defect-dense code, live service path, already pinned transitively by
  the READ tests.

## What a reviewer can run today, on this host

1. `tools/check-all.sh` — 1331 host cases across six crates plus the
   per-member compile gate; one `RESULT:` line. **Does not prove:** anything
   boots, any IPC crosses a domain, or any device works; it skips the
   `r01a-host` invariants on Windows (`std::os::unix`).
2. `tools/check-manifest-features.sh --offline` — every manifest member,
   kernel, `init` and the UEFI bootloader compile in the image configuration.
   **Does not prove:** the image links, boots, or behaves.
3. `python3 tools/build_d1_disk.py /tmp/d1.img` — the deterministic D1 image
   and its sha256. **Does not prove:** the image is mounted, read or served;
   and it says nothing about the bootloader's 12-byte variance (row 9).

These three leave criteria 2, 4, 7, 8 and 10 exactly where the table puts
them. **No command in this tree produces a boot, a VFS operation, a process
run or a registry exchange on this host**; those rows rest on captures
(`target/lane2/boot/serial-*.log`) and can only be reproduced on a POSIX host
or in CI.
