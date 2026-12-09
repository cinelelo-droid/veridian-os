# Orchestration dashboard — 2026-12-09 (Chief Architect session)

## Pinned integration state

- Integration branch: `solo-integration` (origin/HEAD; canonical baseline per
  AGENTS.md BASE-01 and docs/branches/status-2026-11-18.md).
- Pinned starting SHA: `4531a4be9` (Merge orch/lane7-irqlife). Local equals
  `origin/solo-integration` at pin time.
- `wave1/integration` and `wave1-integration` both point at `c1c46da60`
  (frozen Wave-1 ledger line, 2026-10-12). Diverged from solo: merge-base
  `e34950b1f`; wave1 has 5092 commits solo lacks, solo has 86 wave1 lacks.
  Not the integration target; do not merge it wholesale.
- `integration/native-alpha` at `be9d07cb6` (Hark F-10 line) and
  `alpha/integration` at `a87a1028a` (alpha lanes incl. vfs-server-core,
  tmpfs-core, tools/check-all.sh, run-userland-tcg.sh) are reference lines.
  Their boot evidence does not transfer to solo-integration.
- Baseline gate evidence (architect, this host, 2026-12-09):
  `RUST_MIN_STACK=67108864 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`
  from /tmp exits 0 on `4531a4be9` (PASS; doctest tail observed).

## Environment facts (measured, not assumed)

- Host: 12 vCPU, 15 GiB RAM total (3.8 GiB used at start), load ~0.7-1.9.
  This exceeds the nominal 8 vCPU / 16 GiB sandbox spec on CPU.
- Disk: 80 G total, 5.7 G free (93% used). `/home/leonardo/wt` holds 56 prior
  worktrees (28 G). New lanes reuse existing worktrees; no fresh clones.
- QEMU: `qemu-system-x86_64` not installed; apt candidate 8.2.2 exists but
  `sudo` requires a password interactively. `/dev/kvm` exists (root:kvm).
  Boot validation is therefore BLOCKED on this host until QEMU is installed
  by the user or via an approved escalation. Host gates remain runnable.
- Shell sandbox (bwrap) is broken on this host; all lane bash calls must use
  `sandbox_permissions=require_escalated`.
- Devin CLI present at ~/.local/bin/devin. Lane concurrency is provided by
  native subagents in this session.

## Lane map (wave orch2, base 4531a4be9)

| Lane | Worktree | Branch | Task |
|---|---|---|---|
| 1 Shell/UX | /home/leonardo/wt/lane1w5 | orch2/lane1-shell | Review lane1-filecmds/lane1-lineedit pending commits; rebase-ready; interactive-input robustness, host-tested |
| 2 VFS | /home/leonardo/wt/lane2w7 | orch2/lane2-vfs | Review lane2-rewind/multi/d1robust; D1 walk/write-refusal host matrix |
| 3 Proc/IPC | /home/leonardo/wt/lane3w9 | orch2/lane3-proc | Review lane3-sweepnotif/rewait/spawnval/registry; spawn-exit lifecycle host matrix |
| 4 Linux boot | /home/leonardo/wt/lane4w4 | orch2/lane4-linuxboot | Solo guest-control blocker inventory to /init; host coverage; KVM validation marked BLOCKED (no QEMU) |
| 5 Bridge | /home/leonardo/wt/lane5w6 | orch2/lane5-bridge | Review vbdecide/vbframe/vbver/vbcontract; VB contract host tests |
| 6 Boot/QEMU | /home/leonardo/wt/lane6w8 | orch2/lane6-boot | TCG boot-path prep on solo + PTE-audit follow-through; QEMU install blocker documented |
| 7 Security fix | /home/leonardo/wt/lane7w9 | orch2/lane7-sec | Review lane7-sysarg/remote; F-GC-2 remote-disarm host state machine |
| 8 Sec verify | /home/leonardo/wt/lane8w3 | orch2/lane8-verify | Independent verification of L7 pending work + F-IRQ-11/F-GC-2 disposition on solo |
| 9 CI/E2E | /home/leonardo/wt/lane9w10 | orch2/lane9-ci | Full host-gate matrix on pinned SHA; gate scripts inventory; reproducible-image assessment |

Resource rules for all lanes: `CARGO_BUILD_JOBS<=4` (default 3),
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared, lock-serialized),
no QEMU runs, no pushes, commits only on the lane branch.

## Review queue at launch (unmerged orch commits vs solo-integration)

lane1-filecmds(1) lane1-lineedit(1) lane2-rewind(2) lane2-multi(1)
lane2-d1robust(1) lane3-registry(1) lane3-rewait(1) lane3-spawnval(1)
lane3-sweepnotif(1) lane5-vbcontract(1) lane5-vbver(1) lane5-vbframe(1)
lane5-vbdecide(1) lane7-remote(1) lane7-sysarg(1) lane9-adhoc(2, partly
cherry-picked as 5c84aa81c) lane9-console(1) lane9-iomem(1) lane9-repro(1)
lane9-scratch(1). Architect reviews diffs + gates before any merge.

## Wave-2 (orch2) outcomes — integrated 2026-12-09

New integration tip: `1dbbb0dff` (on top of pinned `4531a4be9` + dashboard
`e99faceaa`). Merged APPROVED, in order: lane8-verify `ec61ec5e2` (doc),
lane6-boot `ead539543` (runbook + PTE pins), lane4-linuxboot `7434df9c5`
(B1-B10 inventory + vocab tests), lane3-proc `d63e66a37` (registry
restart-safety, exit re-wait, spawn admission, sweep of met deaths; one
lib.rs union conflict resolved keeping all registrations), lane5-bridge
`1dbbb0dff` (VB1 contract union S1/S2/S4/S5/S6 + decision core).

Architect gate on integrated tip (independent runs): r01a-host full suite
1207 passed / 0 failed / 19 ignored + 19 doctests; check-abi-freeze PASS;
check-cspace-slots PASS; check-inv-sym-parity PASS; shared check PASS;
bare-metal checks PASS (kernel 446 pre-existing warnings, init 11).
TESTED only — nothing here is BOOTED; QEMU still absent.

Lanes 1/2/7/9 were blocked by pre-existing dirty worktrees (no lane edits
made). Architect preserved that work on its own branches: lane1-tokenize
`5265f872f` (shell_tokenize.rs), lane2-path `9b6271d2f` (staged resolve
work), lane7-irqlock `beed3cce3` (IRQ-lock masking draft + tests),
lane9-esp-repro `1affb6a8c` (build-esp.sh). All four worktrees clean after.

Lane 8 verdicts carried into wave 3: sysarg APPROVE; remote
REQUEST-CHANGES (doc-only: absent decision-doc citation, vector 254 vs
real preemption IPI 250); F-IRQ-11 HEALED; F-GC-2 local HEALED / remote
OPEN (protocol-only, no IPI wiring; SMP KVM gate blocked without QEMU).

Resources at merge time (measured): 12 vCPU host, 15 GiB RAM total,
3.9 GiB used / 11 GiB available, load <2. Disk is the binding constraint:
4.9 G free (94% used). Per-agent attribution unavailable (shared cargo
target); lanes serialize through the cargo lock on the shared target dir.

## Wave-3 (orch3) outcomes — integrated 2026-12-09

New integration tip: `0e637e19d`. All nine lanes merged APPROVED, zero
conflicts: lane9-ci `b1c038409` (gate matrix + reproducible D1 builder),
lane6-boot2 `3dd13efe4` (first-boot harness + serial marker parser),
lane8-verify2 `5bd23ff7c` (wave-2 verification + sysarg pins),
lane5-bridge2 `1d26ffc4f` (VB1 S2 constants verbatim), lane4-linuxboot2
`b5dc867a6` (B9 InitReached marker unified single-source), lane1-shell
`e058254b6` (ls/cat + line editing + CSI high-byte fix; tokenizer draft
REJECTED with reasons, preserved on orch/lane1-tokenize), lane2-vfs
`ef8fb9464` (resolve engine; sequential rewind/multi/d1robust landing;
documented semantics change: absolute `..` now clamps at root instead of
rejecting — escape still impossible, two legacy tests updated), lane3-proc2
`d14ad2698` (guarded abandoned-waiter sweep wired into the sole
thread-delete funnel; closes Lane 8 wave-2 REQUEST-CHANGES item 3),
lane7-sec `0e637e19d` (sysarg matrix APPROVE-landed; F-GC-2 remote
protocol with vector-250 correction, 254 reserved-unwired, remote leg
still OPEN by design; BOUND_INTERRUPTS irqsave adapted to all 3
thread-context sites incl. abi.rs release holder).

Architect gates on integrated tip (independent): r01a-host 1310 passed /
0 failed / 19 ignored + 19 doctests (exactly baseline 1207 + 103 lane
tests); check-abi-freeze PASS; check-cspace-slots PASS; inv-sym PASS;
kernel build links; init check PASS; veridian-vfs-core 1213 passed;
lane6 fixtures 16 python + 5 shell PASS, harness reports BLOCKED without
QEMU; build-image.sh double-build byte-identical, sha256 matches pin
`e4af856c...` (8 MiB, verified by architect, temp images removed).
TESTED only. Honest residuals: guest ls/cat still hits explicit
VFS-unavailable notice (no VFS server task in boot yet); LineEditor not
yet wired into guest reader; spawn admission still has no production
caller (Lane 8 item 4, wave-4 lane 3); virtio-blk-driver host tests
structurally blocked (E0152 bin-only); microtensor-kv-cache has zero
tests (recorded, not a pass).

Resources (measured at wave-3 integration): RAM 3.8 GiB used / 11 GiB
available of 15 GiB — NORMAL. Disk is now CRITICAL-adjacent: 4.3 G free
(95% used, was 5.7 G at session start; shared cargo target + 56 worktrees
grow ~0.5 G/wave). Lanes must not build images >100 MB or add target
dirs. User action advised soon: prune stale worktree targets or free
space before QEMU install (~0.5-1 G) becomes impossible.

## Wave-4 (orch4) outcomes — integrated 2026-12-09

New integration tip: `bb6b1e65d`. All nine lanes merged APPROVED (one
resolve.rs test-union conflict resolved keeping both suites; one
integrator fix `bb6b1e65d` aligning Lane 8's escape test to Lane 2's
ControlInPath -48 resolve mapping — cross-lane semantic collision caught
by the integrated gate, 1 test). Highlights: lane1-shell2 LineEditor wired
into guest shell reader behind exact legacy fallback; lane2-vfs2
open_bytes sends resolved path + additive ControlInPath (-48);
lane3-proc3 spawn admission wired fail-closed at BOTH production doors
(loader before allocation, component consumer with CSpace/VSpace
rollback; arg-block checks honestly remain validate_request-only —
residual gaps documented in spawn.rs); lane4-linuxboot3 B1 payload
selection single-sourced (both-env-or-defaults, caps enforced at build,
previously-failing no-env build now works); lane5-bridge3 VB1 S5 ops +
BYE reasons verbatim, magic-number nit fixed; lane6-boot3 derived backend
labels (UNKNOWN fail-closed) replacing hardcoded WSL2-KVM; lane7-sec2
remote-disarm ACK/timeout/supersede protocol (host-only, vector 250,
remote leg still OPEN); lane8-verify3 wave-3 APPROVE x3 with pins;
lane9-ci2 gate matrix + ESP builder completed (payload-pinned).

Architect gates on integrated tip (independent): r01a-host 1357 passed /
0 failed / 19 ignored + 19 doctests (1310 + 47 lane tests); abi-freeze,
slots, inv-sym PASS; kernel build links (exit 0); init check exit 0;
veridian-vfs-core 1226 passed (after integrator test alignment);
lane6 fixtures 12 shell + 16 python PASS; ESP build-esp.sh --check-pin
twice-byte-identical sha256 `7c8f6dc0...` pin=match (architect-staged
payloads, temp artifacts removed); D1 pin unchanged from wave-3.
TESTED only — still nothing BOOTED (QEMU absent).

Disk incident + reclaim (architect, this wave): free space fell
4.3 G -> 228 M (100%) during wave-4 shared-target builds, then recovered
to 7.2 G by removing ONLY regenerable stale caches
(`/home/leonardo/wt/*/target`, 7.0 G, 56 old worktrees; no source,
worktree, or branch touched; shared target 6.3 G retained). Now 6.8 G
free (92%). RAM 3.9 GiB used / 11 GiB available — NORMAL. Remaining user
actions unchanged: interactive `sudo apt install qemu-system-x86 ovmf`
plus further headroom for boot images (~15-30 MB each) before any BOOTED
evidence is possible.

## Wave-5 (orch5) outcomes — integrated 2026-12-09

New integration tip: `54c1376cd`. All nine lanes merged APPROVED, zero
conflicts. Highlights: lane1-shell3 VFS boot wiring completed to an
explicit seam (init/src/vfs_boot.rs: endpoint retyped for real, boot
prints NOT-started/fallback honestly; blockers B1 heap/dep, B2 guest IPC
transport, B3 shell visibility, B4 shell lifetime documented; guest
ls/cat still unavailable by design, never faked); lane2-vfs3 D1
write-refusal completeness proven (tests only, no defect found);
lane3-proc4 SYS_TCB_CREATE cap-only admission fail-closed single-arm
(+17 lines, zero slots on refusal); lane4-linuxboot4 strict newc
initramfs validation requiring regular-file /init (repo payload passes,
gzip/truncated/missing-/init refused typed); lane5-bridge4 S5 op
validators fail-closed in vb_decide (codec still ADR-deferred, pinned
absent); lane6-boot4 last hardcoded backend label derived + harness
--dry-run; lane7-sec3 copy_to_user_in_vspace validate-then-copy
all-or-nothing (torn RecvOutput prefix bug class closed, documented
pass-to-pass TOCTOU residual under caller THREADS lock); lane8-verify4
wave-4 APPROVE x3 + pins (P3 nit: clear-screen writes 6 of 7 bytes,
left for Lane 1); lane9-ci3 gate matrix + disk hygiene (deleted only
regenerable cargo incremental caches, target 7.1G -> 1.5G, free space
6.8G -> 12G; no cargo clean -p, deps preserved).

Architect gates on integrated tip (independent): r01a-host 1419 passed /
0 failed / 19 ignored + 19 doctests (1357 + 62 lane tests); abi-freeze,
slot, inv-sym PASS; kernel build exit 0; init check exit 0;
veridian-vfs-core 1230 passed; lane6 fixtures 16 shell + 16 python PASS.
TESTED only — still nothing BOOTED (QEMU absent; install still needs
user password). Disk 12G free (86% used), RAM 4.1 GiB used / 11 GiB
available — NORMAL.

## Wave-6 (orch6) outcomes — integrated 2026-12-09

