# PLAN-PHASE2-IMPL — Phase 2: Platform & Broker Merge (ultrathink planner record)

- **Campaign:** PHASE 2 — PLATFORM & BROKER MERGE (directive: P0 sandbox artifact intake + Phase 2 implementation order)
- **Planner date:** 2026-08-15 · **Plan status:** step-commit S1 (this document) precedes all code commits
- **Branch:** `phase2-platform-broker` · **Base (Phase 1 closure):** `8fcb32fcbda877603ff27b4bbd9a9cc8e3c00157`
- **Worktree (WSL):** `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration`
- **MAIN repo (WSL):** `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os` (master @ `c63927e9c89fafd6459b513454129693ce4eff02`)
- **Seals (must resolve identically in both repos, every gate):**
  `refs/seals/r02b-i3b-head` = `4d69764b517be78eac1305c93c4fa8737abf8f5a` ·
  `refs/seals/r02b-i3ar2-evidence` = `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f`
- **Intake path:** PATH A (artifacts present) — sealed `PHASE2_SANDBOX_BASELINE` 2026-08-14,
  record: `veridian-os-phase2-verification/intake/PHASE2-SANDBOX-BASELINE.md` + `INTAKE-SEAL.sha256`.
  Path B (MASTER-HANDOFF-DIVERGENCE-1) is **NOT triggered**: the Phase 2 verification verdict's
  "sandbox sources absent" (PC-1/§3.1) was a scratch-bounded search miss — all five sandbox repos
  live at top-level `~/` on this host and passed zero-trust intake.

---

## 0. Verified state at planning time (2026-08-15, live re-check)

