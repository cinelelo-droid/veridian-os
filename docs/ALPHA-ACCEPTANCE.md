# Alpha acceptance checklist

**Provenance, read this first.** No file in this repository defines the
milestone's ten criteria. This lane searched the worktree, the main clone,
`.claude/`, `docs/`, `kernel/docs/`, `kernel/logs/**` and every root `*.md`;
the only numbered "criterion" text in-tree is an unrelated boot-matrix item
(`kernel/logs/r02bi3ar2/matrix/step13-boot-matrix.md:50`). **The ten criteria
below are therefore a reconstruction** from the milestone's own artifacts
(`docs/QUICKSTART.md`, `TRACK-U-NATIVE-USERLAND.md`, `docs/ring0/*`,
`manifest/userland.toml`, `kernel/logs/*`), not an authoritative list. If the
architect's list differs, the evidence cells stand and only the criterion
column moves.

Classes are the agreed vocabulary and nothing else: **IMPLEMENTED** (code
exists, never executed), **BUILT** (compiles in the image configuration),
**TESTED** (host suite passes), **BOOTED** (observed in a serial capture),
**INTERACTIVELY-VALIDATED** (a human typed it), **UNVERIFIED** (no evidence I
can point to). A row earns the strongest class for which this lane holds a
log or a run. Single-run versus repeated is stated per row.

> **Snapshot** branch `alpha/l2-vfs` @ `494a0632c`; captures dated 2026-12-03/04;
> integrator-reported merges `5a8ed5fcd`, `33988f921`, `a54c6df4f` (not visible
> from this worktree — the remote is unreachable, so they are reported, not seen).

Evidence cells name the strongest artifact this lane holds. `UNVERIFIED` means
I could not open a log for it, not that it is believed broken.

| # | Criterion (provisional) | Class | Evidence: path · commit · run | Reproduce | Runs |
|---|---|---|---|---|---|
| 1 | Kernel boots to a userland shell prompt under QEMU/TCG | **BOOTED** | `target/lane2/boot/serial-l2e.log` (7 × `veridian> `, `[SHELL] prompt up`, `[SHELL] parked`); image content `494a0632c`/`d108bc191`; run: lane-2 `l2e` | Linux only: `tools/run-userland-tcg.sh --log … --esp …` (see probe 3) | `l2e` at this tip; `l2c`/`l2` earlier images (7 prompts, 6 cmds); `l2b` 11 prompts / 10 cmds |
| 2 | Capability model: no ambient authority, INV-SYM provider symmetry | **UNVERIFIED** | Suite exists: `kernel/tests/r01a-host/src/virtio_tests/handoff.rs:96` (S6 pins), wired in `.github/workflows/host.yml` `host-suite` | `tools/check-all.sh` on Linux/CI | not run here — the suite needs `std::os::unix`; no CI run observed |
| 3 | IPC: call/reply + reply-bound cap delivery across domains | **BOOTED** | `serial-l2e.log`: `[VFS] blk door resolved slot=0x10`, `[D3] HELLO deposit slot=…`, `[registry] op=OP_LOOKUP` ×11, `op=OP_REGISTER` ×4; host pins in `crates/vfs-server-core` (`00d2ed14b`) | `tools/check-all.sh` (host half) + probe 3 (live half) | host: repeated; live: 4 captures |
| 4 | Device model: virtio-blk over emulated IOMMU, DMA via broker grants | **BOOTED** | `serial-l2e.log`: `[IOMMU][VT-d] haw=48 flags=0x01`, `[VBLK] VBLK_DDENV_CORROBORATED`, `[DMA] SYS_DMA_DOMAIN_CREATE: id=1`, `[VFS] blk provider endpoint ok` | probe 3 | 4 captures |
| 5 | Storage/VFS: navigation + read/write round-trip in native userland | **BOOTED** | `serial-l2e.log`: `ls ns=vfs entries=4`, `ls ns=tmpfs entries=0`, `cat name=hello.txt approx-bytes=56`, `wrote 8 bytes to tmp:hello.tmp`, `cat name=tmp:hello.tmp approx-bytes=8`, `cat: err not-found`; 58 host cases in `fcdb3dd43`/`f4e7a43a3`/`0fb6fd696`/`00d2ed14b` | `tools/check-all.sh` + probe 3 | host: repeated; live: 4 captures |
| 6 | Service registry: declare, register, resolve by name | **BOOTED** | `serial-l2e.log`: `[SPAWN] registered as pm`, 4 × `OP_REGISTER`, 11 × `OP_LOOKUP`; two `[registry] Returning error status! … UNKNOWN` replies are present and **not classified by this lane** | probe 3 | 4 captures |
| 7 | Console/shell session answers a command script end-to-end | **BOOTED**, not INTERACTIVELY-VALIDATED | `serial-l2e.log`: `[SHELL] cmd=ls/cat/write/cat/cat/quit`, `6/6 commands injected`; scripted bytes, never a human | probe 3 | single run at this tip (`l2e`); 3 sibling captures on earlier images |
| 8 | Repeated-boot / soak stability (5 of 5) | **UNVERIFIED** | none in this worktree. Lane 6's 5/5 distribution is **not observable from here** — no commit, run id or log I can open; borrowing it would be exactly what this document forbids | — | 0 of the required 5 |
| 9 | AI pillar: `assistant` served through the registry | **UNVERIFIED** (staged, refused at spawn) | `serial-l2e.log:2205` `[loader] memory grant provisioning failed; spawn denied` → `serial-l2e.log:2220` `[init] domain 'assistant.elf' spawn refused` | probe 3 and read the `[loader]` line above each spawn | 4 of 4 captures refused (`l2`, `l2b`, `l2c`, `l2e`) |
| 10 | Engineering discipline: ABI freeze guard, one host gate, reproducible artifacts | **TESTED** (freeze guard: UNVERIFIED locally) | `tools/check-all.sh` → `RESULT: PASS`, 1195+24+22+12+63+15 = 1331 cases, `manifest-features` ok (`d108bc191`, `494a0632c`); D1 image sha256 `f2be37a4…99149`; `python3 tools/manifest.py check` → 21 members. `tools/check-abi-freeze.sh` exists and CI runs it; not run by this lane | probes 1 and 2 | gate: repeated today; freeze guard: 0 |