New integration tip: `9923f06fb` (incl. integrator pin fixes). All nine
lanes merged APPROVED, zero merge conflicts; integrated gate caught 2
stale Lane 8 source pins (wave-5 usercopy shape, VfsError sweep scope),
fixed by integrator preserving intent: stored-plan pin now asserts
build+revalidate before writes and verbatim execution; VfsError sweep is
production-only (test-module matches with panic arms are not silent
folds). Highlights: lane1-shell4 clears VFS blocker B1 — init links
veridian-vfs-core, heap initialized once (static .bss 2 MiB window,
architect ACCEPTED deviation from frame-backed agent parity: init owns
its vspace, .bss already RW-mapped, zero caps consumed; ELF 301176 B,
.bss 2097272 B, >10x headroom over measured 198440 B construction),
VfsServer constructs+configures for real then drops (transport B2 still
seam; guest ls/cat notice unchanged, honest); lane3-proc5
SYS_TCB_CONFIGURE entry-window admission wired fail-closed via
read-only inspect_page walk under teardown guard (TOCTOU remap residual
documented); lane7-sec4 stored-plan usercopy (bounded 8-chunk plan,
execution never translates; capacity reuses BufferOverrun by design);
lane4-linuxboot5 bzImage header parity (protocol/code32/alignment);
lane5-bridge5 alpha inventory closed (negotiate_features ported, 5
codec items deferred pinned by name); lane6-boot5 run-phase4 ESP
migrated to build-esp.sh (payload digests identical); lane2-vfs4 D1
persistence equivalence (tests only); lane8-verify5 wave-5 APPROVE x3;
lane9-ci4 matrix on 9ee3371b7 + both pins re-verified fresh.

Architect gates on integrated tip (independent): r01a-host 1451 passed /
0 failed / 19 ignored + 19 doctests (1419 + 32); abi-freeze, slots,
inv-sym PASS; kernel build exit 0; init LINK exit 0 with new dep
(release ELF 301176 B, matches lane evidence); veridian-vfs-core 1234
passed; lane6 fixtures 16 harness + 10 phase4-esp + 16 python PASS.
TESTED only — still nothing BOOTED (QEMU absent). Disk 8.3G free after
gate builds (90% used), RAM 3.9 GiB used / 11 GiB available — NORMAL,
disk watch continues.

## Wave 7 integrated (all 9 lanes APPROVED, merged + pin fix `0054a665f`)

Base `7635120f6`; tip after lanes +pin fix `0054a665f`. Lane 1
`orch2/lane1-shell5` VFS wire_codec pure framing core (487 lines, 9
tests; NOT connected to any transport/syscall; GUEST flags stay
false); lane 2 `orch2/lane2-vfs5` D1 constructor mutation matrix
(tests only, no defect found); lane 3 `orch2/lane3-proc6` CONFIGURE
pre-commit re-walk narrows walk-to-commit TOCTOU (residual between
re-walk and funnel commit remains, scheduler-owner); lane 4
`orch2/lane4-linuxboot6` build.rs reuses shared
`BzImageHeader::parse`, duplicate subset checks deleted (negative
build gates exit 101 observed); lane 5 `orch2/lane5-bridge6`
`negotiate_hello` atomic composition (version refusal dominates);
lane 6 `orch2/lane6-boot6` run-qemu initramfs tar migrated to
build-esp.sh (fixture 17 pass); lane 7 `orch2/lane7-sec5`
`UserCopyError::PlanOverflow` distinct variant + exact lock-guarantee
doc; lane 8 `orch2/lane8-verify6` wave-6 APPROVE x3, 6 pins; lane 9
`orch2/lane9-ci5` matrix on base.

Architect gates on integrated tip (independent): r01a-host 1471
passed / 0 failed / 19 ignored + 19 doctests; abi-freeze, slots,
inv-sym PASS; kernel build exit 0; init LINK exit 0 (ELF 301176 B);
veridian-vfs-core 1246 passed; lane6 fixtures 16 + 17 + 16 PASS; D1
pin fresh `e4af856c...5f4a` 8388608 B. TESTED only — still nothing
BOOTED (QEMU absent; user `sudo apt install qemu-system-x86 ovmf`
pending). Disk 7.0G free (91%), watch continues.

## Wave 8 integrated (all 9 lanes APPROVED, merged + pin fix `1393f8dd3`)

Base `560f9bec9`; tip after lanes +pin fix `1393f8dd3`. Lane 1
`orch2/lane1-shell6` host-side WireLoopbackTransport composing
wire_codec end-to-end (2577 lines, 7 tests; data plane + codec-native
Rename frame-kind remain v1 limits; guest flags stay false); lane 2
`orch2/lane2-vfs6` IPC client malformed-reply matrix (tests only, 30
new; plain-path leniencies pinned, decision deferred to wave 9);
lane 3 `orch2/lane3-proc7` CONFIGURE funnel-level re-walk closes the
arm-to-funnel window (shared `spawn::walk_levels_unchanged`; last
micro-window needs the edit-lock accessor, designed); lane 4
`orch2/lane4-linuxboot7` bzImage payload range validation +
kernel_alignment fail-closed entry gate (B3 parse side closed;
negative build gates exit 101); lane 5 `orch2/lane5-bridge7` pure
VB1 HELLO session state machine (no codec); lane 6
`orch2/lane6-boot7` run-iommu-kvm tar migrated (fixture 21 pass, 4
bare sites remain); lane 7 `orch2/lane7-sec6` usercopy residual
exact-window doc + pin (sound edit-lock design deferred with audit
conditions); lane 8 `orch2/lane8-verify7` wave-7 APPROVE x4, 8 pins;
lane 9 `orch2/lane9-ci6` matrix on base (ESP pin + forced init
relink gaps closed).

Architect gates on integrated tip (independent): r01a-host 1501
passed / 0 failed / 19 ignored + 19 doctests; abi-freeze, slots,
inv-sym PASS; kernel build exit 0; init LINK exit 0 (ELF 301176 B);
veridian-vfs-core 1285 passed; lane6 fixtures 16 + 21 + 16 PASS; D1
pin fresh `e4af856c...5f4a` 8388608 B. TESTED only — still nothing
BOOTED (QEMU absent; user `sudo apt install qemu-system-x86 ovmf`
pending). Disk 16G free (80%) after cache reclaim; watch continues.

## Wave 9 integrated (all 9 lanes APPROVED/fallback, merged + integration fixes `5e149669c`)

Base `d605ef963`; tip after lanes +fixes `5e149669c`. Lane 1
`orch2/lane1-shell7` wire data plane: chunked trailers with
per-chunk + total FNV-1a checksums, mutation refused before dispatch
(host loopback only); lane 2 `orch2/lane2-vfs7` plain-ops validate
parity in client (integration-scoped: readdir name semantics stay
with the walker, preserving the BadName parking contract); lane 3
`orch2/lane3-proc8` edit-lock AB-BA audit STOP — docs+pins only,
CONFIGURE micro-window stays open pending B1 fix; lane 4
`orch2/lane4-linuxboot8` kernel_alignment honored by GPA relocation
(fail-closed only past guest RAM end); lane 5 `orch2/lane5-bridge8`
VB1 Ready-state dispatch skeleton (14 ops x 3 states matrix);
lane 6 `orch2/lane6-boot8` run-r02b-ilc-kvm tar migrated (fixture
25 pass, 3 bare sites remain); lane 7 `orch2/lane7-sec7` edit-lock
ordering audit: BLOCKED verdict, THREAD->EDIT inverts vs the
EDIT->THREADS stale sweep, unblock conditions (a)/(b)/(c) recorded;
lane 8 `orch2/lane8-verify8` wave-8 APPROVE x4, 13 pins; lane 9
`orch2/lane9-ci7` matrix on base (foreign-residue first attempts
recorded honestly, reconciled by single cleans).

Architect gates on integrated tip (independent): r01a-host 1531
passed / 0 failed / 19 ignored + 19 doctests; abi-freeze, slots,
inv-sym PASS; kernel build exit 0; init LINK exit 0 (ELF 301176 B);
veridian-vfs-core 1291 passed; lane6 fixtures 16 + 25 + 16 PASS; D1
pin fresh `e4af856c...5f4a` 8388608 B. TESTED only — still nothing
BOOTED (QEMU absent; user `sudo apt install qemu-system-x86 ovmf`
pending). Disk 14G free (83%), watch continues.

## Wave 10 integrated (all 9 lanes APPROVED, merged + pin fix `9af82df72`)

Base `feece76d7`; tip after lanes +pin fix `9af82df72`. Lane 1
`orch2/lane1-shell8` codec-native second-path frame-kind (VFS5);
v1 bytes pinned golden-identical, extension trailer deleted; lane 2
`orch2/lane2-vfs8` server reply-validate parity (18 success sites +
checked error headers; D1 block observe error zeroed); lane 3
`orch2/lane3-proc9` B1 fix (a) LANDED: crate-private
`with_page_table_edit_locked` accessor + funnel order
admission->EDIT->THREADS closes the CONFIGURE funnel-editor window;
lane 4 `orch2/lane4-linuxboot9` boot-params population
(ramdisk/cmdline_size/init_size, protocol-gated fail-closed); lane 5
`orch2/lane5-bridge9` BYE-ack ordering (AwaitingByeAck) +
attach/export/tag sub-state flags; lane 6 `orch2/lane6-boot9`
run-r02bi3a-kvm tar migrated (fixture 29 pass, 2 bare sites remain);
lane 7 `orch2/lane7-sec8` microtensor-kv-cache FIRST test suite
(0->78 tests) + 4 production fixes (3 overflow panics, 1 fork
wrong-token corruption); lane 8 `orch2/lane8-verify9` wave-9
APPROVE x4, 12 pins; lane 9 `orch2/lane9-ci8` matrix on base.

Architect gates on integrated tip (independent): r01a-host 1556
passed / 0 failed / 19 ignored + 19 doctests; abi-freeze, slots,
inv-sym PASS; kernel build exit 0; init LINK exit 0 (ELF 301176 B);
veridian-vfs-core 1311 passed; kv-cache 78 passed; lane6 fixtures
16 + 29 + 16 PASS; D1 pin fresh `e4af856c...5f4a` 8388608 B. TESTED
only — still nothing BOOTED (QEMU absent; user `sudo apt install
qemu-system-x86 ovmf` pending). Disk 13G free (84%), watch continues.

## Wave 11 integrated (all 9 lanes APPROVED/fallback, merged clean, no pin fixes needed)

Base `57765c2ca`; tip after lanes `aed6c2015`. Lane 1
`orch2/lane1-shell9` full-stack host D1 scenario (client->wire->
server->image, persistence reopen, hostile-corruption refusal) +
fs_mock readdir-hole production fix; lane 2 `orch2/lane2-vfs9`
cross-layer validate-clean invariant sweeps (tests only, no defect);
lane 3 `orch2/lane3-proc10` door-form arg-block checks 1-4 landed
behind existing request shape; production carriage is ABI-blocked
(design + residual pin, ABI row decision deferred); lane 4
`orch2/lane4-linuxboot10` initramfs GPA relocation past the kernel
span (typed refusal only past RAM end); lane 5
`orch2/lane5-bridge10` VB1 FUNC correlation pairing (bounded
8-slot table, unknown/duplicate/full typed refusals); lane 6
`orch2/lane6-boot10` run-r02bi3af-kvm tar migrated (fixture 33
pass, ONE bare site remains); lane 7 `orch2/lane7-sec9` usercopy
EDIT-lock hold landed at both copy sites (B1 fix (a) complete on
both deferred windows; all-or-nothing + PlanOverflow preserved);
lane 8 `orch2/lane8-verify10` wave-10 APPROVE x4, 12 pins; lane 9
`orch2/lane9-ci9` matrix on base, all first-attempt green.

Architect gates on integrated tip (independent): r01a-host 1586
passed / 0 failed / 19 ignored + 19 doctests; abi-freeze, slots,
inv-sym PASS; kernel build exit 0; init LINK exit 0 (ELF 301176 B);
veridian-vfs-core 1318 passed; lane6 fixtures 16 + 33 + 16 PASS; D1
pin fresh `e4af856c...5f4a` 8388608 B. TESTED only — still nothing
BOOTED (QEMU absent; user `sudo apt install qemu-system-x86 ovmf`
pending). Disk 16G free (80%) after incremental prune.

## Wave 12 integrated (all 9 lanes APPROVED/fallback, merged + pin fix `d12e1acd5`)

Base `4315da3a5`; tip after lanes +pin fix `d12e1acd5`. Lane 1
`orch2/lane1-shell10` literal VfsServer-over-D1BlockDriver
composition (seed+flush-back at registration seam; inherited mock
limits documented: 6 files, 256B/file); lane 2
`orch2/lane2-vfs10` CREATE|EXCL AlreadyExists semantics
(refuse-before-truncate, D1 ReadOnly precedence pinned); lane 3
`orch2/lane3-proc11` argv carriage LANDED via CONFIGURE R9/R12
extension (zero-pair legacy exact, len gate -> copy-in -> door-form
-> TCB store; START consumption remains the documented gap;
libveridian wrapper fixed to syscall7 0/0, init ELF now 305384 B);
lane 4 `orch2/lane4-linuxboot11` build caps aligned to the
relocated RAM-fit bound via one shared composed expression
(both-direction gap closed); lane 5 `orch2/lane5-bridge11`
PING/PONG liveness pairing (tag+nonce, FUNC-mirror precedence);
lane 6 `orch2/lane6-boot11` LAST bare-tar site migrated (fixture
37 pass, ZERO bare-tar sites remain in tools/run-*.sh); lane 7
`orch2/lane7-sec10` active-space copy audit: hold DEFERRED
whole-entry (fastpath THREADS->EDIT inversion + validator serial
print), 3 pins + unblock conditions; lane 8
`orch2/lane8-verify11` wave-11 APPROVE x4, 12 pins; lane 9
`orch2/lane9-ci10` matrix on base, all first-attempt green.

Architect gates on integrated tip (independent): r01a-host 1607
passed / 0 failed / 19 ignored + 19 doctests; abi-freeze, slots,
inv-sym PASS; kernel build exit 0; init LINK exit 0 (ELF 305384 B);
veridian-vfs-core 1328 passed; lane6 fixtures 16 + 37 + 16 PASS; D1
pin fresh `e4af856c...5f4a` 8388608 B. TESTED only — still nothing
BOOTED (QEMU absent; user `sudo apt install qemu-system-x86 ovmf`
pending). Disk 13G free (85%), watch continues.

## Wave 13 (base cb3f1bc83) — integrated, tip 1f86c4a10

All 9 lanes APPROVED (L4 APPROVED-fallback STOP; L8 verification
with one REQUEST-CHANGES closed by integrator fix). Lane 1
`orch2/lane1-shell11` START arg-block consumption: stored-plan
copy below stack top under EDIT-before-THREAD, RDI/RSI/RSP frame
rewrite, exactly-once; lane 2 `orch2/lane2-vfs11` mock cap
256B->4096 coherent bound (file sizes 300/1000/4096 round-trip +
reopen E2E); lane 3 `orch2/lane3-proc12` `copy_from_user_in_vspace`
peer + CONFIGURE arg migration to EDIT-held stored-plan; lane 4
`orch2/lane4-linuxboot12` payload cmdline accessor + selection
helper, STOP branch (repo payload carries no cmdline bytes; fixed
fallback operative, behavior unchanged); lane 5
`orch2/lane5-bridge12` attach/export ordering (BadState) +
detach-clears-only-attached; lane 6 `orch2/lane6-boot12`
post-migration image sweep (create-disk.ps1 pinned deferred) +
8 advisory boot-step serial markers; lane 7 `orch2/lane7-sec11`
validator serial print REMOVED + 6 active-copy sites EDIT-wrapped
(arch fastpath stays OPEN by design); lane 8
`orch2/lane8-verify12` wave-12 verify APPROVE x3 + argv
REQUEST-CHANGES (init runtime R12 unspecified) — closed by
integrator fix: `init/src/runtime.rs` CONFIGURE now syscall7
0/0; lane 9 `orch2/lane9-ci11` full matrix on base, first-attempt
green. Integrator pin fixes: EDIT counts 9 (mod.rs) / 2
(scheduler), CONFIGURE-arm scoping, D1 oversize 4097, ordering
anchor to in-vspace copy.