| Fact | Value | Evidence |
|---|---|---|
| Worktree branch/HEAD | `phase2-platform-broker` @ `8fcb32fcbda877603ff27b4bbd9a9cc8e3c00157` | `git rev-parse` in $WT (WSL) |
| Worktree porcelain | `0` lines | `git status --porcelain \| wc -l` |
| Commits since closure | `0` (this plan is commit #1) | `git rev-list --count 8fcb32f..HEAD` |
| Seals | resolve to pinned hashes, both repos | `git rev-parse refs/seals/...` |
| Frozen branch | `frozen/phase4-inflight` @ `0956f7229b19813e8000e05fa6ece3698e1814a3`, single non-merge commit, NOT ancestor of master | verdict §1.5 |
| Sandbox seals | PM `EVIDENCE_SEAL.sha256` 0 bad lines; DB `evidence/DB-FINAL-SEAL.sha256` 0 bad lines | `sha256sum -c` re-run 2026-08-15 |
| Toolchain (WSL Ubuntu) | rust `1.99.0-nightly (11177f2235 2026-08-02)` (pinned by `rust-toolchain.toml`), QEMU `10.2.1` (KVM), `cargo-fuzz 0.13.2` | `--version` re-run 2026-08-15 |
| HOOK-INFRA-1 | **CLOSED (false alarm)** — `require-plan.sh` (383 B) + `require-approved.sh` (305 B) at user-level `~/.claude/hooks/`, wired by `~/.claude/settings.local.json` (PreToolUse Write\|Edit → require-plan; Stop → require-approved) | intake §2; files verified present 2026-08-15 |
| Host test baseline | `226 passed; 0 failed; 0 ignored` | `s05-host-tests.log` (verdict §8.1) |
| Kernel fuzz dir | `kernel/tests/r02bi3ar2-fuzz/fuzz/` (libfuzzer-sys `=0.4.13`; targets `word_classifier`, `op_sequence`, `madt_normalize`) | verdict §9.1 |
| Wiring anchors | `kernel/src/main.rs:482` `r02bi1_freeze_topology(&topology)` · `:493` fn body · `:523` `model::select_bootstrap_topology` | grep 2026-08-15 |

All git operations for this campaign run **from WSL** against `/mnt/c/...` paths (worktree `.git`
pointer is WSL-registered; Windows Git reports "not a git repository (NULL)" — expected, not damage).
The `prunable` flag on `git worktree list` under Windows Git is a path-registration artifact only.

## 1. Sealed sandbox baseline (adaptation sources — PATH A)

| Repo | Branch | HEAD (full) | Intake result |
|---|---|---|---|
| `~/veridian-platform-model-sandbox` | `platform-model-p0p1` | `9ebc6700944e100526195cfb71a94268105a908d` | PASS — build rc=0; 268 tests; 4×90 s fuzz, 0 crashes |
| `~/veridian-device-broker-sandbox` | `master` | `143fb827235bb1b897205ffa5b93385bcb2f25f7` | PASS — build rc=0; 3 tests (1 ign); 3×90 s fuzz, 0 crashes |
| `~/veridian-virtio-core-sandbox` | `main` | `11b09fe335bf0b47ebd00b7849f95c634feb2f74` | PASS — 569 tests; deterministic replay ok (reference only this phase) |
| `~/veridian-dma-domain-sandbox` | `main` | `82cea5498371193527c5a23bf9c6393ea20f0b46` | PASS — 468 tests; 9×90 s fuzz, 0 crashes (reference only this phase) |
| `~/veridian-component-manifest-sandbox` | `main` | `5d3c1a46e034f3c3dd56b0ce53b228edd023d382` | PASS w/ note (out of scope this phase) |

Port order is forced by the dependency graph: `device-broker-core` has path deps on
`veridian-platform-model` (+ dma-domain/virtio crates, type-level only) ⇒ **Platform Model first,
Device Broker second** (matches PC-1/PC-2 and intake §1.2 note).

## 2. Merge map (sandbox → kernel) — expand and freeze as deliverable D2 before porting

| # | Sandbox source | Kernel destination (adapted) | Adaptation notes |
|---|---|---|---|
| M1 | `veridian-platform-model/src/{error,id,node,attributes,graph,builder,canonical,device_tree,interrupt,memory,topology,relation,query,validation,provenance}.rs` | `kernel/src/platform/` (module tree mirroring sandbox) | Keep: `no_std`, `forbid(unsafe_code)` (module-level in kernel), zero heap, compile-time fixed capacity, deterministic canonicalization, explicit errors, portable ids (no `usize` in data model), typed `NodeId` w/ generation. Kernel error/log conventions adapted at boundaries only. |
| M2 | `veridian-platform-model/src/synthetic/` (fixtures) | `kernel/tests/phase2/fixtures/` (test-only) | Never compiled into kernel image. |
| M3 | canonical snapshot (`src/canonical.rs`) + builder freeze path | `kernel/src/platform/manifest.rs` — `PlatformManifest` | Post-construction immutability proof: builder consumed **by value** at freeze; all manifest fields private; no `&mut` surface; typestate `Frozen`; negative compile/API audit test (D5). |
| M4 | `device-broker-core/src/lib.rs` (619 lines) | `kernel/src/platform/broker/{mod,error,lifecycle,session,registry,broker}.rs` | Preserve typestates `Unprovisioned/Provisioned/Bound/Active/Failed/Revoked`, `DriverSession` (+ `Drop` bomb), `DriverRegistry`, `DeviceBroker<'a>`, `ResourceBundle<const MAX_RANGES>`, `HardwareSignature`, `BrokerError`. Split for kernel file conventions — no semantic edits. |
| M5 | DB cross-sandbox **type-level** deps: `dma_domain_types::{DeviceAttachment*, DmaDomain*}`, `veridian_virtio_dma_integration::DmaDomainAuthority`, `virtio_core::MemoryDomainId` | `kernel/src/platform/broker/authority.rs` — kernel-native adapter types | Pure newtypes/enums aligned with sealed Phase 1 `iommu::DmaDomainState` semantics (Blocked/ReadOnlyProbe/GuestCandidate fail-closed). **No DMA-domain/VirtIO crate ports this phase** (directive minimum = PM+DB); no hardware behavior, no `write_volatile`, no new `iommu-program` exposure. IOMMU stays dry-run. |
| M6 | `crates/platform-fuzz` targets `pm4_manifest_fuzz` (and `pm2/pm3` patterns) + `crates/device-broker-fuzz` targets `db1_broker_provisioning_fuzz`, `db2_lifecycle_fuzz`, `db3_registry_fuzz` | `kernel/tests/phase2-fuzz/fuzz/fuzz_targets/{platform_manifest_fuzz,broker_provisioning_fuzz,broker_lifecycle_fuzz}.rs` | Genuine libfuzzer-sys (`=0.4.13` pin) `fuzz_target!` stanzas; retargeted imports to kernel modules. |
| M7 | — (new wiring) | `kernel/src/main.rs` extension of `r02bi1_freeze_topology` (anchor `:493`) | After existing `model::select_bootstrap_topology` (`:523`) freeze, build `PlatformGraph` from parsed MADT `PlatformTopology` → canonicalize → `PlatformManifest` → hand to `DeviceBroker` init **before** user-space launch. Existing Phase 1 behavior and topology vectors must remain byte-compatible (golden tests D6). |

D2 deliverable: `kernel/docs/phase2/MERGE-MAP.md` committing the table above with per-file
`diff -u sandbox kernel` adaptation diffs and a written justification per non-mechanical change
(**adapt, do not rewrite** — PC-4).

## 3. Non-negotiable invariants (every step-commit re-asserts)

1. `cargo build -p veridian-kernel --target x86_64-unknown-none` exit 0 — default AND `--features r02b-i3ar2-linearizable`.
2. Ported model/broker code: `#![no_std]`, module-level `#![forbid(unsafe_code)]`, zero heap (`heapless::Vec`/static only) in core init paths.
3. No new `unsafe` anywhere in the Phase 2 delta (sealed exceptions: none exist, so zero).
4. `AP_ONLINE_TIMEOUT = 250_000` µs unchanged (`kernel/src/smp.rs`); if the S3 hygiene commit reformats the file, re-record its sha256 in the evidence manifest and re-verify the constant and boot matrix.
5. IOMMU remains dry-run: `map_iova`/`unmap_iova`/`flush_iotlb` untouched; no VT-d/AMD-Vi/DMAR/IVRS hardware realization; no `iommu-program` gating changes.
6. Seals `4d69764...`/`552c5e7...` resolve unchanged in MAIN and $WT at every gate; `frozen/phase4-inflight` stays a single non-merge commit, not an ancestor of master.
7. No Phase 3/4 work of any kind; no edits to sealed Phase 1 evidence (`kernel/logs/ws4/closure/**`, `MANIFEST.sha256` 105 entries stay valid); `.serena` stays excluded/untracked.
8. Sealed Phase 1 ledger (`kernel/logs/ws4/closure/LEDGER.md`) is **not edited** — Phase 2 records go to a new `kernel/logs/phase2/LEDGER-PHASE2.md` (LEDGER-HYGIENE-1 remains an architect decision; HOOK-INFRA-2 recorded there as follow-up; DANGLING-13 commits never pruned).
9. One commit per plan step; no bundled unrelated changes (HUNT-7 discipline).
10. All evidence hashes full-length; raw logs + `MANIFEST.sha256` committed.

## 4. Step sequence (each = one commit; order is binding)

| Step | Deliverable | Acceptance (gate before next step) | PC trace |
|---|---|---|---|
| S1 | **This plan** (`PLAN-PHASE2-IMPL.md`) committed on `phase2-platform-broker` | commit exists; branch parent = `8fcb32f`; porcelain 0 | PC-2 |
| S2 | `kernel/docs/phase2/{PHASE2-SANDBOX-PROVENANCE,MERGE-MAP}.md` — provenance (repo, branch, full HEAD, seal names, intake reference) + frozen merge map (§2) with per-file adaptation diffs | docs committed; every M-row has file-level mapping; provenance HEADs match §1 | PC-1, PC-4 |
| S3 | Hygiene baseline: single dedicated `cargo fmt` commit under pinned nightly `11177f2235` (fixes the 59 inherited diff sites) | `cargo fmt --check` exit 0 tree-wide; both no_std builds exit 0; host suite still 226/0; `AP_ONLINE_TIMEOUT` constant re-verified; smp.rs sha re-recorded | PC-10 (fmt half) |
| S4 | Port Platform Model → `kernel/src/platform/` (M1, M3) | builds both profiles exit 0; ported module `forbid(unsafe_code)`; zero-heap scan clean; unit tests ported & passing | PC-5 |
| S5 | `PlatformManifest` immutability proof: freeze-by-value typestate, private fields, negative compile/API audit test `kernel/tests/phase2/manifest_immutability.rs` | proof test green; grep-audit shows no `&mut`/setter surface on manifest | PC-5 (3.3) |
| S6 | Port Device Broker → `kernel/src/platform/broker/` (M4, M5) | typestates preserved; sandbox test set ported; Drop-bomb test green; authority adapter fail-closed | PC-5 (3.4) |
| S7 | MADT→`PlatformManifestBuilder` wiring (M7) + golden tests vs sealed Phase 1 topology vectors (smp1 `mask=0x1`, smp2 `0x3`, smp4 `0xf`) + negative tests (dup APIC ids, malformed, missing MADT) | golden vectors byte-match; negatives fail closed; call-graph `main.rs → freeze → builder → manifest → broker` documented in MERGE-MAP | PC-6 (4.1–4.3) |
| S8 | Broker ownership-before-user-space proofs: deterministic ownership test, negative access test, production-path audit, init-order proof | 4 artifacts committed under `kernel/tests/phase2/` + audit doc | PC-7 (5.1–5.4) |
| S9 | Host suite accounting: ≥226 baseline + new tests table (`kernel/logs/phase2/TEST-ACCOUNTING.md`) | live `cargo test -p veridian-kernel --target x86_64-unknown-none` (host mode) ≥ 226 + N new; table reconciles exactly | PC-9 (8.1) |
| S10 | WS4-CANON-1 boot matrix on Phase 2 build: 3×smp1 + 10×smp2 + 10×smp4, `timeout_s=90`, env string in every run; raw logs + sha256 + exit codes + wall-times | 23/23 green; markers `mask=0x1/0x3/0xf` spot-checked; logs committed | PC-10 (8.2, 8.3) |
| S11 | Fuzz: retargeted harnesses (M6) built genuine libfuzzer-sys; bounded 90 s session per harness, neutral corpus copies | rc=0 each; non-zero exec/s; 0 crash/timeout artifacts; stats committed to `kernel/logs/phase2/fuzz/FUZZ-STATS-PHASE2.md` | PC-11 (9.1–9.4) |
| S12 | `tools/validate_phase2.sh` + `tools/validate_phase2.ps1`: lineage, seals, **frozen-branch integrity** (Phase 1 gate gap), porcelain, builds, invariants, boot marker table, test accounting, fuzz stats, forbidden-token scan | both run on this host exit 0; CHECK lines byte-identical bash vs PowerShell 5.1 | PC-12 (10.1–10.3) |
| S13 | Evidence hygiene: `kernel/logs/phase2/MANIFEST.sha256` (full hashes, raw logs), `LEDGER-PHASE2.md` (HOOK-INFRA-1 closed-ref, HOOK-INFRA-2 follow-up, LEDGER-HYGIENE-1 architect item, DANGLING-13 record) | `sha256sum -c` 100% OK; validator CHECK green; sealed Phase 1 manifest still 105/105 | PC-13 (11.1, 11.3) |
| S14 | Ultrathink reviewer → `REVIEW-PHASE2-IMPL.md`; refresh `.claude/APPROVED` with **explicit Phase 2 content + date** (current file is Phase 1-only, sha `81706ff5c70c52857170c2a2d46c62b0cdd61084b121508fdc60ce716a9607f8`) | reviewer loop until APPROVED; stop-hook satisfied by content, not cwd tricks | PC-14 (2.3, 2.4) |
| S15 | Submit for architect acceptance — **campaign may not self-close**; `PHASE2_VERIFIED` required from architect | architect verdict recorded | directive §6 |

## 5a. Operator conditions C-1..C-6 (binding, issued 2026-08-15 after S1)

- **C-1 (S3 GATE)** — after the fmt hygiene commit, BEFORE S4 begins:
  re-record `smp.rs` sha256 in the evidence manifest; verify `AP_ONLINE_TIMEOUT = 250_000`
  unchanged; run a WS4-CANON-1 boot spot-check 1×smp1 + 1×smp2 + 1×smp4, all green,
  logs + hashes committed. Any red run: stop, investigate, no rerun shopping.
- **C-2 (S6 GATE)** — in addition to typestate/Drop-bomb tests: token scan of the Phase 2
  diff for `write_volatile`, `unsafe`, and `iommu-program` gating changes must be clean;
  the ignored Device Broker sandbox test must be justified in TEST-ACCOUNTING.md
  (reason + risk) or un-ignored and fixed.
- **C-3 (S9 GATE)** — the 226-baseline comparison must use the SAME test invocation as the
  sealed Phase 1 baseline run; accounting table: baseline 226 + N new, zero deletions,
  zero renames without justification.
- **C-4 (S11 GATE)** — record run counts per retargeted harness; any 90 s session with
  < 1M runs is extended to 300 s or until ≥ 1M runs, whichever first;
  FUZZ-STATS-PHASE2.md commits runs, exec/s, corpus, crashes (0 required).
- **C-5 (S14 GATE)** — before refreshing `.claude/APPROVED`, snapshot the current Phase 1
  file (sha256 `81706ff5c70c52857170c2a2d46c62b0cdd61084b121508fdc60ce716a9607f8`) to
  `kernel/logs/phase2/APPROVED-PHASE1-SNAPSHOT.txt` and include it in MANIFEST.sha256.
- **C-6 (ANY STEP)** — if Cargo.lock changes (e.g. heapless): declare each new package
  name/version/checksum, prove no unrelated drift, record justification in MERGE-MAP.md.
  Root Cargo.lock drift beyond declared additions ⇒ step FAIL.

**Enforcement:** every step-commit message cites its gate results and condition compliance;
any condition violation ⇒ stop and report, no self-waiver; S15 remains architect-gated —
`PHASE2_VERIFIED` only from that authority.

## 5b. Step table gate amendments

- S3 acceptance gains: C-1 (smp.rs sha re-record, AP_ONLINE_TIMEOUT check, 3-run boot
  spot-check with committed logs+hashes; red ⇒ stop).
- S6 acceptance gains: C-2 (diff token scan clean; ignored-test disposition recorded).
- S9 acceptance gains: C-3 (identical invocation as sealed baseline; zero deletions/renames
  unless justified in the accounting table).
- S11 acceptance gains: C-4 (per-harness run counts; < 1M runs @ 90 s ⇒ extend to 300 s
  cap or 1M runs, whichever first).
- S14 ordering gains: C-5 snapshot committed and manifested BEFORE the APPROVED refresh.
- Every step gains: C-6 Cargo.lock drift check (declare or FAIL).

## 6. Risks / mitigations

- **WSL↔Windows path duality** (worktree `.git` WSL-registered): all git/build/QEMU/fuzz runs from WSL; Windows used only for file editing.
- **Broker cross-sandbox deps**: M5 restricts to type-level adapters; if a dep leaks behavior, stop and record a divergence for architect decision rather than porting DMA/VirtIO early.
- **Fmt churn on sealed files** (S3): semantics-preserving only; constant checks + full test/boot gates re-run after; revert path documented if any gate degrades (then scope fmt to Phase 2 files + waiver).
- **Boot flakiness**: 23-run matrix with per-run exit codes/wall-times; any red run → investigate before rerun; no timeout/env shopping (HUNT-6 discipline: `timeout_s=90`, `WS4-CANON-1` string, `AP_ONLINE_TIMEOUT` untouched).
- **QEMU/KVM availability drift**: verified present 2026-08-15 (QEMU 10.2.1); matrix aborts if KVM device missing — record, do not fall back to TCG silently.

## 7. FORBIDDEN (carried from intake §0 and verdict)

Rebasing Phase 2 onto `629b0af` or any seal-less commit · recreating/renaming commits · proceeding
on memory-derived hashes alone · mutating seals or `frozen/phase4-inflight` · editing sealed Phase 1
evidence or its ledger · pruning the 13 dangling commits · any Phase 3/4 work · IOMMU hardware
realization · rewriting (instead of adapting) the sealed sandbox sources · closing Phase 2 without
architect `PHASE2_VERIFIED`.

--- _Planner record ends. First code commit may follow only after S1 lands. _

---

# S7a — PMM/VMM BOOTLOADER-RESERVATION CORRECTION (operator-authorized dedicated step)

Authorized 2026-08-16 per operator directive (Option A). Completes the fault
class root-caused in kernel/logs/phase2/s7/S7-BLOCKER.md; Option B (footprint
reduction) is FORBIDDEN as resolution. This section is the planner record and
precedes all S7a code commits.

## S7a-0 — Evidence obligation resolution

Directive: commit all session-local bisect RED logs (/tmp/p2-rr/logs/**).
Finding at S7a start: WSL tmpfs recycled between sessions — ALL /tmp artifacts
(boot logs, sidecars, target dirs) are gone. Canonical surviving evidence:
- kernel/logs/phase2/s7/investigation/RED-lapic-storm.log (+ .cmd.txt) — the
  instrumented RED run with in-log PTE diagnostics (committed in 4810d92).
- S7-BLOCKER.md bisect ledger — per-run outcomes, fault addresses, RIPs,
  PTE-walk values (the full diagnostic dataset, recorded at run time).
- kernel/logs/phase2/s3/** — pre-S7 GREEN spot-checks (3 boots).
Recorded as EVIDENCE-LOSS-1 (unavoidable session recycle; no fabrication).
G3/G4 fresh runs below re-establish live reproducibility of the fixed state.

## S7a-1 — Scope decomposition (three logical commits + gates commit)

### A. BootInfo explicit reservation ranges (bootloader + shared)
- BootInfo gains `reserved_ranges: [(u64 start, u64 end); N]` + count
  (bounded const, no heap), populated by the bootloader with EVERY physical
  allocation it makes or hands off: kernel file buffer pages, boot stack,
  BootInfo frame, memory-map copy, initrd/initramfs copies, framebuffer
  storage (if allocated), and every frame produced by the boot page-table
  allocator (recorded at allocation site).
- Bootloader records at each allocate_pages/alloc_page_table call site.

### B. Kernel PMM defense in depth (mm/pmm.rs)
- init_with_reservations gains two independent subtraction passes:
  1. Explicit ranges (existing extra_reserved parameter — now fed with ALL
     BootInfo reserved ranges + stack + initrd + initramfs + kernel image).
  2. Map-label subtraction: every Usable region is clipped against EVERY
     non-Usable region in the UEFI map (overlap holes removed), so a frame
     labeled LoaderData/BootServices/RuntimeServices/Reserved/ACPI/NVS in ANY
     map entry can never enter the free pool regardless of a contradictory
     Usable entry covering it. O(regions^2), bounded (~dozens), deterministic,
     no heap — guardrail-compliant.
- Boot-time self-test `pmm::verify_reservations()` after free-list build:
  assert no free-list frame intersects any reserved range; assert no frame
  appears in two free blocks (double-add check). Fails loud at boot.
  (Canary-writes into reserved frames are deliberately NOT used: the stack/
  BootInfo/memory-map frames are LIVE at check time — writing canaries into
  them would corrupt the running kernel. The structural check plus the host
  synthetic test below prove the same invariant without the hazard; deviation
  recorded here per no-self-waive discipline.)

### C. Double-allocation audit + host synthetic test
- Audit every PMM alloc path (allocate_with_color and friends) for
  double-hand-out; document findings in ADDENDUM-PHASE1-MEM.md.
- Host test (r01a-host, #[path]-included pmms harness if compilable, else a
  faithful model): synthetic map reproducing the observed failure shape —
  Usable region 0xbefe000-0xc1ee000 overlapping live stack 0xc1e5000-0xc225000
  and a non-Usable enclave — then: exhaustive allocation of the pool asserts
  (a) zero duplicate frames, (b) zero frames from any reserved range,
  (c) free-list conservation (allocated + free == total).

## Guardrails (restated binding)
No AP_ONLINE_TIMEOUT / seals / frozen-branch / sealed-evidence changes. PMM
determinism + no heap. BUNDLE-DEV-1: the initial defensive stack-reservation
hunk lives inside S7 WIP commit 4810d92 (halt-state preservation, justified);
S7a-1B completes the class and cross-references it — no history surgery.

## Gates (stop-on-red)
G1 host suite >= 514 + new PMM/reservation tests, 0 failed, C-3 invocation.
G2 both no_std builds rc=0; fmt clean. G3 S3-style spot-check smp1/2/4 GREEN,
verifier PASS, no #PF, logs+hashes committed. G4 S7 e2e boot with genuine
install(): GREEN, [PHASE2] marker, Phase 1 masks intact, verifier PASS.
Only then S8; S10 matrix doubles as post-fix Phase 1 regression re-proof.
Any red run: stop, investigate, report.