## Notes that make this checklist less flattering, on purpose

* **Assistant does not run.** All four captures in this worktree (`l2`, `l2b`, `l2c`, `l2e`) refuse
  `assistant.elf` after `[loader] memory grant provisioning failed`. Any
  claim that the AI pillar is served end-to-end is false for this image.
* **`[TLB] stale-sweep ring full: dropping armed sweep`** appears 1580 times
  in the `l2e` capture. Not classified here; it is the loudest warning in the
  boot and belongs in the milestone's known-red list until someone owns it.
* **Row 2 is UNVERIFIED, not TESTED**, because this host cannot build the
  r01a-host suite; the CI job that runs it has not reported in this worktree.
* **Rows 7 and 8 are the repetition criteria.** Row 7 has one run at the
  current tip; row 8 has none that this lane can open.
* Boot evidence is a **lane-local capture**, not a repo-allocated run id: the
  tracked runner needs `mkfifo`, which native Windows QEMU cannot open, so
  `l2e` was produced by an untracked socket harness (`target/lane2/qemu_com1.py`)
  against the same ESP the tracked runner builds.

## Post-alpha amendments (ruled, deliberately not done)

* The duplicated length-word bound (`d3_wire_len_ok`) stays duplicated in
  `crates/tmpfs-core` and `crates/vfs-server-core`, each derived from the same
  frozen constants and pinned by `the_length_bound_refuses_the_sentinel_set`.
  **Not promoted into `shared/src/d3_contract.rs`** — that is a freeze-watched
  ABI amendment and the architect ruled it post-alpha.
* The `virtio-blk` `HELLO`/`NEXT`/`CLOSE` stream state stays in the binary.
  Declined for the same window: least defect-dense code, live service path,
  already pinned transitively by the READ tests.

## What a reviewer can run today, on this host

1. `tools/check-all.sh` — 1331 host cases across six crates plus the
   per-member compile gate; prints one `RESULT:` line. **Does not prove:**
   anything boots, any IPC crosses a domain, or any device works. It also
   skips the `r01a-host` invariants on Windows (needs `std::os::unix`).
2. `tools/check-manifest-features.sh --offline` — every manifest member,
   kernel, `init` and the UEFI bootloader compile in the configuration the
   image build uses. **Does not prove:** the image links, boots, or that the
   runtime behaviour of anything is correct.
3. `python3 tools/build_d1_disk.py /tmp/d1.img` — the deterministic D1 image
   and its sha256 (`f2be37a4…99149` for the fixture set used above).
   **Does not prove:** the image is mounted, read, or served; only that the
   fixture is byte-identical to what the tests and boots consumed.

There is **no** command in this tree that a reviewer on this host can run to
produce a boot, a VFS operation, or a registry exchange. Those rows rest on
captures (`target/lane2/boot/serial-*.log`) and can only be reproduced on a
POSIX host or in CI.