Architect gates on integrated tip (independent): r01a-host 1640
passed / 0 failed / 19 ignored + 19 doctests (one stale-binary
16-failure run cleared by rerun, sanctioned phenomenon);
veridian-vfs-core 1332 passed; abi-freeze/slots/inv-sym PASS;
kernel build exit 0 (ELF fresh); init LINK exit 0 (ELF 336104 B,
grew from 305384); lane6 fixtures 16 + 42 + 23 PASS; D1 pin fresh
`e4af856c...5f4a` 8388608 B. TESTED only — still nothing BOOTED
(QEMU absent). Disk 11G free (87%), watch continues.

## Wave 14 (base e197965ca) — integrated, tip 47b095204

First launch died on all 9 lanes (missing sandbox-escalation
instruction in lane briefing; no work done, trees clean);
relaunched with the fix, all lanes delivered. Lane 1
`orch2/lane1-shell12` init argv producer: runtime
`tcb_configure_with_args` + loader virtio-blk caller carrying
static `virtio-blk\0` (first real CONFIGURE->START producer);
lane 2 `orch2/lane2-vfs12` 4096 cap-boundary matrix at
fs_mock/driver/wire layers + stale doc-table fix, no production
defect found; lane 3 `orch2/lane3-proc13` delivery lifecycle
pins (zero-pair clear, copy-then-clear, Suspended, refuse-START)
+ doc tightening; lane 4 `orch2/lane4-linuxboot13` guest RSDP
at BIOS window 0xE0000 (rev2, checksums valid, typed placement
refusal; RSDT/XSDT deliberately zero — no tables fabricated);
lane 5 `orch2/lane5-bridge13` FUNC_REQ-before-ATTACH_ACK gate
(`attach_acknowledged` set only by AttachAck; FuncResp ungated
by contract design); lane 6 `orch2/lane6-boot13` 5 advisory
CONFIGURE/START failure markers (vocabulary 13); lane 7
`orch2/lane7-sec12` arch-fastpath EDIT audit: (b) EDIT-at-copy
provably deadlocks, (a) EDIT-after-:327 blocked on serials under
EDIT + closure-only accessor API — audit+plan+pins, fastpath
stays OPEN; lane 8 `orch2/lane8-verify13` wave-13 verification
7x APPROVE, 21 pins; lane 9 `orch2/lane9-ci12` matrix on base
(first r01a attempt 1639/1 cleared by sanctioned clean; init
growth 305384->336104 section-attributed inconclusively).
Integrator pin fixes: FuncReq ack prefixes in lane8_wave11,
lane8_wave13 substate literals/tally/split attach arms, loader
legacy count.

Architect gates on integrated tip (independent): r01a-host 1677
passed / 0 failed / 19 ignored + 19 doctests; veridian-vfs-core
1335 passed; abi-freeze/slots/inv-sym PASS; kernel build exit 0;
init LINK exit 0 (ELF 336112 B); lane6 fixtures 16 + 42 + 24
PASS; D1 pin fresh `e4af856c...5f4a` 8388608 B. TESTED only —
still nothing BOOTED (QEMU absent). Disk 12G free (86%).

## Wave 15 (base 2b097304f) — integrated, tip 715954d4c

Lane 1 `orch2/lane1-shell13` second argv producer: `spawn_agent`
carries static `agent\0` via `tcb_configure_with_args` (both
loader sites now arg-carrying); lane 2 `orch2/lane2-vfs13` 4097
layering coherence: cfg(test) mock storage 8192 (production
4096 unchanged) + wire staging oversize refusal corrected
`InvalidMessageSize`->`FileTooLarge`; lane 3
`orch2/lane3-proc14` delivery race-contract per-leg recheck pins
(8, source-level; scheduler not host-mountable, named);
lane 4 `orch2/lane4-linuxboot14` empty RSDT at 0xE0030 behind
RSDP (header-only, checksums valid; justified by the in-tree
parser; FADT/MADT/XSDT later slices); lane 5
`orch2/lane5-bridge14` substate-clearing completeness audit: no
stale-flag leak on any Ready exit/entry (pins+docs, +3 tests);
lane 6 `orch2/lane6-boot14` advisory vmx `acpi_rsdp` layout
marker (vocabulary 14) + deliberately-excluded non-serial
literals pinned; lane 7 `orch2/lane7-sec13` fastpath unblock
step: 7 serial prints quieted (`lookup_slot_cap` x6 + fastpath
:780) with no EDIT taken and no restructure — sec12 condition 2
closed, blockers 1/3 remain; lane 8 `orch2/lane8-verify14`
wave-14 verification 7 items APPROVE (caveats pinned), 16 pins;
lane 9 `orch2/lane9-ci13` matrix on base first-attempt green +
init section baseline recorded. Integrator pin fixes: wave-14
pins updated for two argv sites / RSDT stamp / staging layer /
quieted serials / markers-14; wave-12 loader legacy count to 0.

Architect gates on integrated tip (independent): r01a-host 1708
passed / 0 failed / 19 ignored + 19 doctests; veridian-vfs-core
1339 passed; abi-freeze/slots/inv-sym PASS; kernel build exit 0;
init LINK exit 0 (ELF 336120 B); lane6 fixtures 16 + 42 + 26
PASS; D1 pin fresh `e4af856c...5f4a` 8388608 B. TESTED only —
still nothing BOOTED (QEMU absent). Disk 10G free (87%), watch
continues.

## Wave 16 (base 760849380) — integrated, tip c13204d44

Lane 1 `orch2/lane1-shell14` first argv CONSUMER: virtio-blk
driver `_start(arg_ptr, arg_len)` validates (zero pair untouched;
invalid pair never derefed) then logs delivered program name;
lane 2 `orch2/lane2-vfs14` REAL silent-truncation defect found
and fixed: direct inprocess `send_write` capped at 4096 and
reported success — now refuses `FileTooLarge` pre-staging (+5
pins); lane 3 `orch2/lane3-proc15` admission-balance +
CONFIGURE-store/frame-rewrite atomicity pins (4, no imbalance);
lane 4 `orch2/lane4-linuxboot15` FADT verify-first STOP fallback
(parser demands nonzero PM timer block; VMX has no PM device,
SVM stub is backend-local — no truthful fill; doc+3 pins);
lane 5 `orch2/lane5-bridge15` `export_id` skeleton value
(mint-once at first Export/ExportAck, stable through detach,
cleared on Ready exit; documented non-wire); lane 6
`orch2/lane6-boot15` vmx marker regex extended to `acpi_rsdt`
suffix (closes lane8 wave-15 verify REQUEST-CHANGES) +
removed-prints absence pins; lane 7 `orch2/lane7-sec14`
`PageTableEditGuard` RAII API (blocking + try ctors) with closure
accessor reimplemented on guard, zero new take sites — sec12
blocker 3 API half landed, usage deferred; lane 8
`orch2/lane8-verify15` wave-15 verification 6x APPROVE + markers
REQUEST-CHANGES (closed same wave by lane 6), 13 pins; lane 9
`orch2/lane9-ci14` matrix on base (first r01a attempt 1688/20
cleared by sanctioned clean). Integrator pin fixes: export_id
literals x5, driver-consumer flips x2, guard-API legs in
wave9/wave10/wave14 pins, markers drift flip.

Architect gates on integrated tip (independent): r01a-host 1735
passed / 0 failed / 19 ignored + 19 doctests; veridian-vfs-core
1344 passed; abi-freeze/slots/inv-sym PASS; kernel build exit 0;
init LINK exit 0 (ELF 336120 B); lane6 fixtures 16 + 42 + 28
PASS; D1 pin fresh `e4af856c...5f4a` 8388608 B. TESTED only —
still nothing BOOTED (QEMU absent). Disk 11G free (86%).

## Wave 17 (base 3565bb746, integrated tip 21b072572)

All 9 lanes APPROVE, merged low-to-high risk. Lane 1
`orch2/lane1-shell15` shared `libveridian::log_delivered_argv`
helper (single 256 mirror) + registry becomes second argv
consumer; driver delegates byte-identically; llm/vision stay
no-arg. Lane 2 `orch2/lane2-vfs15` truncation sweep: no path
still truncates silently (wave-15/16 guards) — direct-transport
cap matrix +6 pins, production untouched. Lane 3
`orch2/lane3-proc16` `arg_delivery_layout` exhaustive oracle
grid (100 cells agree, no defect). Lane 4
`orch2/lane4-linuxboot16` FADT IMPLEMENTED (wave-16 STOP
resolved): shared PM-timer consts, 220B FACP rev2 stamping
0xc108, RSDT entry[0]=FADT, VMX PIO arm mirroring SVM
increment-per-read semantics, placement validators threaded.
Lane 5 `orch2/lane5-bridge16` `VbSession::export_id()` accessor
(Ready-gated, skeleton-local). Lane 6 `orch2/lane6-boot16`
virtio-blk argv serial markers (+2, count 16). Lane 7
`orch2/lane7-sec15` FIRST guard-held copy site (fault-snapshot;
census 8 accessor + 1 guard in mod.rs). Lane 8
`orch2/lane8-verify16` wave-16 independent verification 7/7
APPROVE + 12 pins. Lane 9 `orch2/lane9-ci15` clean first-attempt
matrix on base. Integrator pin fixes: EDIT census (wave11/
wave13/wave16), FADT-implemented legs, markers 14->16 plus
optional `acpi_fadt` pattern suffix (L4 changed the vmx layout
line), helper-delegation legs (driver/registry), python literal
locations moved to libveridian helper. One phantom stale-target
full run (15 failures incl. ipc_*) cleared on rerun after pin
edits; final full run exit 0.

Architect gates on integrated tip (independent): r01a-host
1757 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1350 passed; shared vb_decide 62 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12439752 B); init LINK exit 0 (ELF 336120 B, sha256
9a7c1334... byte-identical); lane6 fixtures 16 + 42 + 29 PASS;
D1 pin fresh `e4af856c...5f4a` 8388608 B. TESTED only — still
nothing BOOTED (QEMU absent). Disk 9.7G free (88%).

## Wave 18 (base 4654a6f7f, integrated tip 44679bd5e)

All 9 lanes APPROVE, merged low-to-high risk. Lane 1
`orch2/lane1-shell16` llm_agent + vision_agent become argv
consumers via the shared helper — all four delivered agents
(driver, registry, llm, vision) now consume the START pair.
Lane 2 `orch2/lane2-vfs16` block_transport sweep: no silent
truncation (read-only send_write refuses ReadOnly pre-staging;
seed refuses FileTooLarge >4096; honest short reads) — +4 pins,
tests-only; ReadOnly-precedes-cap precedence and the documented
unclamped standalone-read exception accepted as-is. Lane 3
`orch2/lane3-proc17` bound-constant census: USER_CANONICAL_TOP /
DIRECT_MAP_OFFSET / MAX_ARG_BLOCK agree everywhere, arch entry
and driver declare none — +3 pins, no disagreement. Lane 4
`orch2/lane4-linuxboot17` MADT IMPLEMENTED (verify-first, all 3
preconditions held: provably single-vCPU both backends, in-tree
parser/catalogue ready, aligned GPA slot): 52B APIC single-LAPIC
at 0xE0140, RSDT entry[1], placement threaded; serial literal
unchanged (acpi_madt_gpa carried unprinted). Lane 5
`orch2/lane5-bridge17` export_id transition grid (228 cells,
accessor agrees with substate everywhere; tests-only). Lane 6
`orch2/lane6-boot17` registry argv markers (+2 = 18) + layout
both-shapes test. Lane 7 `orch2/lane7-sec16` SECOND guard-held
site (chained SYS_REPLY_RECV; census 7 accessor + 2 guard),
per-site disqualifier inventory for the other six. Lane 8
`orch2/lane8-verify17` wave-17 verification 7/7 APPROVE. Lane 9
`orch2/lane9-ci16` clean first-attempt matrix on base.
Integrator pin fixes: EDIT census 7+2 (wave11/wave16/wave17),
llm/vision consumer legs (wave15), markers 18 (wave14/15/17),
RSDT 44 + entry[1] (wave17 FADT pin), builder-doc honesty leg
(wave14).

Architect gates on integrated tip (independent): r01a-host
1774 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1354 passed; shared vb_decide 64 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12438288 B); init LINK exit 0 (ELF 336120 B, sha256 9a7c1334...
byte-identical); lane6 fixtures 16 + 42 + 31 PASS; D1 pin fresh
`e4af856c...5f4a` 8388608 B. TESTED only — still nothing BOOTED
(QEMU absent). Disk 9.6G free (88%).

## Wave 19 (base 5cfb4d1f3, integrated tip c892f217c)

All 9 lanes APPROVE (Lane 8 item1 REQUEST-CHANGES, narrow —
fixed by integrator, see below), merged low-to-high risk.
Lane 1 `orch2/lane1-shell17` loader stale ignore-pair comments
removed (comment-only; post-fix grep has zero 'ignore' in
loader.rs) + pin. Lane 2 `orch2/lane2-vfs17` block long-file
pins: standalone >4096 reads proven unclamped (5000B/8192B
full-count identity), seed refusal at 5000/8192 pinned;
tests-only. Lane 3 `orch2/lane3-proc18`
`validate_arg_block_len` exhaustive sweep (310 lengths vs
oracle, no disagreement) + CONFIGURE funnel refusal-exit
enumeration (7 exits, stores only in commit Ok). Lane 4
`orch2/lane4-linuxboot18` XSDT IMPLEMENTED (verify-first all
3 preconditions; RSDP XSDT stamp 0xE0180, same entry set as
RSDT, catalogue prefers XSDT). Lane 5 `orch2/lane5-bridge18`
substate accessor agreement grid (714 cells; tests-only).
Lane 6 `orch2/lane6-boot18` llm/vision argv markers (+4 = 22).
Lane 7 `orch2/lane7-sec17` THIRD guard-held site (pending
SYS_REPLY_RECV; census 6 accessor + 3 guard). Lane 8
`orch2/lane8-verify18` wave-18 verification: MADT/CPUID item
REQUEST-CHANGES — SVM CPUID leaf1 preserved host EBX bits
15:8 (logical-processor byte), leaking host topology into the
single-LAPIC guest; integrator fixed to EBX 0 matching VMX.
Lane 9 `orch2/lane9-ci17` matrix on base (one sanctioned
veridian-shared phantom clean, recorded). Integrator pin
fixes: EDIT census 6+3 (wave11/16/17/18), markers 22
(wave14/15/17/18), wave13 six-site window 900->1500, SVM
EBX-0 legs (wave18 pin + payload pin).

Architect gates on integrated tip (independent): r01a-host
1793 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1358 passed; shared vb_decide 68 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12436856 B); init LINK exit 0 (ELF 336120 B, sha256 9a7c1334...
byte-identical); lane6 fixtures 16 + 42 + 32 PASS; D1 pin
fresh `e4af856c...5f4a` 8388608 B. TESTED only — still nothing
BOOTED (QEMU absent). Disk 9.4G free (88%).

## Wave 20 (base ce8c81aed, integrated tip 36e9440e7)

All 9 lanes APPROVE, merged low-to-high risk (one EOF union in
spawn_validation_tests.rs). Lane 1 `orch2/lane1-shell18`
entry-contract census: 5 pair-taking _start (init boot scalars
+ 4 argv consumers), 4 no-arg component entries on the zero
door, 6 init-internal legacy entries — no silent pair drop
anywhere; +5 pins. Lane 2 `orch2/lane2-vfs18` block flush/
readdir boundaries: partial-seed flush records actual length
(no phantom), exact-4096 flush idempotent, 64-char name whole /
65-char honest-count boundary; tests-only (fs_mock >64 silent
truncation flagged for a future lane). Lane 3
`orch2/lane3-proc19` SpawnTable admission accounting: 7
behavioral pins vs independent model (no drift, no underflow).
Lane 4 `orch2/lane4-linuxboot19` DSDT IMPLEMENTED
(verify-first all preconditions; 65B empty AML at 0xE01C0,
FADT stamps offset 40, checksum 124; FACS honestly absent).
Lane 5 `orch2/lane5-bridge19` hello-negotiation matrix
(200 cells + wrong-state refusals; version refusal is
terminal Closed per contract — task wording corrected by
evidence). Lane 6 `orch2/lane6-boot19` markers hygiene: stale
vmx cite refreshed, carried-but-unprinted MADT/XSDT suffix
blind spot pinned; no new patterns. Lane 7
`orch2/lane7-sec18` FOURTH guard-held site (received
SYS_REPLY_RECV; census 5 accessor + 4 guard; no span-clean
sec11 candidates remain). Lane 8 `orch2/lane8-verify19`
wave-19 verification PASS (no REQUEST-CHANGES). Lane 9
`orch2/lane9-ci18` clean first-attempt matrix on base.
Integrator pin fixes: EDIT census 5+4 (wave11/16/17/18).

Architect gates on integrated tip (independent): r01a-host
1820 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1361 passed; shared vb_decide 71 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12435392 B); init LINK exit 0 (ELF 336120 B, sha256 9a7c1334...
byte-identical); lane6 fixtures 16 + 42 + 33 PASS; D1 pin
fresh `e4af856c...5f4a` 8388608 B. TESTED only — still nothing
BOOTED (QEMU absent). Disk 9.2G free (88%).

## Wave 21 (base 3d7840357, integrated tip 299f77731)

All 9 lanes APPROVE (Lane 8 PASS with comment-hygiene
REQUEST-CHANGES, fixed by integrator), merged low-to-high
risk. Lane 1 `orch2/lane1-shell19` ESP RE-PINNED: staged
payloads were pre-wave-18 builds; canonical rebuild from
/home/leonardo/veridian-os gives new pin (archive 15677440 B,
sha256 fbf0f048...; architect re-verified pin=match from main
checkout). Lane 2 `orch2/lane2-vfs19` fs_mock >64 names now
refuse PathTooLong (latent truncation removed; public API was
already guarded by InvalidInput — tightened to the typed
variant). Lane 3 `orch2/lane3-proc20` validate_request oracle
grids (8 tests, full agreement). Lane 4
`orch2/lane4-linuxboot20` layout serial line now prints
acpi_madt/acpi_xsdt/acpi_dsdt GPAs. Lane 5
`orch2/lane5-bridge20` refusal error-code exhaustive grids
(149 cells, codes match contract, zero mutation on refusal).
Lane 6 `orch2/lane6-boot20` layout pattern requires the full
acpi chain. Lane 7 `orch2/lane7-sec19` ARCH FASTPATH CLOSED
(sec12 option (a)): try-EDIT before THREADS take, bail to
slowpath holding nothing, guard scoped to the peer copy and
dropped before push_ready — the last OPEN EDIT site is now
EDIT-held or bail; boot validation still owed. Lane 8
`orch2/lane8-verify20` wave-20 verification PASS. Lane 9
`orch2/lane9-ci19` matrix on base (ESP mismatch recorded —
resolved by Lane 1 re-pin this wave). Integrator pin fixes:
full acpi chain literal (wave15/16/17/20), fragment anchors,
markers cite vmx.rs:1716, python either/or tightened.

Architect gates on integrated tip (independent): r01a-host
1840 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1366 passed; shared vb_decide 74 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12439968 B); init LINK exit 0 (ELF 336120 B, sha256 9a7c1334...
byte-identical); lane6 fixtures 16 + 42 + 33 PASS; D1 pin
fresh `e4af856c...5f4a` 8388608 B; ESP --check-pin MATCH
(15677440 B). TESTED only — still nothing BOOTED (QEMU
absent). Disk 9.1G free (89%).

## Wave 22 (base 320fff5a0, integrated tip cb23df1b1)

All 9 lanes reviewed APPROVE (Lane 6 zero-edit audit APPROVED
with no commit; Lane 8 REQUEST-CHANGES narrow on a pre-existing
fastpath callee, deferred to owning-lane fix in wave 23), merged
low-to-high risk. Lane 1 `orch2/lane1-shell20` ESP reproducibility
doc refreshed to the current pin (canonical main-checkout path,
path-binding caveat preserved). Lane 2 `orch2/lane2-vfs20`
remaining name-copy min-site audit: demonstrated silent
truncation via public `get_node_mut` corruption fixed — oversized
stored `name_len` now refuses typed `InvalidInput` and the dirent
copy is exact; create-data copy exact after the FileTooLarge
guard; test-only min helpers in wire_transport slice exact.
Lane 3 `orch2/lane3-proc21` TCB arg-block lifecycle source pins
(store pair exactly once in Ok arm, frame seed before clear,
Inactive guards precede copy, zero-len no-op). Lane 4
`orch2/lane4-linuxboot21` guest cmdline carriage audit: printed
+86 bytes are the hypervisor fallback `LINUX_CMDLINE` (payload
accessor returns None for repo and mock; wave-13 STOP reconciled),
plus a validation-consistency fix — vmx validator now refuses
interior NUL typed, matching `linux_guest_cmdline`. Lane 5
`orch2/lane5-bridge21` func-correlation lifecycle pins (slot
reuse, stale-resp unknown codes, full-table single-slot frees,
ping independence). Lane 6 `orch2/lane6-boot21` zero-edit audit:
all current markers cites exact at base; historical pin cites
kept per wave-21 precedent. Lane 7 `orch2/lane7-sec20` peer-site
restructure feasibility STOP (no site meets the hoist bar;
census stays 5 accessor + 4 guard) plus the `copy_to_user` doc
fix to EDIT-holds-or-bails. Lane 8 `orch2/lane8-verify21`
adversarial verify of wave 21: items 1b/1c/1d, ESP, fs_mock and
layout PASS; item 1a REQUEST-CHANGES — `ep.push_recv` on the
SYS_CALL begin-switch Err arm takes blocking THREADS locks
while EDIT+receiver are held (latent self-deadlock shape,
practically unreachable; no live cycle shown). Lane 9
`orch2/lane9-ci20` clean first-attempt matrix on base.
Integrator pin fixes: layout cite 1716->1721 (+5 vmx cmdline
validator lines; markers cite + wave20/wave21 pins), fs_mock
exact-copy recounts (wave13 mock-cap, wave20 flush, wave21
recount), usercopy holds-or-bails doc pins (wave13 sec11
renamed, wave14).

Architect gates on integrated tip (independent): r01a-host
1857 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1367 passed; shared vb_decide 78 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12439968 B); init LINK exit 0 (ELF 336120 B, sha256 9a7c1334...
byte-identical); lane6 fixtures 16 + 42 + 33 PASS; D1 pin
fresh `e4af856c...5f4a` 8388608 B (tools/build-image.sh rc0);
ESP --check-pin MATCH (15677440 B). TESTED only — still nothing
BOOTED (QEMU absent). Disk 9.0G free (89%).

## Wave 23 (base 468cfdbdf, integrated tip cd707abd7)

All 9 lanes reviewed APPROVE (Lane 6 zero-edit audit APPROVED
with no commit; Lane 8 REQUEST-CHANGES narrow doc-only on the
sec20 S1/S2 reasoning, corrected by integrator), merged
low-to-high risk. Lane 1 `orch2/lane1-shell21` LineEditor
audit: editor already correct on all four candidates
(empty-backspace, split escapes, held incomplete escape,
control bytes never stored) — 11 pins added, no production
change; guest repaint fallback-append nuance documented as
legacy contract. Lane 2 `orch2/lane2-vfs21` `name_as_bytes`
panic hazard FIXED: now `Option<&[u8]>` via bounded `get`,
oversized stored `name_len` is a typed no-match on lookup
paths, never a panic and never truncate-compare. Lane 3
`orch2/lane3-proc22` arg-block delivery vs destroy/reuse: NO
race demonstrated — admission interlock + THREADS hold +
generation recheck exclude destroy; theoretical
Frame-capped-destination residual documented (no in-tree
path constructs that shape). Lane 4 `orch2/lane4-linuxboot22`
FACS table implemented: 36B at 0xE0208 (first 8-aligned GPA
after DSDT), signature/length/checksum solved (offset-9
adjuster completing hw-signature 0x6956), FADT
FIRMWARE_CTRL now stamps the FACS GPA (checksum byte
124->100), layout struct carries acpi_facs_gpa unprinted.
Lane 5 `orch2/lane5-bridge22` DETACH SEMANTICS REVERSED by
architect decision: accepted Detach/DetachAck now forgets
the FUNC table and ping slot (late FuncResp/Pong refuse
UnknownRequest code 9 zero-mutation; same id issues fresh
after reattach) — supersedes the wave-13/14 survival
decision because a surviving entry for a detached peer can
never complete and wedges its slot permanently. Lane 6
`orch2/lane6-boot22` zero-edit audit: all current markers
cites exact (layout at vmx.rs:1721 at base); payload-validated
print judged not drift (same unpatterned status as adjacent
HYP-LINUX prints since phase11). Lane 7 `orch2/lane7-sec21`
push_recv latent self-deadlock FIXED: receiver guard drops
before `ep.push_recv` on the SYS_CALL begin-switch Err arm
(mirroring template sites); sec19 census sentence corrected.
Lane 8 `orch2/lane8-verify22` adversarial verify of wave 22:
vmx cmdline no-panic PASS, fs_mock PASS + LOW name_as_bytes
residual (fixed by Lane 2 this wave), arg-block recount
PASS, ESP PASS (+line-range nit fixed by integrator), sec20
S1/S2 qualify formally but zero-benefit (wording corrected
by integrator). Lane 9 `orch2/lane9-ci21` clean
first-attempt matrix on base. Integrator pin fixes:
detach-forgets flips (wave13/14/16 pins, r_l5_bridge host
tests), FADT FACS GPA + checksum 100/51 (wave20), layout
cite 1721->1728 (wave20/21 pins + markers), corrupt-lookup
should_panic pin flipped to no-match (wave22).

Architect gates on integrated tip (independent): r01a-host
1893 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1369 passed; shared vb_decide 82 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12439992 B); init LINK exit 0 (ELF 336120 B, sha256 9a7c1334...
byte-identical); lane6 fixtures 16 + 42 + 33 PASS; D1 pin
fresh `e4af856c...5f4a` 8388608 B; ESP --check-pin MATCH
(15677440 B). TESTED only — still nothing BOOTED (QEMU
absent). Disk 9.0G free (89%).

## Wave 24 (base c80d67fe9, integrated tip fc9c6db2a)

All 9 lanes reviewed APPROVE (Lane 6 zero-edit audit APPROVED
with no commit), merged low-to-high risk. Lane 1
`orch2/lane1-shell22` repaint terminal-injection FIXED:
stored fallback bytes (other C0, 0x80..=0xFF) were repainted
raw to the serial terminal; `shell_repaint_line` now renders
bytes outside 0x20..=0x7E as '?' (display only, 1:1 columns,
stored line untouched); ESC proven never storable today.
Init ELF sha256 changes to c86ef5fb... (size unchanged
336120 B). Lane 2 `orch2/lane2-vfs22` stored-length sweep:
every `.name[` site in fs_mock is guard-backed; no defect
demonstrated, pins extended (u16::MAX corruption, corrupt-parent
rename/create miss). Lane 3 `orch2/lane3-proc23`
provisioned-destination Frame-mint census: exactly one
`Capability::new(Frame)` site (retype arm), auto-provision is
PMM-direct with no cap — no reachable shape for the automatic
path; manual user_stack_top path remains the documented
residual. Lane 4 `orch2/lane4-linuxboot23` layout line now
prints `acpi_facs={:#x}` as final suffix (format line stays
vmx.rs:1728); markers pattern tail requires facs at EOL and
the wave-21 dsdt-ending shape no longer counts. Lane 5
`orch2/lane5-bridge23` VB1 re-entry purity pins (second-HELLO
refusal preserves dirty triple, BYE/HELLO re-entry counter
re-arm, stray BYE_ACK preservation, double DetachAck
idempotence) — all passed on unmodified production. Lane 6
`orch2/lane6-boot23` boot-script drift audit: exact at base
(zero edits; harness paths/flags, ESP staging vs bootloader
constants, QEMU spellings all consistent). Lane 7
`orch2/lane7-sec22` push_recv census completes: all 3 arch
sites guard-tabled, no remaining self-deadlock/inversion
demonstrated (queued-implies-blocked invariant noted as
residual). Lane 8 `orch2/lane8-verify23` adversarial verify
of wave 23: push_recv window-safety PASS (CAP_SPACE+queue
exclusion), name_as_bytes PASS, FACS dual-route recompute
PASS, detach-forgets decision ENDORSED (survival wedge
behaviorally demonstrated). Lane 9 `orch2/lane9-ci22` matrix
on base (shared phantom 86 cleared by sanctioned clean -p,
recorded). Integrator pin fixes: markers tail
dsdt-EOL->facs-EOL in wave15/16/17/20/21 pins.

Architect gates on integrated tip (independent): r01a-host
1913 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1370 passed; shared vb_decide 86 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12439992 B); init LINK exit 0 (ELF 336120 B, sha256
c86ef5fb... new with repaint sanitize); lane6 fixtures
16 + 42 + 33 PASS; D1 pin fresh `e4af856c...5f4a` 8388608 B;
ESP --check-pin MATCH (15677440 B). TESTED only — still
nothing BOOTED (QEMU absent). Disk 8.2G free (90%) — lanes
must keep temps minimal.

## Wave 25 (base e64619a43, integrated tip 1c9730b35)

All 9 lanes reviewed APPROVE (Lane 6 zero-edit audit
APPROVED; Lane 8 REQUEST-CHANGES tests-only on mirror-pin
strength, closed by its own structure pin), merged
low-to-high risk with NO integrator pin fixes needed. Lane 3
`orch2/lane3-proc24` DEMONSTRATED and FIXED a real reachable
shape: a manual-stack (user_stack_top != 0) destination page
sole Frame copy held in a TCB-less cspace could be PMM-freed
by destroy_cspace while still mapped, and arg-block delivery
would copy through the live PTE into freed phys — destroy_cspace
now refuses fail-closed ("frame still mapped (unmap before
cspace destroy)") for mapped Frame candidates and frames
inside candidate untypeds, placed with the post-clear TCB
preflight; architect verified placement and exit-door Err
handling (exit cancels cleanly, slots-cleared recovery mirrors
TCB precedent). Lane 1 `orch2/lane1-shell23` submit-path echo
FIXED: fallback-stored control/high bytes in the echo payload
and Unknown-command line now render via
shell_write_display_byte ('?' outside 0x20..=0x7E); dispatch
and tokenization byte-identical (no panic/hang/mis-dispatch
demonstrated). Init ELF now 336192 B sha256 edde5e0f...
Lane 2 `orch2/lane2-vfs23` downward name_len alias
characterized: shrunk stored length aliases the prefix
exactly like a legitimate rename; writer census shows no
non-holder incoherent shrinker — threat model documented at
name_as_bytes, no production change. Lane 4
`orch2/lane4-linuxboot24` boot_params field map pinned
(mock + repo pages, stamped/verbatim/zero regions); no
in-tree size/offset mismatch demonstrated, no production
change. Lane 5 `orch2/lane5-bridge24` AwaitingByeAck op-grid
(13 ops refuse BadState zero-mutation from a forged dirty
state; ByeAck confirm erases; refused Detach/DetachAck do
not fire wave-23 forgetfulness). Lane 6 `orch2/lane6-boot24`
zero-edit cite audit: all current cites exact at base
(payload-validated print located at vmx.rs:1724, uncited).
Lane 7 `orch2/lane7-sec23` queued-implies-blocked invariant:
no counterexample (enqueue gates + wake deferral + dedup);
residual documented — release_unentered_claim CORE_QUEUES
self-relock shape at 3 do_switch_inner sites, reachability
undemonstrated. Lane 8 `orch2/lane8-verify24` adversarial
verify of wave 24: repaint PASS (+mirror-pin strengthening),
FACS print PASS (independent python probes), Frame census
PASS (+LOW cap/mod.rs dummy wording), push_recv recount
PASS. Lane 9 `orch2/lane9-ci23` matrix on base (two
stale-binary phantoms cleared by sanctioned per-package
cleans, recorded verbatim).

Architect gates on integrated tip (independent): r01a-host
1935 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1372 passed; shared vb_decide 89 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12481448 B); init LINK exit 0 (ELF 336192 B, sha256
edde5e0f...); lane6 fixtures 16 + 42 + 33 PASS; D1 pin fresh
`e4af856c...5f4a` 8388608 B; ESP --check-pin MATCH
(15677440 B). TESTED only — still nothing BOOTED (QEMU
absent). Disk 8.4G free (89%).

## Wave 26 (base 8d7163eff, integrated tip 18459eced)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 3
`orch2/lane3-proc25` EXIT WEDGE FIXED: the wave-25 mapped-frame
refusal sat after Phase-2 slot clearing, so a refused
SYS_PROCESS_EXIT left the process alive but capless (unmap
impossible) and a vacuous retry leaked objects while the
reaper could free phys under a live peer PTE (dual-mapped
frame) — refusal + overflow now precede clearing via a
read-only pre-collect preflight; slots survive refusals
intact, unmap-then-retry is the recovery. Lane 7
`orch2/lane7-sec24` release_unentered_claim self-relock
DEMONSTRATED reachable (set_affinity snapshot-to-setter gap
fires arm A) and FIXED: locked variant requeues via
push_ready_checked_inner on the held CORE_QUEUES at all 3
do_switch_inner sites; setter-gap residual (Ready-but-
unlinked) documented for a follow-up. Lane 1
`orch2/lane1-shell24` data/message emission split pinned and
fixed: cat file data stays byte-verbatim by design;
ls-entry/error/conditional message writers now sanitize
variable bytes via emit_display. Lane 2 `orch2/lane2-vfs24`
D1BlockDriver limit behavior pinned exhaustively (7th file,
count-7 superblock, 4095/4096/4097 boundaries): every limit
is typed refusal or honest actual-length, no silent loss.
Lane 4 `orch2/lane4-linuxboot25` E820 map pinned: 3 entries
sorted/contiguous covering 128 MiB, RESERVED holds
boot-params/cmdline/ACPI chain, no overlap demonstrated.
Lane 5 `orch2/lane5-bridge25` Export-family purity pins
(second Export no-remint, ExportAck-first-mint semantics
corrected per bodies, Attach gate is the exported flag).
Lane 6 `orch2/lane6-boot25` two boot-script drifts FIXED
(phase2 header --repeat removed, run-iommu svm|vmx predicate
aligned); two same-shape drifts in non-owned scripts left
for follow-up lanes. Lane 8 `orch2/lane8-verify25`
adversarial verify of wave 25: destroy lock scope PASS,
partial-overlap predicate LOW (unreachable via retype
containment; hardening recommended), IoMem PASS, submit
census PASS + latent LOW (now closed by Lane 1 wave-26).
Lane 9 `orch2/lane9-ci24` clean first-attempt matrix.
Integrator pin flips: wave25 lock-scope/overbroad pins to
pre-clear preflight ordering, submit census emit(path) gone.

Architect gates on integrated tip (independent): r01a-host
1963 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1378 passed; shared vb_decide 93 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12486808 B); init LINK exit 0 (ELF 336192 B, sha256
edde5e0f... byte-identical — wave-26 writers are not wired
into guest submit, so release code is unchanged); lane6
fixtures 16 + 42 + 33 PASS; D1 pin fresh `e4af856c...5f4a`
8388608 B; ESP --check-pin MATCH (15677440 B). TESTED only —
still nothing BOOTED (QEMU absent). Disk 8.2G free (90%).

## Wave 27 (base 08077b1f6, integrated tip 0b7e58832)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 7
`orch2/lane7-sec25` set_affinity lost-wakeup race FIXED: the
setter now rechecks snapshotted state + active_on_cpu under
the THREADS lock before writing mask/assignment (refusal
leaves both unchanged); the missing-TCB fallthrough remains
a documented residual. Lane 3 `orch2/lane3-proc26`
untyped_has_mapped_frame hardened to overlap-form predicate
(defense in depth; retype confinement makes straddles
unreachable today, sibling free-arm covered-check flagged).
Lane 1 `orch2/lane1-shell25` LINE_MAX boundary exact at
126/127/128/129 incl. fallback multibyte fill and repaint
accounting — pins only. Lane 2 `orch2/lane2-vfs25`
transport/driver divergence pinned end-to-end: every
mutating client op surfaces the typed error (no silent ack);
residual is the documented server mutation-stays rule with
rollback owned by server.rs (future lane flagged). Lane 4
`orch2/lane4-linuxboot26` SVM parity: SVM has no own guest
prep (shared VMX builder incl. cmdline interior-NUL refusal,
boot-params/E820, 7 ACPI loads) — pins only; launcher-gate
and synthetic-caps divergences documented as-is. Lane 5
`orch2/lane5-bridge26` Err/HelloAck purity across every
state (Ready catch-all accepts both snapshot-pure; refusals
BadState/TerminalClosed zero-mutation). Lane 6
`orch2/lane6-boot26` follow-up drifts FIXED (r02 svm|vmx
predicate; phase4 sidecar backend prefix now derived
LINUX/WSL2 with UNKNOWN fail-closed). Lane 8
`orch2/lane8-verify26` adversarial verify of wave 26: all
PASS with LOW residuals (duplicate-candidate report
overcount, distinct Phase-3 overflow cap). Lane 9
`orch2/lane9-ci25` clean first-attempt matrix. Integrator
pin flip: wave25 partial-overlap pin to overlap form.

Architect gates on integrated tip (independent): r01a-host
1987 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1382 passed; shared vb_decide 96 passed;
abi-freeze/slots/inv-sym PASS; kernel build exit 0 (ELF
12486856 B); init LINK exit 0 (ELF 336192 B, sha256
edde5e0f... unchanged); lane6 fixtures 16 + 42 + 33 PASS;
D1 pin fresh `e4af856c...5f4a` 8388608 B; ESP --check-pin
MATCH (15677440 B). TESTED only — still nothing BOOTED (QEMU
absent). Disk 7.9G free (90%).

## Wave 28 (base c45dcbd61, integrated tip 30c3bb6af)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 2
`orch2/lane2-vfs26` server flush rollback LANDED: MockFsDriver
snapshots fs+handles before mutating ops (open/write/create/mkdir/
unlink/rmdir/rename) when block backing attached and restores on
flush refusal, so refused flush leaves fs view == sector view and
no collateral persistence; wave-20 seed pins preserved. Integrator
flipped the two wave-27 divergence pins to the post-fix contract.
Lane 7 `orch2/lane7-sec26` set_affinity missing-TCB fallthrough
FIXED: both direct setters now let-else Err(stale thread identity)
before any write (Ready internal writes + dual-setter last-wins
remain documented residuals). Lane 3 `orch2/lane3-proc27` sibling
covered-check hardened to overlap form (defense in depth).
Lane 1 `orch2/lane1-shell26` exhaustive 256-byte two-layer
classification (104 handled / 152 declined consistently across
route_byte and feed in all editor states) — pins only.
Lane 4 `orch2/lane4-linuxboot27` synthetic VmxCapabilities audit:
builder reads no caps field except Ept::new gates intentionally
satisfied synthetically on SVM; probed-caps threading would refuse
valid SVM guests — pins only. Lane 5 `orch2/lane5-bridge27`
HELLO exhaustive 27-cell grid + type-max boundary + second-HELLO
purity — pins only, no deviation. Lane 6 `orch2/lane6-boot27`
s10_matrix sidecar FAIL-SAFE FIXED: propagates wrapper rc every
iteration, validates all six ws4_* keys + accel/backend pairs
(pre-fix silently GREEN 23/23 on bad inputs). Lane 8
`orch2/lane8-verify27` adversarial wave-27 verify all PASS
(overflow latent LOW unreachable). Lane 9 `orch2/lane9-ci26`
clean first-attempt matrix on base.

Architect gates on integrated tip (independent): r01a-host
2006 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1383 passed; shared vb_decide 99 passed;
abi-freeze/slots/inv-sym PASS; lane6 fixtures 16 + 42 + 33 +
s10 5 PASS; kernel build exit 0 (ELF 12487088 B); init LINK
exit 0 (ELF 336192 B, sha256 edde5e0f... unchanged); D1 pin fresh
`e4af856c...5f4a` 8388608 B; ESP --check-pin MATCH (15677440 B).
TESTED only — still nothing BOOTED (QEMU absent). Disk 7.7G free (90%).

## Wave 29 (base 694fe2c95, integrated tip d118e71f6)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 2
`orch2/lane2-vfs27` non-flush partial mutations FIXED: create had
no admission pre-check (phantom file unflushed at full table) and
open pre-checked slot but not counter room (truncate/create then
checked_add failed); both now precompute slot + checked counter
before any mutation, same typed errors. Lane 7 `orch2/lane7-sec27`
Ready-migration adjacent defect FIXED: recheck omitted
is_migrating, so a second setter behind an in-flight migration
wrote mask without assignment and rollback double-placed the
thread; one conjunct now refuses. Lock trace pins vanish/recycle
unreachable under held source queue lock. Lane 3
`orch2/lane3-proc28` overlap ends HARDENED to saturating_add at
both sites (plain-add near-MAX inversion closed; reachable
verdicts unchanged; start==MAX sole documented divergence).
Lane 6 `orch2/lane6-boot28` s10 mutation fixture 5->26 checks;
sole GREEN hole (recorded_at out-of-range fields) FIXED with
range-validated regex, sealed sidecars still match.
Lane 1 `orch2/lane1-shell27` filecmd writer wiring audit: guest
submit seam passes only literals/constants through sanitizing
writers (no raw leak; run_ls/run_cat still reserved dead_code,
empty-path error slot is omission not leak) — pins only.
Lane 4 `orch2/lane4-linuxboot28` launcher capability-gate parity
grid VMX/SVM: no honesty hole — pins only. Lane 5
`orch2/lane5-bridge28` op-by-state dispatch purity grid (36
state-first cells + type-max + refusal chains) — pins only.
Lane 8 `orch2/lane8-verify28` adversarial wave-28 verify;
its LOW create() escape is the one Lane 2 fixed this wave.
Lane 9 `orch2/lane9-ci27` clean first-attempt matrix.
Integrator flips: five Lane-8 pins to saturating form, vfs27
admission ordering, and s10-26 census.

Architect gates on integrated tip (independent): r01a-host
2024 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1385 passed; shared vb_decide 105 passed;
abi-freeze/slots/inv-sym PASS; fixtures 16 + 26 (s10) + 42 + 33
PASS; kernel build exit 0 (ELF 12487416 B); init LINK exit 0
(ELF 336192 B, sha256 edde5e0f... unchanged); D1 pin fresh
`e4af856c...5f4a` 8388608 B; ESP --check-pin MATCH (15677440 B).
TESTED only — still nothing BOOTED (QEMU absent). Disk 7.6G free (91%).

## Wave 30 (base dc9482e2b, integrated tip 778b20e07)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 3
`orch2/lane3-proc29` destroy range-cap FIXED: Phase-3 collector
(cap 64) overflow aborted post-clear after partial wholesale
frees, stranding later objects; now a read-only preflight after
the mapped refusal and before clearing counts distinct
releasable untyped ranges (extent present, no outside-tree
reference) and refuses with slots intact (MAX_DESTROY_UNTYPED_RANGES
shared with collector; Phase-3 refusal retained unreachable).
Lane 2 `orch2/lane2-vfs28` handler OFT admission FIXED:
check_admission (slot, zero counter, checked advance) runs in
handle_open/handle_create before driver mutation, closing the
created/truncated-node residual; stale mutation-stays doc
corrected. Lane 1 `orch2/lane1-shell28` guest error lines now
carry the parsed arg token through the sanitizing writer (was
empty slot); init ELF changed to new pin c12c151b... (336192 B).
Lane 4 `orch2/lane4-linuxboot29` boot-params field map audit:
writer/validator consistent, two intentional divergences pinned
(code32_start GPA semantics; old-protocol validate-but-populate-
refuses) — pins only. Lane 5 `orch2/lane5-bridge29` detach
forget matrix: tables forgotten, late responses UnknownRequest
9 pure, reattach ids fresh — pins only. Lane 6
`orch2/lane6-boot29` phase4 backend-derivation fixture 42->62
checks (decoy WSL env unread pinned; UNKNOWN label fail-closed,
no die semantics in runner) — fixture only. Lane 7
`orch2/lane7-sec28` is_migrating write-order trace SAFE: drain
flips assignment before clearing flag under one hold; no fix.
Lane 8 `orch2/lane8-verify29` adversarial wave-29 verify PASS.
Lane 9 `orch2/lane9-ci28` clean first-attempt matrix.
Integrator flip: wave25 submit census pin to shown-token form.

Architect gates on integrated tip (independent): r01a-host
2040 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1388 passed; shared vb_decide 108 passed;
abi-freeze/slots/inv-sym PASS; fixtures 16 + 26 (s10) + 62
(phase4-esp) + 33 PASS; kernel build exit 0 (ELF 12502456 B);
init LINK exit 0 (ELF 336192 B, sha256 c12c151b... NEW pin from
shown-token wiring); D1 pin fresh `e4af856c...5f4a` 8388608 B;
ESP --check-pin MATCH (15677440 B). TESTED only — still nothing
BOOTED (QEMU absent). Disk 7.6G free (91%).

## Wave 31 (base 912014c44, integrated tip 3d1306339)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 7
`orch2/lane7-sec29` migration mask coherence FIXED:
migrate_thread_core_identity never read affinity_mask, so the
same SYS_TCB_MIGRATE refused self-migration outside mask but
allowed other-thread migration outside it; target outside mask
now refuses under snapshot lock, and complete_switch_out_record
falls through to source enqueue on pre-handoff refusal guarded
by identity + not-migrating. Lane 3 `orch2/lane3-proc30`
destroy candidates DEDUPED on distinct (type,id): endpoint/
notification/cnode report counters were inflated per alias
while freeing once; Phase 2 still clears every slot. Lane 1
`orch2/lane1-shell29` boot VFS seam audit OUTCOME B (no door):
boot_vfs_server constructs then drops the server (SpawnTask
hard SeamBlocked), shell doors are exactly PRINT/WAIT/SIGNAL/
YIELD with no SEND/CALL/RECV, shell TCB is deleted before
boot_vfs_server runs; seam spec written (retained task on
CPTR_VFS_TCB 2100, endpoint 2101, chunked <=8-word transport,
slot-12 grant, long-lived shell) — no transport invented.
Lane 2 `orch2/lane2-vfs29` open post-mutation legs proven
unreachable for just-resolved ids — pins only, residual closed.
Lane 4 `orch2/lane4-linuxboot30` populate refusal atomicity +
cmdline 4095/4096/4097 boundary: no refusal writes first —
pins only. Lane 5 `orch2/lane5-bridge30` BYE/ByeAck lifecycle
grid incl. documented stray-confirm Accepted row in Ready —
pins only. Lane 6 `orch2/lane6-boot30` harness rc propagation
fixture 16->24 (exec verbatim; runner-77 distinct from
BLOCKED-77) — fixture only. Lane 8 `orch2/lane8-verify30`
adversarial wave-30 verify PASS. Lane 9 `orch2/lane9-ci29`
matrix with phantoms handled per protocol (one sanctioned
clean -p r01a-host-invariants; disk freed to 9.6G).
Integrator flips: two Lane-8 pins to dedupe contract.

Architect gates on integrated tip (independent): r01a-host
2063 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1391 passed; shared vb_decide 115 passed;
abi-freeze/slots/inv-sym PASS; fixtures 24 + 26 (s10) + 62
(phase4-esp) + 33 PASS; kernel build exit 0 (ELF 12507472 B);
init LINK exit 0 (ELF 336192 B, sha256 c12c151b... unchanged);
D1 pin fresh `e4af856c...5f4a` 8388608 B; ESP --check-pin
MATCH (15677440 B). TESTED only — still nothing BOOTED (QEMU
absent). Disk 9.6G free (88%).

## Wave 32 (base 1b2cc7566, integrated tip 06ab2602c)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 1
`orch2/lane1-shell30` retained VFS server task LANDED: configured
server is retained in a static and SpawnTask now retypes,
creates (prio 7), configures and starts a TCB on CPTR_VFS_TCB
2100 (keyboard-driver pattern, existing helpers only); entry
blocks receiving on endpoint 2101. GrantShellCap/MarkReady stay
SeamBlocked, routing stays Conditional — dispatch, guest
transport and slot-12 grant remain the B2/B4 seam. Canonical
init pin is now 338216 B sha256 868ca2ad... (lane's lto-disabled
build differed; canonical flags are authority). Lane 7
`orch2/lane7-sec30` mask-only setter race FIXED: conformant
branch now refuses while is_migrating before the mask write
(migrating implies Ready+inactive, so state guards could not
cover it). Lane 2 `orch2/lane2-vfs30` wire ceiling proven: host
chunking already exists (8-word frames, 4096 data cap = max
production payload), no codec change needed — pins only.
Lane 3 `orch2/lane3-proc31` candidate-cap overflow ordering:
overflow (257th distinct) fires in pre-collection before
clearing, intact and retryable — pins only. Lane 4
`orch2/lane4-linuxboot31` load-range vs E820 classification:
every load wholly inside one region, pairwise disjoint —
pins only. Lane 5 `orch2/lane5-bridge31` Attach/AttachAck grid
incl. counter/exported standing across detach cycles — pins
only. Lane 6 `orch2/lane6-boot31` boot_backend derivation
fixture 24->50 checks, no mislabel — fixture only. Lane 8
`orch2/lane8-verify31` adversarial wave-31 verify PASS.
Lane 9 `orch2/lane9-ci30` clean first-attempt matrix.
Integrator flips: four census pins to sec30/harness-50/
retained-seam contracts.

Architect gates on integrated tip (independent): r01a-host
2079 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1393 passed; shared vb_decide 119 passed;
abi-freeze/slots/inv-sym PASS; fixtures 50 + 26 (s10) + 62
(phase4-esp) + 33 PASS; kernel build exit 0 (ELF 12507496 B);
init LINK exit 0 (ELF 338216 B, sha256 868ca2ad... NEW canonical
pin); D1 pin fresh `e4af856c...5f4a` 8388608 B; ESP --check-pin
MATCH (15677440 B). TESTED only — still nothing BOOTED (QEMU
absent). Disk 8.2G free (90%).

## Wave 33 (base 90f415121, integrated tip 9057ede91)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 2
`orch2/lane2-vfs31` WordFrameQueue LANDED in wire_transport:
FIFO 8-word frames with typed refusals (partial/empty/over-8
sends queue nothing, empty recv WouldBlock), WireLoopback word
stages rerouted through it with typed propagation instead of
silent skip; client open/write/read/readdir over the queue to a
real VfsServer byte-identical incl. 4096-byte data plane.
Lane 1 `orch2/lane1-shell31` dispatch STOP honoured: no
message-level server entry exists (reconstruction private to
WireLoopback mock tokens) and kernel SYS_REPLY_RECV carries
word0+label only; exact serve_wire_request signature + reply-
door options speced in the seam doc — pins only, no guest change.
Lane 3 `orch2/lane3-proc32` TCB preflight precedence +
report.tcbs==0 invariant pinned (bare cap-type predicate,
stricter than its docs; no missed shape) — pins only.
Lane 4 `orch2/lane4-linuxboot32` ACPI checksum audit: every
adjuster (RSDP x2, RSDT/FADT/MADT/XSDT/DSDT/FACS byte 9)
zero-and-negate with sums 0 mod 256 incl. FADT FIRMWARE_CTRL
patch re-solve 124->100 — pins only. Lane 5
`orch2/lane5-bridge32` Export/ExportAck grid (unit variants:
no id match/mismatch exists; mint-once semantics) — pins only.
Lane 6 `orch2/lane6-boot32` phase2 append_sidecar writer
fixture 50->62 checks; no legitimate shape rejected by s10 —
fixture only (LC_ALL=C determinism noted). Lane 7
`orch2/lane7-sec31` conformant setter stale shape proven
benign (assignment honored over mask on resume/link/claim by
pinned design) — pins only. Lane 8 `orch2/lane8-verify32`
adversarial wave-32 verify PASS. Lane 9 `orch2/lane9-ci31`
clean first-attempt matrix. Integrator flips: two harness
recount pins to the 62-check census (21 singles + 7 + 24 + 10).

Architect gates on integrated tip (independent): r01a-host
2097 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1397 passed; shared vb_decide 122 passed;
abi-freeze/slots/inv-sym PASS; fixtures 62 + 26 (s10) + 62
(phase4-esp) + 33 PASS; kernel build exit 0 (ELF 12507496 B,
unchanged); init LINK exit 0 (ELF 338216 B, sha256 868ca2ad...
unchanged); D1 pin fresh `e4af856c...5f4a` 8388608 B;
ESP --check-pin MATCH (15677440 B). TESTED only — still nothing
BOOTED (QEMU absent). Disk 8.0G free (90%).

## Wave 34 (base 75d735801, integrated tip ac3463489)

All 9 lanes reviewed APPROVE, merged low-to-high risk. Lane 2
`orch2/lane2-vfs32` serve_wire_request LANDED: message-level
server entry in wire_transport dispatching all 18 opcodes to
the existing per-op handlers, decode-fully-first with typed
refusals and no mutation on decode failure, data-plane length
rules pre-dispatch, loopback refactored onto shared
reconstruction/serializers (byte-identical). Lane 1
`orch2/lane1-shell32` B4 cleared: validation success path now
retains shell TCB/cspace/notification/shmem/code/rodata (failure
paths unchanged), so the shell lives into boot_vfs_server;
GrantShellCap stays SeamBlocked pending the shell send door.
Init pin now 338216 B sha256 3e490325... Lane 7
`orch2/lane7-sec32` begin_remote_migration rechecks destination
mask bit under lock before setting is_migrating, closing the
pre-begin exclusion window (snapshot/steal/setter checks all
precede the lock-release-free gap). Lane 6 `orch2/lane6-boot33`
s10 env domain TIGHTENED to canonical five-label anchored
pattern (FOO-KVM silently-green hole closed; 23/23 sealed
sidecars still match; fixture 26->29). Lane 3
`orch2/lane3-proc33` root cnode accounting exact (k+1, root
counted only in Phase 4, never via candidates) — pins only.
Lane 4 `orch2/lane4-linuxboot33` SVM/VMX inventory parity via
shared builder — pins only. Lane 5 `orch2/lane5-bridge33`
FUNC capacity grid (cap 8, duplicate-before-full precedence,
ping independent, detach-at-full) — pins only, first-run
stale-binary phantom noted and resolved by touch+rerun.
Lane 8 `orch2/lane8-verify33` adversarial wave-33 verify PASS.
Lane 9 `orch2/lane9-ci32` clean first-attempt matrix.
Integrator flip: wave33 absence pin to serve-landed contract.

Architect gates on integrated tip (independent): r01a-host
2111 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1401 passed; shared vb_decide 124 passed;
abi-freeze/slots/inv-sym PASS; fixtures 62 + 29 (s10) + 62
(phase4-esp) + 33 PASS; kernel build exit 0 (ELF 12511640 B);
init LINK exit 0 (ELF 338216 B, sha256 3e490325... NEW pin);
D1 pin fresh `e4af856c...5f4a` 8388608 B; ESP --check-pin
MATCH (15677440 B). TESTED only — still nothing BOOTED (QEMU
absent). Disk 7.6G free (91%).

## Wave 35 (base 1ecaa5a73, integrated tip d06743b45)

All 9 lanes reviewed APPROVE (lane 5 relaunched solo after a
runtime failure; merged 08c8cd6f3), merged low-to-high risk,
zero conflicts. Lane 1 `orch2/lane1-shell33` shell client SEND
door LANDED confined to the shell section: shell_syscall7,
ShellVfsSendOutcome, shell_vfs_try_send framing ReadDir/Open
via the real codec to SHELL_VFS_ENDPOINT_SLOT; fails closed to
the identical conditional notice while the grant slot is empty;
no reply door yet (GUEST_TRANSPORT_PRESENT still false). Init
pin now 338416 B sha256 a415eafa... Lane 2
`orch2/lane2-vfs33` serve parity depth: mkdir/unlink/rmdir/
rename/seek/close/TRUNC twin pins plus queue-composed 4096
pin; REAL defect fixed failing-pin-first — recon_* truncated
aux0 to u32 so a high-bit Open flag word was accepted as
SUCCESS; full-width u64 checks in recon_open/create and
unlink/rmdir/rename (full-width aux0 != 0). Lane 3
`orch2/lane3-proc34` two-endpoint reply semantics pinned
tests-only: no per-endpoint cap (senders block FIFO in TCBs),
RecvOutput badge/sender/length, mintable send-only reply cap
works with existing rights, SYS_CALL reply is word0+label only
so multi-word replies need the second endpoint. Finding pinned
as-is: SYS_REPLY_RECV register badge inconsistent across paths
(receiver cap badge vs sender badge; one immediate sub-path
writes no RecvOutput) — fix lane candidate wave 36. Lane 4
`orch2/lane4-linuxboot34` initramfs GPA selector pins (floor
0x0400_0000, 1MiB align, exact-fit/refusal) — no defect. Lane 5
`orch2/lane5-bridge34` Ping/Pong remaining cells tests-only
(127 shared); one task-wording correction pinned per body:
late Pong after BYE refuses BadState in AwaitingByeAck, not
UnknownRequest. Lane 6 `orch2/lane6-boot34` harness s10 mirror
synced to canonical anchored domain; FOO-KVM case flipped to
rejected-RED (total stays 62). Lane 7 `orch2/lane7-sec33`
steal/claim assignment trace pins only — steal reassigns only
through checked migration, no defect. Lane 8
`orch2/lane8-verify34` adversarial wave-34 verify PASS. Lane 9
`orch2/lane9-ci33` clean first-attempt matrix on base.
Integrator flips (03e578033): shell IPC-door census 0->1
SYS_SEND (wave31/32), harness ok-site census 24->25 with
22 singles + 9 sidecar-function derivation (wave31/32/33),
wave8 skip-validate census scoped to production region (L2
test mirror duplicates the idiom 18x in test code).

Architect gates on integrated tip (independent): r01a-host
2127 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1405 passed; shared vb_decide 127 passed;
abi-freeze/slots/inv-sym PASS; fixtures 62 + 29 (s10) + 62
(phase4-esp) + 33 PASS; kernel build exit 0 (ELF 12511640 B,
unchanged); init LINK exit 0 (ELF 338416 B, sha256 a415eafa...
NEW pin, reproduced lane measurement); D1 pin fresh
`e4af856c...5f4a` 8388608 B MATCH; ESP --check-pin MATCH
(15677440 B, payloads unchanged — init is not an ESP payload).
TESTED only — still nothing BOOTED (QEMU absent). Disk 7.6G
free (91%). Next: reply door (two-endpoint), guest entry loop
driving serve_wire_request, GrantShellCap unblock.

## Wave 36 (base df9e12a78, integrated tip 56ba88691)

All 9 lanes reviewed APPROVE, merged low-to-high risk, zero
conflicts. Lane 1 `orch2/lane1-shell34` shell REPLY door
LANDED: SHELL_VFS_REPLY_SLOT=13 single-sourced in vfs_boot
(next free shell slot after 12; slot checker untouched PASS),
ShellVfsRecvOutput mirror verified field-for-field vs kernel
abi.rs RecvOutput by architect, Sent-gated SYS_RECV attempt
mirroring ipc_receive register shape (r14 out pointer — a real
ABI correction vs the shell_syscall7 plan, since arg7 lands in
r12). GrantShellCap stays SeamBlocked; reply decoding is a
later wave. Init pin now 338488 B sha256 46b2a93c... (canonical
repo-root build; lane-measured 339776 used an absolute linker
path). Lane 3 `orch2/lane3-proc35` REPLY_RECV badge fix LANDED:
all completion paths now return the sender badge
(message.badge) in rdi, and the two registers-only omission
paths (no-tx-frame immediate + no-reply-target pending resume)
now write RecvOutput via the EDIT accessor and set result
registers. Failing-pin-first; guard census stays 4, accessor
takes 5->7. Kernel ELF grows to 12520864 B. Lane 2
`orch2/lane2-vfs34` delegation six-arm serve twins + queue
session pin, tests only (vfs 1407). Lane 4
`orch2/lane4-linuxboot35` boot-params setup-header interplay
pins (initrd/cmdline/setup_sects/alignment; validator-unchecked
stamped fields named) — no defect. Lane 5
`orch2/lane5-bridge35` Closed re-entry grid: Closed is
terminal per body (HELLO from Closed pure forever, export
counter monotonic, never reset) — task premise corrected by
pins (shared 129). Lane 6 `orch2/lane6-boot35` phase4 ESP
fixture 62->76 mutation-pinned cases. Lane 7
`orch2/lane7-sec34` claim-release mask coherence pins only
(assignment-keyed guard, census 3 sites). Lane 8
`orch2/lane8-verify35` adversarial wave-35 verify PASS. Lane 9
`orch2/lane9-ci34` clean first-attempt matrix on base.
Integrator flips: EDIT accessor census 5->7 (wave16/17/20/22),
shell recv-door token census (wave31/32/35), vfs_boot
SeamBlocked textual 1->2 (wave31), vb_decide recount 127->129
(wave35 pin).

Architect gates on integrated tip (independent): r01a-host
2148 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1407 passed; shared vb_decide 129 passed;
abi-freeze/slots/inv-sym PASS; fixtures 62 + 29 (s10) + 76
(phase4-esp) + 33 PASS; kernel build exit 0 (ELF 12520864 B,
new pin — REPLY_RECV fix); init LINK exit 0 (ELF 338488 B,
sha256 46b2a93c... NEW pin, two invocations byte-identical);
D1 pin fresh `e4af856c...5f4a` 8388608 B MATCH; ESP
--check-pin MATCH (15677440 B). TESTED only — still nothing
BOOTED (QEMU absent). Disk 7.3G free (91%). Next: server entry
loop in vfs_boot driving serve_wire_request + GrantShellCap
unblock attempt (send+reply caps), reply decoding in shell.

## Wave 37 (base 9f2fa3c3f, integrated tip 4374abd95)

All 9 lanes reviewed APPROVE, merged low-to-high risk, zero
conflicts. Lane 1 `orch2/lane1-shell35` server ENTRY LOOP
LANDED frame-only: vfs_server_thread_entry loops over
vfs_server_serve_one — reassemble one frame batch from the
request endpoint (frame-count bound 130), decode_request,
serve_wire_request on the retained server with zero data
buffer (data-carrying shapes refuse typed before dispatch),
reply frames sent to CPTR_VFS_REPLY_ENDPOINT labelled by
request_id; every refusal yields and returns, task never
exits. GrantShellCap INTENTIONALLY NOT landed (STOP gate):
replies are rendezvous multi-frame while the shell door
recvs once — granting now would wedge the server on the
second reply frame. Blocker spec recorded in vfs_boot.rs;
mint links proven by Lane 3 pins. Init pin now 404328 B
sha256 7b16d800... Lane 3 `orch2/lane3-proc36` grant-path
kernel pins: foreign-cspace dest validation (radix bound,
occupied refusal, depth-8 walk), mint rights intersection
shapes for slots 12/13, reply GRANT-holder semantics —
tests only, no defect. Lane 2 `orch2/lane2-vfs35` queue
batch-boundary pins (partial frame, label=rid demux,
interleaved pids order, 4097 refusal, trailer checksum
refusal) — tests only (vfs 1412). Lane 4
`orch2/lane4-linuxboot36` SVM/VMX boot-params parity pins:
SVM stamps nothing itself, same shared builder both
backends; entry registers/segments match; IDTR/LDTR
literals pinned as-is. Lane 5 `orch2/lane5-bridge36`
entry-point agreement grid (14 op kinds, dispatch vs
on_non_hello divergences named, no defect; shared 130).
Lane 6 `orch2/lane6-boot36` serial marker depth (33->42):
VFS/shell notices earn no boot credit, malformed variants
pinned. Lane 7 `orch2/lane7-sec35` REPLY_RECV new-write
validation parity pins only (no defect). Lane 8
`orch2/lane8-verify36` adversarial wave-36 verify PASS.
Lane 9 `orch2/lane9-ci35` clean matrix on base. Integrator
flips: entry-loop delegation shape (wave32 retained pin),
SeamBlocked/reply-slot doc census (wave31/36), vb_decide
130 (wave35 pin).

Architect gates on integrated tip (independent): r01a-host
2165 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1412 passed; shared vb_decide 130 passed;
abi-freeze/slots/inv-sym PASS; fixtures 62 + 29 (s10) + 76
(phase4-esp) + 42 (serial) PASS; kernel build exit 0 (ELF
12520864 B, unchanged); init LINK exit 0 (ELF 404328 B,
sha256 7b16d800... NEW pin); D1 pin `e4af856c...5f4a`
8388608 B MATCH; ESP --check-pin MATCH (15677440 B).
TESTED only — still nothing BOOTED (QEMU absent). Disk 6.9G
free (91%). Next: shell recv-all-frames + reply decode, then
GrantShellCap lands.

## Wave 38 (base 6931e434b, integrated tip 792d2df46)

All 9 lanes reviewed APPROVE, merged low-to-high risk, zero
conflicts. Lane 1 `orch2/lane1-shell36` shell RECV-ALL +
DECODE LANDED: shell_vfs_try_recv drains every reply frame
(count from word5 high half per encode_reply offset 44 —
architect-verified correction vs the request-side word7),
reassembles into a bounded 320-byte buffer (5-frame cap from
reply staging derivation), decodes via decode_reply into a
typed Decoded/Unavailable/DecodeFailed outcome; ls prints
the decoded entry name through the wave24 sanitized writer
on success, conditional notice otherwise. This unblocks the
wave37 grant STOP (no more multi-frame wedge). Live printing
stays unreachable until GrantShellCap lands (wave 39). Init
pin now 404400 B sha256 450ac8d6... Lane 3
`orch2/lane3-proc37` grant mint-chain mirror (slots 12/13,
badges, occupied refusal, no-GRANT children) — tests only.
Lane 2 `orch2/lane2-vfs36` data-leg pins: 4096 both-ways
byte-equal over queue, short-read trailer semantics,
frame-only guest shape contract (Write refuses typed,
Read zero-stages) — tests only (vfs 1415). Lane 4
`orch2/lane4-linuxboot37` IDTR/LDTR verdict: benign-dead on
both backends (IF clear, no armed event source, paging off
at entry) — pins only. Lane 5 `orch2/lane5-bridge37`
AwaitingByeAck correlation cells (shared 132). Lane 6
`orch2/lane6-boot37` serial census-ordering cases (42->45).
Lane 7 `orch2/lane7-sec36` serve_one refusal census (10
arms) + buffer-bounds pins only. Lane 8
`orch2/lane8-verify37` adversarial wave-37 verify PASS.
Lane 9 `orch2/lane9-ci36` clean matrix on base. Integrator
flips: vb_decide 132 (wave35 pin), serial census 45
(wave37 pin).

Architect gates on integrated tip (independent): r01a-host
2177 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1415 passed; shared vb_decide 132 passed;
abi-freeze/slots/inv-sym PASS; fixtures 62 + 29 (s10) + 76
(phase4-esp) + 45 (serial) PASS; kernel build exit 0 (ELF
12520864 B, unchanged); init LINK exit 0 (ELF 404400 B,
sha256 450ac8d6... NEW pin, matches lane measurement);
D1 pin `e4af856c...5f4a` 8388608 B MATCH; ESP --check-pin
MATCH (15677440 B). TESTED only — still nothing BOOTED
(QEMU absent). Disk 6.9G free (91%). Next (wave 39):
GrantShellCap + MarkReady land now that recv-all exists.

## Wave 39 (base b63778288, integrated tip fed997ab6)

All 9 lanes reviewed APPROVE, merged low-to-high risk, zero
conflicts. Lane 1 `orch2/lane1-shell37` GRANTSHELLcap +
MARKREADY LANDED: boot_vfs_server now retypes the reply
endpoint (2102), mints WRITE-only into shell slot 12 and
READ-only into slot 13 (badge 0, echo precedent), every
refusal including partial grant falls back to SeamBlocked,
MarkReady returns Ok behind CapGranted, and
GUEST_TRANSPORT_PRESENT flips true in the same commit.
Architect verified the grant arm body (short-circuit chain,
no cleanup invented for partial state — documented). The
guest VFS path is now wired end to end at source level:
shell send -> server entry loop -> serve -> reply send ->
shell drain+decode -> ls prints names. Guest execution
remains unobserved (QEMU absent). Init pin now 404520 B
sha256 c1d5b64e... Lane 3 `orch2/lane3-proc38` mint
depth/slot/badge mirrors (depth-8 walk, occupied snapshot,
badge verbatim) — tests only. Lane 2
`orch2/lane2-vfs37` reply-send refusal + label-mismatch
session pins — tests only (vfs 1417). Lane 4
`orch2/lane4-linuxboot38` GDTR census identical-dead +
code32 oracle agreement — pins only. Lane 5
`orch2/lane5-bridge38` HelloAck cells (shared 135). Lane 6
`orch2/lane6-boot38` grant/ready serial cases (45->50;
integrator flipped source-literal pins to the refused
suffixes and shortened spawned/constructed notices). Lane 7
`orch2/lane7-sec37` ALL-rights blast-radius census (server
task inherits init cspace incl bootstrap untyped root by
slot — documented finding F1, no const over-grant). Lane 8
`orch2/lane8-verify38` adversarial wave-38 verify PASS.
Lane 9 `orch2/lane9-ci37` clean matrix on base. Integrator
flips: combined seam arm 1->0 (wave31/32/37), transport
flag false->true census (wave35/37/8), reply slot/endpoint
main census 2/3 (wave36/37), spawn-window doc mention
(wave32), ready route Conditional->Server (wave6), sec37
boot-body grant census, vb_decide 135 (wave35/38), serial
50 (wave37/38), serial literal flips (wave37/39 tests).

Architect gates on integrated tip (independent): r01a-host
2190 passed / 0 failed / 19 ignored + 19 doctests;
veridian-vfs-core 1417 passed; shared vb_decide 135 passed;
abi-freeze/slots/inv-sym PASS; fixtures 62 + 29 (s10) + 76
(phase4-esp) + 50 (serial) PASS; kernel build exit 0 (ELF
12520864 B, unchanged); init LINK exit 0 (ELF 404520 B,
sha256 c1d5b64e... NEW pin, matches lane measurement);
D1 pin `e4af856c...5f4a` 8388608 B MATCH; ESP --check-pin
MATCH (15677440 B). TESTED only — still nothing BOOTED
(QEMU absent). Disk ~6.9G free (91%). Session deadline
reached after this wave: next steps are data-plane guest
leg (cat content), partial-grant cleanup question, server
task cspace scoping (F1), and QEMU install + first boot.

## Native Alpha criteria status (solo-integration line)

Not yet re-demonstrated on this line/host. Alpha-line evidence
(docs/ALPHA-ACCEPTANCE.md on alpha/integration) records BOOTED shell/VFS/IPC
on the alpha lineage only. Criteria 1-10 from the milestone brief are tracked
in lane reports; none is claimed INTERACTIVELY-VALIDATED until a human-driven
session is observed. QEMU absence blocks boot criteria on this host.

## Wave 40 (deadline run, integrated locally 619e22c6f + integrator flips)

Base 9d8933df8 (wave39 pushed). Nine lanes merged low-to-high risk, zero
conflicts. Integrator pin flips only (censuses), no production change.

- Lane1 shell38 (ec7cdc37b): server Read data leg LANDED in
  vfs_server_serve_one. Staged VFS_SERVER_DATA_BUF, data_out passed to
  serve_wire_request (Read stages data, others zero-length no_data),
  trailer frames via encode_data sent to CPTR_VFS_REPLY_ENDPOINT after
  reply frames iff Read+is_ok, mirroring queue pump. Shell-side trailer
  drain NOT done (documented limit: shell never sends Read yet).
- Lane2 vfs38 (d46df8e6d): vb_decide Err-path decode pins (+5 tests,
  census 135->140 shared).
- Lane3 proc39 (908079c5b): process lifecycle pins/audit.
- Lane4 linuxboot39 (8672186f): E820 boundary pins.
- Lane5 bridge39 (9a0925d70): bridge/session pins.
- Lane6 boot39 (32279a464): serial suite +5 grant-success spawned
  tests (census 50->55).
- Lane7 sec38 (6beed85eb): sec36 serve census updated (yields 10->15,
  returns 10->15, pairing window widened 40->100, staging order pin
  rewritten for data_out binding); F1 dedicated server cspace still
  open (census verdict stands: serve loop touches neither 2100 nor
  slot1 by body, reachability documented).
- Lane8 verify39 (5c6a2eb66), Lane9 ci38 (568e05f9a): verify/CI pins.

Architect gates on integrated tip (all green):
- r01a full: 2207 passed, 0 failed, 19 ignored (+ doctests ok)
- veridian-vfs-proto --lib: 1419 passed, 0 failed
- shared vb_decide: 140 passed, 0 failed
- check-abi-freeze rc0, check-cspace-slots rc0, check-inv-sym-parity rc0
- fixtures: first-boot 62, s10 29, phase4-esp 76, serial markers OK (55)
- kernel ELF: 12520864 B (unchanged, no wave40 kernel prod change)
- init: 408856 B sha256 35a5f897d3e5e0a44e1d... (Lane1 measurement
  reproduced exactly by architect from canonical path)
- D1 pin: sha256 e4af856c...5f4a 8388608 B MATCH
- ESP pin: match (15677440 B, tools/esp-sha256.pin)

Status remains TESTED only. Nothing BOOTED on solo-integration; QEMU
absent on this host (user sudo install pending). Next: shell trailer
drain + cat Read content (open handle + Read + trailer + verbatim
print), partial-grant cleanup question, F1 dedicated server cspace,
then QEMU install and first real boot.

## Wave 41 (deadline run, integrated so far 551e441ff)

Base 5acb463df (wave40 pushed). First workflow launch: lanes 1, 6, 7, 9
delivered; lanes 2, 3, 4, 5, 8 died on a runtime event-log storage error
with zero commits and clean worktrees, then were relaunched as native
subagents. Lane 9 (ci) made no commit by design: all four fixture suites
green at base (62+29+76+55).

- Lane1 shell39 (b1ea97595): shell Read-trailer drain LANDED in
  shell_vfs_try_recv. Gated on opcode Read && result.is_ok(); header
  checks magic/total_len<=4096/chunk_count, encoded-length and frame
  caps before the receive loop, reply-payload u64 cross-check equals
  trailer total_len; decode_data into bounded SHELL_VFS_DATA_BUF,
  Decoded carries data_len. cat content still NOT wired (by scope).
- Lane2 vfs39 retry (ebd9ddbea): decode_data already existed mirroring
  encode_data; tests-only +4 client trailer tests (vfs 1419->1423).
- Lane5 bridge40 retry (e109fe9d6): vb_decide export-mint
  counter-ceiling saturation cells +2 tests (shared 140->142).
- Lane6 boot40 (cbfe2832b): serial suite +4 success-sequence tests
  (55->59).
- Lane7 sec39 (5f871c481): F1 dedicated server cspace spec-only (no
  production change); pins lock current inheritance census in
  lane8_wave41_f1_pins.rs.
- Lane8 verify40 retry (450e57361): census reconciliation pins
  (2,15,15,2,4 measured at base) in lane8_wave41_census_pins.rs.
- Integrator: lane8_wave41_pins.rs name collision Lane1/Lane7 resolved
  by renaming Lane7 file to lane8_wave41_f1_pins.rs; lib.rs unions
  unioned; serial census flips 55->59; vb census flips 140->142.

Architect gates on integrated tip (all green):
- r01a full: 2219 passed, 0 failed, 19 ignored (+ doctests ok)
- veridian-vfs-proto --lib: 1423 passed, 0 failed
- shared vb_decide: 142 passed, 0 failed
- check-abi-freeze rc0, check-cspace-slots rc0, check-inv-sym-parity rc0
- fixtures: first-boot 62, s10 29, phase4-esp 76, serial markers OK (59)
- kernel ELF: 12520864 B (unchanged)
- init: 413184 B sha256 1f470fcf... (wave40: 408856 B 35a5f897...)
- D1 pin: sha256 e4af856c...5f4a MATCH; ESP pin: match

Status remains TESTED only. Nothing BOOTED (QEMU absent). Lanes 3
(partial-grant cleanup) and 4 (Linux boundary pins) in flight at this
writing; merged only if complete with green gates before the deadline.
- Lane3 proc40 retry (13404d8ac): partial-grant cleanup LANDED.
  No direct foreign-slot revoke exists (revoke syscall resolves in
  caller cspace; init slot 12 is its own notification cap), but the
  kernel revoke body cascades over the CDT subtree: refusal branch
  now revokes the init-local request parent, sweeping the minted
  shell slot-12 child (parent cap swept too, plan terminally
  Fallback, fail-closed direction only). Pinned in
  lane8_wave41_proc_pins.rs (parent-revoke cascade host pins).
- Lane4 linuxboot40 retry (024442261): boot-params minimum page
  length (612 accept / 611 refuse), gate precedence, zero-GPA
  accepts pinned in lane8_wave41_linux_pins.rs. No defect found.
Final wave41 gates: r01a 2225 passed 0 failed 19 ignored; vfs 1423;
shared 142; kernel 12520864 B unchanged; init 413184 B sha256
73b1f907... (same size as pre-Lane3 build, new hash). All 9 lanes
accounted: 8 merged, Lane9 green with no commit by design.

## Wave 42 (deadline run, integrated + pushed)

Base 019465fad (wave41 pushed). All 9 lanes delivered first try.
No production code changed this wave (init/kernel sources identical
to wave41 tip); tests, pins and specs only.

- Lane1 shell40 (adb0eecbd): cat wiring STOP, honest. cat sends only
  Open and discards the reply; the Open handle is dropped by the
  receiver and the send door cannot express handle+count, so a Read
  cannot be framed today. Spec recorded in lane8_wave42_cat_pins.rs:
  Decoded gains Open handle, send door gains handle+aux0, cat runs
  Open-Read-Close with EOF rule, prints drained bytes verbatim.
- Lane2 vfs40 (4462f01b3): in-process queue exchange test for the
  full Read data leg (known bytes reply-then-trailer). vfs 1423->1424.
- Lane3 proc41 (481196f19): F1 readiness step table S1-S8: all PROVEN
  except S2 capacity UNPROVEN and S4 not-minimal. Implementation must
  bundle reply-retype move + server-root mints + R8 configure + slot
  renumber next wave. Spec/pins only.
- Lane4 linuxboot41 (114d2ce80): boot-params protocol-exact accept
  (0x020a), only-five-fields census, unaligned sub-slice, cmdline
  gate precedence pins.
- Lane5 bridge41 (981daafb9): vb_decide ack-gate dominance on forged
  full table + export-mint counter floor. Shared 142->144.
- Lane6 boot41 (51f735955): serial +4 grant-refusal sequences
  (partial-grant revoke silence, grant-then-readiness-refusal).
  Suite 59->63.
- Lane7 sec40 (e9ede8c88): adversarial review of wave41 trailer
  drain + parent-revoke cleanup: every safety claim VERIFIED by
  body inspection + 8 pins; residuals are liveness-only, no defect.
- Lane8 verify41 (f226d39b4): wave42 census pins (trailer consts,
  grant-arm cnode_revoke=1, decode_data=1, data_len construction).
- Lane9 ci40: no commit (by design); fixtures green at base; disk
  reclaim candidates listed (8.4G cargo incremental cache path is
  the dominant safe reclaim).
- Integrator flips: serial 59->63, vb 142->144, ack set/clear
  census 1->2 in lane8_wave14 (prod arm + wave42 test forge).

Architect gates on integrated tip (all green):
- r01a full: 2253 passed, 0 failed, 19 ignored (+ 19 doctests)
- veridian-vfs-proto --lib: 1424 passed, 0 failed
- shared vb_decide: 144 passed, 0 failed
- check-abi-freeze rc0, check-cspace-slots rc0, check-inv-sym-parity rc0
- fixtures: first-boot 62, s10 29, phase4-esp 76, serial markers OK (63)
- kernel ELF 12520864 B and init 413184 B sha256 73b1f907... unchanged
  (zero production source changes in wave42, verified by diff)
- D1 pin MATCH e4af856c...; ESP pin match

Status remains TESTED only. Nothing BOOTED on solo-integration;
QEMU absent on this host. Disk critical: 1.6G free (99%).
Next: cat Open-handle plumbing (Lane1 spec), F1 bundled
implementation (Lane3 table), QEMU install + first real boot.

## Wave 43 (final deadline run, integrated + pushed)

Base c2a9dd337 (wave42 pushed). All 9 lanes delivered. Disk
reclaimed before launch (cargo incremental cache removed, ~11G free).

- Lane1 shell41 (4bae1b198 prod + f3762563f pins): cat content
  wiring LANDED. Decoded gains open_handle (Open+Ok payload parse,
  INVALID zero rejects fail-closed); send door takes handle+aux0
  (ls unchanged zero/zero; cat Open keeps RDONLY aux0, Read frames
  handle+4096 count, Close drains its reply); cat loops Read until
  short/zero data_len and prints bytes verbatim via shell_write_char;
  any pre-print failure keeps the conditional notice byte-identical.
  Residual (Lane7): no numeric loop bound is body-derivable; a
  dishonest always-full server would loop (in-kernel server task).
- Lane2 vfs41 (b93b497dd): handle payload roundtrip + multi-Read EOF
  queue tests. vfs 1424->1426.
- Lane3 proc42 (b37a66f55): F1 S2 capacity PROVEN for renumbered
  shape (serve needs 2 local slots; radix 4..12, min node 16 slots;
  unrenumbered 2102 would force radix 12 = kernel max, zero headroom).
  Fail-closed refusal mapping pinned. Implementation still future.
- Lane4 linuxboot42 (281ee47bc): ACPI checksum/length/reserved-zero
  whole-table censuses pinned. No defect.
- Lane5 bridge42 (cd8811fcc): vb_decide counter MAX-1 exact-advance
  cells +2. Shared 144->146. Ack-site delta zero (verified).
- Lane6 boot42 (b85c76a26): serial +3 shell-door notice tests. 63->66.
- Lane7 sec41 (6dfa8ce65): cat spec steps verified pre-implementation
  (a CONFIRMED, b CONFIRMED-CONDITIONAL RDONLY, c PARTIAL bound
  refuted, d CONFIRMED verbatim sink, e CONFIRMED-CONDITIONAL).
- Lane8 verify42 (145b63194): pre-implementation census pins at base.
- Lane9 ci41: no commit by design; fixtures green at base.
- Integrator flips: vb 144->146, serial 63->66, wave43 census/sec
  pins flipped to landed cat shape (try_send 5, Decoded{ 5,
  qualified 4, naming 9, shell_write_char 14, open_handle 7,
  cat printed gate 3), serial door literals to 4-arg sends.

Architect gates on integrated tip (all green):
- r01a full: 2270 passed, 0 failed, 19 ignored
- veridian-vfs-proto --lib: 1426 passed, 0 failed
- shared vb_decide: 146 passed, 0 failed
- check-abi-freeze rc0, check-cspace-slots rc0, check-inv-sym-parity rc0
- fixtures: first-boot 62, s10 29, phase4-esp 76, serial markers OK (66)
- kernel ELF: 12520864 B unchanged (zero kernel/src changes wave43)
- init: 413184 B sha256 bd3a159e... (wave42: 73b1f907...)
- D1 pin MATCH e4af856c...; ESP pin match

Status remains TESTED only. Nothing BOOTED or INTERACTIVELY
VALIDATED on solo-integration; QEMU absent on this host. The guest
cat path is now wired end-to-end at source level (Open handle,
Read loop, trailer drain, verbatim print) but has never executed
in a guest. Next: install QEMU (user sudo), first real boot, then
F1 bundled implementation.

## Wave 44 (final short run, integrated locally)

Base 632ae66b5 (wave43 pushed). All nine lanes delivered; Lane 9
made no commit because fixtures were already correct at base. No
production source changed in this wave; changes are tests and pins.

- Lane1 shell42 (beac07893): cat error-path pins. A failure after
  the first printed byte suppresses the conditional notice; an
  empty file still fires it; Close is attempted only after a valid
  Open. No body-proven defect found.
- Lane2 vfs42 (3973b5524): queue Open-Read-short-Close lifecycle
  test, including refused Read on a closed handle and refused Open
  of a missing path. VFS tests 1426 -> 1427.
- Lane3 proc43 (d428c1c69): F1 S4 sequencing proven for the bundled
  shape: reply and server-root retypes before mints, mints before
  CONFIGURE, CONFIGURE before START. Current-tree order is pinned
  as a must-flip census for the implementation wave.
- Lane4 linuxboot43 (cb5baf67a): ACPI placement one-byte edges,
  kernel-before-initramfs gate precedence, and the E820 reserved
  window [0x90000, 0x100000) pinned. No defect found.
- Lane5 bridge43 (1e32eb1bc): VB1 export-mint floor and MAX-1
  standing-through-detach cells. Shared tests 146 -> 148.
- Lane6 boot43 (7148de9e3): serial cat-success silence assertions
  and Read/Close send literals. Suite stays 66 tests.
- Lane7 sec42 (bd4b2b22d): post-hoc adversarial cat review pins;
  six filtered pins pass. Evidence payload was spilled in the
  workflow result, but the commit and diff were inspected here.
- Lane8 verify43 (c3bcf7503): wave44 cat, send, handle and printed
  gate census pins.
- Lane9 ci42: no commit by design; fixtures green at base.
- Integrator flips: VB census 146 -> 148 and baseline derivations
  updated to 148 - 24 = 124.

Architect gates on the integrated tip (all green):
- r01a full: 2291 passed, 0 failed, 19 ignored, plus 19 doctests
- veridian-vfs-proto --lib: 1427 passed, 0 failed
- shared vb_decide: 148 passed, 0 failed
- ABI freeze, cspace slots and invariant-symbol parity: rc0
- Fixtures: first-boot 62, s10 29, phase4-esp 76, serial OK (66)
- Kernel ELF: 12520864 B, unchanged
- Init: 413184 B, sha256 bd3a159e..., unchanged
- D1 pin MATCH e4af856c...; ESP pin match

Status remains TESTED only. Nothing on solo-integration is BOOTED
or INTERACTIVELY VALIDATED; QEMU is absent on this host. Next steps
after this session: install QEMU/OVMF with user sudo, perform the
first real boot, then implement F1 as one bundled change.

### Wave 45 (final short run, merged+pushed)

All 9 lanes delivered, tests/pins/spec only (ZERO production files changed vs wave44: init/kernel/libveridian diff empty). Lane 1 (7 shell-door pins + write-door spec (a)-(f)), Lane 2 (1 queue write roundtrip), Lane 3 (F1 S3 landing pins: root slot 2103 `CPTR_VFS_SERVER_CSPACE_ROOT`, locals 1 recv READ / 2 send WRITE badge 0, serve renumber target), Lane 4 (4 Linux GPA-ordering pins, no defect), Lane 5 (2 vb forged-dirty correlation grids), Lane 6 (serial 66->69 write-error notices), Lane 7 (4 door-census pins, NO DEFECT: shell read-only by construction), Lane 8 (3 census pins), Lane 9 (clean no-commit, fixtures green at base). Integrator flips: vb 148->150 (derivations 150-26=124), serial 66->69.

Architect-verified gates on integrated tip: r01a 2314 passed / 0 failed / 19 ignored; vfs-core 1428; shared vb_decide 150; abi-freeze/slots/inv-sym PASS; fixtures 62+29+76+serial69 PASS. Kernel/init/D1/ESP pins carry over unchanged (no production diff). 2 lib.rs unions.

Status remains TESTED at most; nothing BOOTED (QEMU still absent, user sudo install pending).

### Wave 46 (F1 LANDED, merged+pushed)

Lane 3 implemented F1, the last open sec37 item: the VFS server task now runs under its own dedicated cspace root. `CPTR_VFS_SERVER_CSPACE_ROOT=2103` (init slot, radix 6) in vfs_boot.rs; SpawnTask order is reply-parent retype + server-root retype < mint 2101 READ badge0 -> server-local 1 (VFS_SERVER_RECV_SLOT) < mint 2102 WRITE badge0 -> server-local 2 (VFS_SERVER_SEND_SLOT) < tcb_configure with R8=root, vspace 0 < start, one short-circuit fail-closed chain (any refusal -> Fallback(SpawnTask), never configured half-built). GrantShellCap unchanged except the reply retype moved out (spawn guarantees the parent exists); serve loop renumbered to locals 1/2 and no longer touches 2100/2101/2102 or bootstrap slot 1. Radix 6 = dedicated-root precedent (kernel bounds [4..12]).

Other lanes: L1 grant baseline pins, L2 integrated serve-path Write tests (+2), L4 Linux composed layout matrix (5), L5 vb BYE family (+5), L6 boot-order pins, L7 configure census (DENY single-zero-root: 10 zero sites / 7 TCBs post-F1), L8 F1 census pins, L9 clean (fixtures green, QEMU still absent). Integrator flips: vb 150->155 (derivations 155-31=124), vfs 1428->1430, wave38 guest-Write-refuse census 1->2, wave46 sec/census/boot/shell pins to post-F1 shape, serial wave41 grant literals to spawn/grant shape.

Architect-verified gates on integrated tip: r01a 2342 passed / 0 failed / 19 ignored; vfs-core 1430; shared vb_decide 155; abi-freeze/slots/inv-sym PASS; fixtures 62+29+76+serial69 PASS; init rebuilt canonical 413184 B sha256 228c4b88... (new, F1 code); kernel ELF 12520864 B unchanged (no kernel diff); D1 double-build e4af856c... MATCH 8388608 B; ESP pin carries over (no agent payload source changed). Production diff vs wave45: init/src/main.rs + init/src/vfs_boot.rs only (plus test-only vb/vfs additions).

Status remains TESTED at most; nothing BOOTED (QEMU still absent, user sudo install pending). F1 runtime legs (untyped/pool headroom at boot instant, refusal paths) are code-proven only, guest-unobserved.
