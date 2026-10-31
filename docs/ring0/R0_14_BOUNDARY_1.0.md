# R0.14 BOUNDARY 1.0 — the user-facing 1.0 contract

**Status:** PUBLISHED — Phase 42.4 (lane `p42/4-boundary`)

**Authority.** `PLAN-PHASE42.md` row **42.4** verbatim (the three-list
shape — supported / gated-experimental / refused-absent) + rulings
**P42-R6** (*supported = supported-under-emulation only*: the TCG-proven
legs whose evidence resolves; no Tier-1 hardware claim; LDD
supported-claims are GATED, never supported), **P42-R3** (a parked
run-ready K/HW leg never blocks 1.0 and never silently upgrades — every
K/HW leg lives here with class + park location), **P42-R1**
(evidence-only — every cell resolves a log/pin/doc cite or names its
park), **P42-R7** (lane discipline) — and the
`TRACK-U-NATIVE-USERLAND.md` §6 consolidated-limitations row this
document owns ("no consolidated user-facing 'what works / what doesn't'"
— this is that row's owner).

**Base.** `hoplite/parion-f1e092d0` — branch cut @ `e0173081` ("merge
p42/2-tcb"; the 42.1 gate audit `0da5006`, the 42.2 TCB statement
`e0173081`, and the 39.2-corr corrective `b6dfa430` all landed). In
flight at branch state: **G-corr-3** (the REVISE corrective) and
**42.3** (`tools/release.sh`, `RELEASE-1.0*`, `MANIFEST.sha256` absent at
HEAD) — recorded verbatim, never pre-staged; this lane touches none of
their never-touch sets.

## 1. What this document is

The user-facing contract for VeridianOS 1.0 — the consolidated answer
to "what works, what is gated, and what was deliberately never built".
Every claim below is a table cell with a resolvable cite: a log file, a
pin series, a doc, or a named park location. Where the prose and a cite
disagree, the cite wins — resolve them, do not trust the prose.

**"Supported" means supported-under-emulation (P42-R6, verbatim).** The
only live evidence column this project has ever produced is
QEMU-TCG (`-accel tcg -cpu max`, `-smp 1`) plus host-side pins. No K
leg has run — there is no KVM on the evidence box; no hardware leg has
run — the silicon campaigns are user-provisioned (DQ-RM-6). A claim
reading "supported" in this document means *demonstrated end-to-end
under emulation, in the recorded boot/session shape, with the named
bounds carried verbatim* — never a hardware, performance, or SMP claim.

## 2. The cell grammar + evidence classes

Each cell in §3/§4/§5 carries: an id (`S-*`/`G-*`/`R-*`), the claim or
subject, its evidence as `path :: needle` pairs (a pin reads the file at
`path` and asserts it contains `needle`), and its class. Evidence
classes are the matrix's own (`R0_13_PLATFORM_MATRIX.md` §3):

- **T** — TCG emulated-evidence: a recorded QEMU-TCG run's marker/log
  chain. Never hardware.
- **H** — host pin: a host-side test/pin/model cell.
- **K** — nested-KVM gated: authored run-ready, never executed; class
  owner = the user (DQ-RM-6 provisioning).
- **HW** — bare-metal gated: the hardware campaign legs; same owner.
- **HV** — H-verified contract parity: an authored model/contract twin
  (e.g. the VMX decode-parity harness); parity, not execution.
- **named** — a recorded divergence/absence verdict.
- **no vendor twin** — a leg whose subject only exists on one vendor.

Dispositions used in §4 follow the audit's §5 table: **open** (live work
ahead), **in flight** (a lane owns it now), **named bound** (honest
limit, no work scheduled), **record-only** (discharged — kept for the
trail).

## 3. SUPPORTED — under-emulation only

Six cells. Every cite resolves; the named bounds ride inside the cells
that own them.

| id | what 1.0 supports (under emulation) | evidence — resolve it | class |
| --- | --- | --- | --- |
| **S-1** | **The TCG-proven boot chain** — one scripted serial session boots the whole declared userland end-to-end: OVMF → kernel → init → the manifest's domains → a live `veridian>` prompt. Machine shape verbatim: `q35` + `intel-iommu` (`intremap=on`) + `virtio-blk-pci` (`iommu_platform=on`) + COM1 on a `-chardev pipe` pair, `-accel tcg -cpu max`, `-smp 1`, RAM profile 256–512 MiB. Designed exit = the outer `timeout` (status 124 expected). | `kernel/logs/solo-integration/track-u10.cmd.txt` :: `iter1_marker_chains=all_present_in_order` · `command=qemu-system-x86_64 -accel tcg -cpu max -machine q35 -m 256M -smp 1` · `iommu_device=intel-iommu,intremap=on` · `virtio-blk-pci,drive=testdrv` · `iter1_exit_status=124` · `exit_status=0` — the recorded QEMU line itself carries the shape. `kernel/logs/solo-integration/track-u11.cmd.txt` :: `iter1_marker_chains=all_present_in_order` — second boot, same verdict. `tools/run-userland-tcg.sh` :: `TCG fixture is pinned to -smp 1` · `intel-iommu` · `virtio-blk-pci` · `pipe,id=com1`. The 512 MiB shape (the ASSIST staging profile): `kernel/logs/g8b/logs/g7-instruct-tcg.cmd.txt` :: `qemu-system-x86_64 -accel tcg -cpu max -machine q35 -m 512M -smp 1`. `docs/QUICKSTART.md` :: `accel tcg -cpu max` · the honest-boundary section verbatim. | T |
| **S-2** | **The Track-U service domains + shell + programs** — the manifest's member set (18 members at HEAD) spawns at boot and serves on the D3 wire: `init` (pm-owner) + services `registry`, `virtio_blk_driver`, `vfs_server`, `tmpfs`, `console`, `shell`, `assistant` (optional member) + programs `hello`, `bye`, `filereader`, `fetch`, `ask`, `bench`, `bulkread`, `fsbind`, `fsprobe`, `pmprobe` (spawnable via `run <name>`). Shell commands evidence verbatim: help/ls/cat/stat/tail/write/append/rm/ask/run/kill/status/ps/domains/mounts/hello/quit; typed refusals (`read-only`, `no-such-program`, `not-found`) are contract answers, never crashes. | `manifest/userland.toml` :: `schema = "userland-1"` · `name = "init"` · `name = "registry"` · `name = "virtio_blk_driver"` · `name = "vfs_server"` · `name = "tmpfs"` · `name = "console"` · `name = "shell"` · `name = "assistant"` · `optional = "yes"` · `name = "hello"` · `name = "bye"` · `name = "filereader"` · `name = "fetch"` · `name = "ask"` · `name = "bench"` · `name = "bulkread"` · `name = "fsbind"` · `name = "fsprobe"` · `name = "pmprobe"` — all 18 member rows resolve. `kernel/logs/solo-integration/track-u10.cmd.txt` :: `[SHELL] ls ns=vfs` · `[SHELL] ls ns=tmpfs` · `VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk` · `[FETCH] ns=vfs path=hello.txt bytes=56` · `[ASK] emitted=` · `[SHELL] ask sid=` · `[SHELL] ask done bytes=` · `[BENCH] iters=4096` · `no-such-program` · `not-found` · `read-only` · `killed pid=` · `bands used=` · `iter1_spawned_run_count=6` · `iter1_manifest_member_count=14` · `iter1_tar_member_count=13` — the u10 member set verbatim (the manifest has since grown; the count cell records the u10-era 14/13). `kernel/logs/solo-integration/track-u12.cmd.txt` :: `iter1_marker_chains=all_present_in_order` — the u12 bulk-read band. `kernel/logs/track-u-corr2/track-u-corr2.cmd.txt` :: `[PMPROBE] alive` · `[FSBIND] bound` — the u-corr2 lease/dead-epoch bands (fsbind/fsprobe/pmprobe). | T |
| **S-3** | **The capability / IPC / MM / scheduler machinery at host-model + TCG evidence classes** — capability rights/revoke/identity (CAP-001/002/003), endpoint rendezvous + CALL/REPLY_RECV + cap transfer (IPC-001/002/003), scheduler placement (SCHED-001/002), vspace/W^X + shootdown-ACK (MM-001/002). The honest state is the audit's §4 cross-check verbatim — including its lacunae: live SMP races never executed (IPC-002), never adversarially audited (SCHED-001/002), negative-ELF tests absent (MM-001), shootdown bounded to 4 CPUs (`MAX_ONLINE_TLB_CPUS`), DMA-001 software-model / DMA-002 mechanism-exercised (its K-carried halves live in §4). | `docs/ring0/R0_14_GATE_AUDIT.md` :: `CAP-001` · `IPC-002` · `SCHED-001` · `MM-002` · `discharged-with-evidence` · `bounded 4-CPU` · `model-only — K-carried` — the fourteen rows each name their asserting pin series or their lacuna verbatim. `docs/ring0/KERNEL_INVARIANTS.md` :: `CAP-001` · `IPC-001` · `SCHED-002` · `MM-001` · `DMA-002`. The asserting pins themselves are in-tree and green: `kernel/tests/r01a-host/src/lib.rs` :: `cdt_revoke_invalidates_descendants_and_stale_nodes` · `ipc_rendezvous_interleavings_are_fifo_and_leave_no_queue_membership` · `scheduler_placement_state_machine_rejects_duplicate_and_invalid_transitions` · `tlb_target_selection_covers_empty_local_remote_and_inconsistent_masks` — and its `#[path]` anchors compile the real `src/cap/cdt.rs`, `src/cap/space.rs`, `src/ipc/endpoint.rs` modules into the harness. `kernel/logs/solo-integration/track-u10.cmd.txt` :: `platform claim minted` · `console epoch released` — the boot exercises the machinery end-to-end. | H + T |
| **S-4** | **The emulated-VT-d attach/detach lifecycle** — on QEMU's `intel-iommu` device: the §5.1/§6.5 door chain (release-inside-door composition → context re-program → `attach=Ok` → `detach=Ok`), typed refusals on out-of-order legs (`attach refused`, `quiesce refused` — refuse-not-sever), the `intremap=0` IRTE gate refusing `rc=…f9` pre-drain byte-identically, **and the fault→quarantine→containment chain** — a forced translation fault delivers the FRCD record, flips `Active → Quarantined` with `containment_confirmed=true`, and the gen-2 teardown legs reclaim the domain verbatim. The authored-IRTE / MSI-X arms under `intremap=1` ride the same emulated backend (r41-3 `ir1` cells; arm attempted verbatim, delivery never claimed). | `kernel/logs/r34-3/ptvblk/intremap-1/cmd.txt` :: `[P34-RELEASE] bdf=0000:00:03.0 old_did=2 new_did=0` · `context programmed bdf=0000:00:03.0 did=3` · `[vmm_smoke] pt vblk attach=Ok` · `[vmm_smoke] pt vblk detach=Ok` · `pt attach refused Door rc=0xfffffffffffffff8` · `iter1_p34_verdict=attach_ok`. `kernel/logs/r37-2/ptvblk-ir1/r37-2-pttcg.cmd.txt` :: `[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3) domain=2 class=Translation reason=0x0106 iova=0x8400000` · `[P37-FAULT] quarantine domain=2 did=Some(3) containment_confirmed=true` · `lifecycle Active -> Quarantined fault_count=1 containment_confirmed=true` · `pt fault detach=Ok` · `pt fault quiesce refused` · `pt fault settle quiesce refused` · `iter1_p37_verdict=recorded` · `iter1_marker_chains=present_in_order`. `kernel/logs/r41-3/ptvblk-ir1/r38-2-pttcg.cmd.txt` :: `iter1_marker_chains=present_in_order` · `iter1_p35_verdict=attach_ok` · `iter1_p37_verdict=recorded` — the grid's ir1 cell (authored-IRTE + MSI-X table-write legs). `docs/ring0/IOMMU_STATE.md` :: `Implemented — TCG-proven end-to-end no backend VT-d emulado (Phase 37)`. `kernel/tests/r01a-host/src/r06_iommu_b1.rs` :: `BDF_COVERED` — the 19-pin host surface. | T (+H) |
| **S-5** | **The ASSIST service at its evidenced model class** — the claims-free `assistant` domain loads a real GGUF from the staged grant and answers prompts end-to-end under TCG: encode → generate → detokenize → TOKEN pull, byte-exact vs the host-pinned stream, at the **stories260k-class** (~300 K-param real llama-arch model, `assist_engine/fixtures/stories260k.gguf`). The wire contract is ASSIST v1/v2 (closed op alphabet, typed refusals, bounded sessions, SAVE/RESUME transcript persistence on the ordinary tmpfs write path); the client-executed **tool machinery is proven end-to-end** (closed verb alphabet, budget, typed refusals, splice) — on the scripted emitter sharing the production path. **The honest bound, verbatim:** the staged stories260k-class model **emits prose** — it never produces a well-formed tool tag (`TOOL_LIVE tag=prose` on every live leg — BOUND-RECORDED, never faked); a real emission grounding remains future-model work. The 135M-class staging evidence exists but is bounded (G-9). | `kernel/logs/solo-integration/track-u10.cmd.txt` :: `[ASK] emitted=` · `[SHELL] ask sid=` · `[SHELL] ask done bytes=` — real tokens off the staged model. `kernel/logs/solo-integration/ai-g11.cmd.txt` :: `TOOL_CALL` · `TOOL_EXEC` · `TOOL_BUDGET` · `TOOL_LIVE tag=prose` · `save bytes=` — the machinery green, the bound recorded. `kernel/logs/g8/logs/g7-instruct-tcg.cmd.txt` :: `iter1_g7_model_meta=WGT_MODEL_OK bytes=91893088` · `iter1_chainG7=present_in_order` — the 135M leg's own clean runs (the staging bound is G-8's). `kernel/logs/g8/logs/g7-instruct-tcg.r1.log` :: `ASSIST_MODEL name=Smollm2 135M` · `ctx=36` — the model line verbatim. `AI-PILLAR-ASSESSMENT.md` :: `the staged stories260k-class model never emits a well-formed tag` · `BOUND-RECORDED` · `params=292800`. `assist_engine/fixtures/SHA256SUMS.txt` :: `stories260k.gguf` — the pinned model artefact lives beside it at `assist_engine/fixtures/stories260k.gguf`. `conformance/assist/expected/model.txt` :: `ASSIST-CONF v2` · `PASS` — the ASSIST-CONF legs (40-PASS table). | T (+H decode pins) |
| **S-6** | **The 75-row frozen ABI** — the implemented syscall surface is frozen verbatim: rows **0–66, 70–77** implemented; reserved-typed **67–69** (`SYS_ERR_DMA_UNSUPPORTED`); reserved-unknown **78, 79** (`u64::MAX`); **A-30-1** (`SYS_VCPU_SREGS` @72) implemented; **A-37-1** (`SYS_DMA_DOMAIN_SET_NOTIFY` @67) named-not-consumed (the DQ-31-3 trigger unmet). <!-- Re-aim (merge-w2-vcpu-sregs-72): A-30-1 armed row 72 --> <!-- Amended (w16-doc-drift, REVISAO1 M-1): rows 78-92 armed -- the §9 amendment carries the manifest truth --> The committed manifest is machine-derived and the guard re-produces it byte-identical — that is what "frozen" means here. | `docs/ring0/ABI-FREEZE-1.0.md` :: `75 implemented rows` · `0–66, 70–77` · `keep-reserved verbatim`. `conformance/abi-freeze-1.0.manifest.txt` :: `SYS_GMEM_MAP_IOMEM: u64 = 74` · `SYS_DEVICE_CFG: u64 = 75` · `SYS_INTERRUPT_MSI_BIND: u64 = 77` · `SYS_DMA_RESERVED_67: u64 = 67` — 1014 committed lines. `tools/check-abi-freeze.sh` :: re-run this lane, exit 0 (§gates). `tools/freeze_manifest.py` :: the manifest's own generator. | H |

## 4. GATED / EXPERIMENTAL — class + park, verbatim

Every K/HW leg named with its class and its park location — P42-R3's
discipline: a parked leg is run-ready, never silently upgraded, never a
defect. Owner for every K/HW provisioning leg is the user (DQ-RM-6:
"the roadmap parks, never skips"). The audit's §5 carried set ⊆ this
list — the verification is §4.3.

### 4.1 The gated cells

| id | subject | class | park location (resolve or owner-named) |
| --- | --- | --- | --- |
| **G-1** | **All SVM guest execution** — real `vmrun`, the exit-matrix traversal (Cpuid→Io→Msr→Msr→Npf→Halt), host-tick ExternalInterrupt preemption, live pause/teardown on a ran Vm, bulk-map live-map, §9.5 currency, ASID flush, the wrapper coverage census. AMD column active legs **36** + **6 closed-as-moot** (31-K1..6). TCG posture verbatim: the typed refusal IS the TCG verdict — `qemu64,+svm,+npt` never advertises nrip-save (DQ-29-1), so `[VM] SYS_VCPU_RUN: nrips → SYS_ERR_VM_UNSUPPORTED` is the run-arm's only TCG leg (`vmentry-r30-1/2/6`); no guest executes under TCG. | K | `kernel/logs/r41-k/NOTES.md` AMD column — **K-1..K-5**, **A-29-1**, **§9.5**, **F-22-9**, **32-K1..32-K5**, **33-K1..33-K3**, **34-K1**, **35-K1**, **36-K1/36-K2/36-K3/36-K4**, **37-K1/37-K2**, **K-36-1/K-36-2**, **38-K-1..38-K-4**, **39-K-1..39-K-5**; the TCG posture evidence `kernel/logs/r41-3/vmentry-r30-1/r30-1-tcg.log` :: `[VM] SYS_VCPU_RUN: nrips`. Owner: the user (the K-AMD box). |
| **G-2** | **All VMX guest execution** — bare-payload VMX, the `/init` domain-side form, EPT identity-DMA, cross-CPU `vmclear` doorbell, the run-gate posture, the decode-keyed exit traversal. The 15 `H-verified contract parity (r41_2)` cells in the published matrix are HV class — decode-contract parity only (P41-R4), never execution. | K-Intel | `kernel/logs/r41-k/NOTES.md` Intel column — **KI-1** (bare-payload VMX), **KI-2** (`/init` domain-side form), **KI-3** (EPT identity-DMA + VT-d attach `intremap=1`), **KI-4** (cross-CPU `vmclear` doorbell), **KI-5** (VMX run-gate refusal observed), **KI-6** (exit-matrix traversal keyed to `vmx_exit_reason_to_vmexit`), **KI-7** (the Intel half of I.3B); provisioning gate verbatim: `not run — gated on Intel silicon`. Owner: the user. |
| **G-3** | **I.3B multi-AP production matrix** — the HOLD stands verbatim (entry-gate re-review, R2 baseline: fresh multi-AP KVM runtime evidence host-gated). Carries riding it: **XCPU-7** (real multi-AP contention), **L-IRQ-1** (IRQ at IF=1), the **≤4-CPU profile** bound, **`LAST_SWITCHED_OUT` cpu≥4** on the raw-APIC path (pre-existing, out of audited scope — named). | K (both vendors) | `docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW_R2_BASELINE.md` (the HOLD verbatim — "the HOLD remains HOLD until the evidence lands, never promoted by the re-attempt's existence") + `kernel/logs/r41-k/NOTES.md` (**I.3B-AMD** + **KI-7**, authored run-ready). Owner: the K legs. |
| **G-4** | **Real VT-d transitions** — VT-d attach `intremap=1` on real silicon, EPT identity-DMA, IRTE/MSI on the real post-IR paths. The emulated halves are S-4; nothing here claims them. **A-18-a/c + F-8** ride this row verbatim (bound to real post-IR attach/fault paths — no stubs). | K / HW | `kernel/logs/r41-k/NOTES.md` — **KI-3**, **HWI-2**; **37-HW-3** parked run-ready at `kernel/logs/r37-hw/NOTES.md` (promoted into the r41-k HW-AMD column). Owner: the user; `iommu-program` phase / post-IR legs for A-18-a/c + F-8. |
| **G-5** | **Real AMD-Vi transitions** — the F-15 set: **F-15-2** (per-device DTE programming), **F-15-12** (real AMD-Vi hardware test); **s5.1-ir** (the IR gate on silicon); **36-K2** (MSI on silicon). The emulated IRTE path is S-4's `ir1` leg — silicon delivery is this row's. | K / HW | `docs/ring0/IOMMU_STATE.md` (the F-15-x disposition list) + `kernel/logs/r41-k/NOTES.md` (36-K2/36-K3's authored-IRTE half; HW-AMD column). Owner: the `iommu-program` phase / the K+HW legs. |
| **G-6** | **The LDD legs** — the §6 roadmap grid's K cells: native blk (a bare-payload guest on the native blk surface), LDD blk (the domain-side provider chain), LDD net (the N1 frame-service contract), lifecycle under a live Vm, IR posture on silicon; **the production LDD `vmm` domain** — a parked K deliverable (P42-R5: `vmm_smoke` is the only reproducible `vmm` artefact today); **the `vbridge` guest daemon** — VB1 wire frozen v1 but its source is absent (`VBRIDGE_ELF` staging unbound — the recipe records "vbridge absent — recorded, not staged"); the **LDD-bridge oracle**; `tools/linux-guest` runtime consumption K-gated (recipe kept test-infrastructure post-39.4 — its outputs are reproducible artefacts). Direction-note items riding the LDD set (second LDD instance, audio) are 42.5's named venue. | K | `kernel/logs/r41-k/NOTES.md` — native blk **K-2/32-K1 → KI-1**, LDD blk **33-K2 → KI-2**, LDD net **34-K1 → KI-2**, lifecycle **K-4/35-K1 → KI-4**, IR **36-K3 → KI-3 / HWI-2**; `tools/linux-guest/build.sh` :: `VBRIDGE_ELF` · `vbridge absent — no guest crate in tree`; `shared/src/vbridge_contract.rs` + `kernel/docs/VBRIDGE-CONTRACT.md` (the frozen VB1 wire). Owner: the user (the first K-capable phase). |
| **G-7** | **`-smp` beyond 1 on TCG + multi-vCPU guests** — the TCG `-smp` bound is structural: the runner refuses `--smp != 1`, and multi-AP is unreachable on TCG — `MissingInvariantTsc` → fail-safe falls back BSP-only (`[R02BI3B] smp=1 semantics BspOnly mask=0x1`). Multi-vCPU guests ride the K set (cross-CPU `vmclear` KI-4, multi-AP teardown I.3B, live-Vm-count §9.6 shutdown, the forced-exit §9.4 doorbell). | named bound (TCG) + K | `tools/run-userland-tcg.sh` :: `TCG fixture is pinned to -smp 1`; `kernel/src/arch/x86_64/smp.rs` :: `MissingInvariantTsc` · `smp=1 semantics BspOnly`; `kernel/logs/r41-k/NOTES.md` (KI-4, I.3B-AMD/KI-7); venue for multi-vCPU = the 42.5 direction note. |
| **G-8** | **The SmolLM2-class staging bound** — the 91,893,088-byte `SmolLM2-135M-Instruct-Q4_0.gguf` stages and answers in-domain on TCG (two clean runs, byte-identical answer, `ctx=36` — the honest bound: the kv ring ≈184 KiB/pos × `MAX_LIVE=4` leaves 36 positions under the 96 MiB carve; `MAX_LIVE` contract-frozen). **The bound is host-TCG-throughput, never a product defect:** the staging pull leg wants ~110 min per iteration (~3 h headroom with evidence legs); `timeout_s=3600` mid-stage run shows `WGT_STAGED`/`WGT_MODEL_OK` absent, `timeout_s=7200` mid-generation — both recorded. **EVIDENCE_PASS-RESET posture** — the evidence flow RESETs the ASSIST session after T7 because the answer itself spends ctx=36 (same pattern T10 uses). | experimental (host-TCG bound) | `kernel/logs/g8/timeout-bound/iter1.cmd.txt` :: `timeout_s=3600` · `WGT_STAGED bytes=91893088` · `WGT_MODEL_OK bytes=91893088` — the marker_missing records verbatim. `kernel/logs/solo-integration/ai-g8-hugepage.cmd.txt` :: `~110 min staging pull leg` · `ctx=36` — the reproduce block. `kernel/logs/g8/logs/g7-instruct-tcg.cmd.txt` :: `iter1_chainG7=present_in_order` — the clean run's own record. |
| **G-9** | **TCG-timing-sensitive legs** — the flaky-pin class: **A-42-1-1** — `r21_2::tests::xcpu_4_orphan_epoch_cas_never_loses_a_setter` is timing-flaky on this box (drain-post-marking `n=0` race → `TEST_LOCK` `PoisonError` cascade = the 76-test failure shape; code byte-identical to 41-rev's green run — a harness race, never a regression; a failing run is never read as one). Same class: TCG scheduling artifacts observed post-evidence on earlier lanes (the `-smp 1` ai-daemon `UnknownLogicalId` panic — the G6 migrator fix landed it; recorded verbatim). | experimental (harness timing) | `docs/ring0/R0_14_GATE_AUDIT.md` §7 finding **A-42-1-1** verbatim; `kernel/tests/r01a-host/src/r21_2.rs`; owner: the architect at 42.6. |
| **G-10** | **The hardware campaigns per DQ-RM-6** — the RX-7600 campaign (**38-HW-1..38-HW-4** promoted into the r41-k HW-AMD column), **37-HW-3** (VT-d real attach), **HWI-1/HWI-2** (the Intel hardware halves: EPT identity-DMA, VT-d attach `intremap=1`). Owner = the user — provisioning is logistics, and **P38-R6 stands: the box's RX 7600 is the owner's boot GPU, untouched.** | HW | `kernel/logs/r37-hw/NOTES.md`, `kernel/logs/r38-hw/NOTES.md`, `kernel/logs/r41-k/NOTES.md` (HW-AMD + HW-Intel columns). Owner: the user — the campaigns' schedule is user-owned, never lane-scheduled. |
| **G-11** | **Deferred kernel mechanism legs** — **G-19-1** (IF=1 non-IRQ reclaim context — a dedicated reclaim thread, ruled **R-20-1**, deferred to the `iommu-program` phase); **G-19-2b** (guest EPT/NPT shootdown evidence — the hardware-gated half of the shootdown contract); **PI default-profile enablement** (host-gated multi-AP evidence — **DEFERRED** verbatim, owner: the architect). | open (K / deferred) | `docs/ring0/KERNEL_INVARIANTS.md` (the lacunae rows verbatim: CAP-002's G-19-1, MM-002's G-19-2b) + `docs/ring0/RING0_ROADMAP.md` (the PI deferral); owners named verbatim in the audit's §5 table. |
| **G-12** | **Frozen-as-reserved ABI surface** — reserved-typed rows **67–69** (`SYS_ERR_DMA_UNSUPPORTED`), reserved-unknown **72/78/79** (`u64::MAX`) <!-- Amended (w16-doc-drift, REVISAO1 M-1): rows 78/79 armed -- SYS_SHAREDFRAME_PROTECT / SYS_SHAREDFRAME_DMA_BIND; rows 80-92 implemented -- §9 -->; **A-30-1 `SYS_VCPU_SREGS` @72** + **A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` @67** named-not-consumed (the DQ-31-3 trigger unmet — 42.5 names the 1.x venue); **cap type 12 `SharedFrame`** frozen-reserved (the first 1.x amendment candidate, DQ-42-4 — the candidate files at the §8 gate when a phase consumes it). | named bound | `docs/ring0/ABI-FREEZE-1.0.md` §4 (the reserved dispositions verbatim) + `conformance/abi-freeze-1.0.manifest.txt` — zero allocation inside 1.0. |
| **G-13** | **Open carries — owner-named, verbatim** — **m-38-2** (the DDENV corroborate-vs-mint precondition divergence — honestly open at "a 42.x row" per DQ-41-3(a); mint side `cap/space.rs` ~:2909, corroborate side `shared/src/ddenv.rs:351–355` + `inventory.rs:267–271` — a frozen-wire amendment-class question); the **TCG unmap→reclaim consumer** -- **discharged** (the "zero in-tree `virtio_dma_unmap` callers post-39.4" bound was retired at `28af08bde`: 41-ev's vmm_smoke `vblk_ev_unmap_reclaim` arc is the first in-tree consumer -- `vmm_smoke/src/pt_leg.rs:1195/1216/1224` -- and the TCG leg landed at w1-dma-unmap-tcg); the **prior-sweep carry sets** — OwningRoot / DQ-27-8 / F-13 / 28.6 / F-30-05-3 / N9 / 31.2 / 31.3 / n-31-6 + forced-exit / I.3B / 25.12 / 24.7 + n-32 / n-34 / claim-window (each re-dispositioned at 42.6 with its park location); the **Track-U residual set** (write-path/tmpfs posture per **R-U-4**; registry withdrawal/lease sweep per **R-U-7**; the in-init scaffolding residual); the **Track-G REVISE owners** (the REVISE chain's live corrective = G-corr-3 — G-15). | open | `docs/ring0/R0_14_GATE_AUDIT.md` — each carry's own park location verbatim in its §5 table (the authoritative row set); 42.6 re-dispositions verbatim. |
| **G-14** | **The 39.2 external-audit cycle — record LANDED** — the cycle delivered `findings-filed` (0c/2M, `AUDIT-REPORT-PHASE39-39.2.md` merged `3638b9be`); its two MAJOR findings **F-39-2-A** (SYS_VIRTIO_DMA_MAP — no SLPT/frame retention) + **F-39-2-B** (STORE_CHUNK wrap panic) **record LANDED `b6dfa430`** — the 39.2-corr corrective merged mid-phase (SLPT `dma_ref_count`-mirrored retention + checked-add bounds; the residual TCG consumer leg is G-13's unmap→reclaim row). | named bound on audit coverage | `docs/audits/AUDIT-REPORT-PHASE39-39.2.md` + merge commit `b6dfa430`; `kernel/tests/r01a-host/src/r39_2_corr.rs` (the ×11 pins over the corrective). |
| **G-15** | **In-flight at branch state — recorded verbatim, never pre-staged** — **G-corr-3** (the REVISE corrective: **m-G3-5** the ASCR-forgery consequence; **M-G3-1** transcript starvation vs `TMPFS_MAX_FILES=8`; never-touch `assistant/`, `userland_rt/`, `conformance/assist/`, `shell/`, `user/ask`) and **42.3** (`tools/release.sh` + `RELEASE-1.0*` + `MANIFEST.sha256` absent at HEAD — the release machinery lands there; **cryptographic signing stays a named bound per P42-R2** — the honest floor is the sha256 manifest + pinned inputs). | in flight | `docs/ring0/R0_14_GATE_AUDIT.md` §6's in-flight records at branch state; the lanes' own branches — this lane records their absence/presence verbatim and touches none of their sets. |

### 4.2 Notes on what "gated" never means

- **Never a defect.** P42-R3: a parked run-ready K/HW leg is evidence the
  campaign cannot run *here* — the gate is a logistics state (the user
  owns provisioning, DQ-RM-6), never a product failure.
- **Never silently upgraded.** A gated cell stays gated until its own
  evidence lands; this document is updated verbatim, and a supported
  cell may never claim a gated cell's subject ("emulated VT-d" is
  supported; "real VT-d" is gated — different subjects).
- **The TCG posture is recorded inside the gated cell where it exists**
  (G-1's typed refusal, G-7's BSP-only fall-safe) — verbatim, never
  promoted.

### 4.3 The carried-set verification — audit §5 ⊆ §4

Every live carry in `R0_14_GATE_AUDIT.md` §5 (disposition **open** /
**in flight** / **named bound**) lands verbatim inside §4's gated
cells; **record-only** rows are discharged — named for completeness,
never held as a gate. The pin `r42_4::carried_set_subset_of_gated`
asserts every live-carry needle appears in §4's text.

| audit §5 carry | disposition | §4 cell |
| --- | --- | --- |
| **m-38-2** DDENV corroborate-vs-mint | open | G-13 |
| **`vbridge` daemon source absent** | open | G-6 |
| **G-19-1** (reclaim thread) | open | G-11 |
| **G-19-2b** (guest EPT/NPT shootdown) | open | G-11 |
| **A-18-a/c + F-8** (post-IR attach/fault) | open | G-4 |
| **s5.1-ir / 36-K2 / F-15 set** | open | G-5 |
| **XCPU-7 + L-IRQ-1** | open | G-3 |
| **`LAST_SWITCHED_OUT` cpu≥4** | open | G-3 |
| **≤4-CPU profile** | open | G-3 / G-7 |
| **37-HW / 38-HW campaigns** | open | G-10 |
| **Reserved rows 67–69/72/78–79 + cap type 12** | named bound -- rows 78/79 armed post-freeze (§9 amendment) | G-12 |
| **F-39-2-A + F-39-2-B** | in flight → **LANDED `b6dfa430`** | G-14 |
| **TCG `-smp` bound (`MissingInvariantTsc`)** | open | G-7 |
| **G8 bounds** (staging bound + EVIDENCE_PASS-RESET) | named bound | G-8 |
| **Track-G REVISE owners** | in flight | G-15 (G-corr-3) |
| **Track-U residual set** | open | G-13 |
| **In-flight lanes** (G-corr-3 + 42.3) | in flight | G-15 |
| **OwningRoot/DQ-27-8/F-13/28.6/F-30-05-3/N9/31.2/31.3/n-31-6 + forced-exit/I.3B/25.12/24.7 + n-32/n-34/claim-window sets** | open — carried verbatim | G-13 |
| **LDD-bridge oracle** | open | G-6 |
| **A-30-1 / A-37-1** named-not-consumed | named bound | G-12 |
| **TCG unmap→reclaim consumer** | **discharged** -- landed `28af08bde` (first in-tree consumer; the w1-dma-unmap-tcg TCG leg) | G-13 |
| **PI default-profile enablement** | open — DEFERRED | G-11 |
| **I.3B HOLD + R0.2B bounded profile** | open | G-3 (+R-6 names the refused half) |
| **K-leg inventory (`r41-k/NOTES.md`)** | landed — record | G-1/G-2/G-4/G-6/G-10 host the legs |
| **F-40-1-5 `entry.window`** | record-only — landed `1b71a17d` | discharged (record) |
| **IPC-timeout hygiene** | record-only — discharged | discharged (record) |
| **The 39.2 external-audit cycle** | record-only — delivered; findings = G-14 | G-14 (the findings' row) |
| **F-40-3-1/3** | record-only — landed at `wfix-1` | discharged (record) |
| **F-40-3-2/4/5/6 + the 40.4 gate-boundary flag** | record-only | discharged (record) |
| **m-40rev/n-40rev dispositions** | record-only | discharged (record) |
| **`MAX_CDT_NODES=2048`** | record-only — stands as-is | discharged (record) |
| **F-22-12** | record-only — closed host-structural | discharged (record) |
| **39.3 fuzz corpus** | record-only | discharged (record) |
| **Dead-tool dispositions** | record-only — discharged | discharged (record) |

## 5. REFUSED / ABSENT — deliberately never built

Each refusal is a standing ruling, not a gap — the normative text is the
cite; a refused item never appears in §3 or §4.

| id | refused / absent | normative cite — resolve it |
| --- | --- | --- |
| **R-1** | **New native device drivers** — net, storage beyond the reference fixture, USB, GPU, display, input, audio: every new device class arrives via a Ring-3 Linux Driver Domain, never a native driver. The only exception route is verbatim: a native driver may be added only through the CRIT-DECAY (d) conformance oracle + an architect ruling naming the clause. | `docs/ring0/RING0_ROADMAP.md` :: `R-RM-1 adopted` + `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` :: `R-LDD-1 — No new native device drivers` · `No native device driver is authorised after Phase 28`. |
| **R-2** | **Linux-kernel-side code** — no out-of-tree modules, no patches, no project-authored Linux kernel code, ever. The guest kernel is an unmodified upstream build; the only project-authored in-guest code is the `vbridge` userland daemon (whose source is absent today — G-6). | `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` :: `Stock Linux only` · `unmodified upstream Linux` · `no project-authored Linux kernel` · `vbridge` (the R-31-2 ruling verbatim: guest-side code = one userland daemon). |
| **R-3** | **virtio-console as VeridianOS's console** — the native claim is rejected (it would be a new native device driver under R-LDD-1's letter — and the Phase-31 `virtio/console.rs` is guest-facing, never a console input path). The console domain claims COM1 natively under the singleton rule instead. | `kernel/docs/ARCH-DECISION-5-NATIVE-USERLAND.md` :: `R-U-2` · `virtio-console claim` · `rejected` · `R-LDD-1 letter stands`. |
| **R-4** | **Write-path VRD1FS-on-blk** — VRD1FS stays read-only (DQ-RM-4's RO ruling stands; the masked-write amendment rejected); native writes go to RAM — `tmpfs` is the write venue. The Linux side is where files are written. | `kernel/docs/ARCH-DECISION-5-NATIVE-USERLAND.md` :: `R-U-4` · `tmpfs provider` · `DQ-RM-4's RO ruling` · `VRD1FS-on-blk` · `native writes go to RAM`. |
| **R-5** | **Generic USB / native GPU datapath / native net datapath** — the e1000 claim-stub is a test fixture only — it never grows a datapath; display/input are consumed inside the guest (claimed + passed through), never served to a VeridianOS surface; USB/GPU/audio arrive via the LDD or not at all. | `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` :: `claim/coexistence test fixture only — never grows a datapath` · `Display and input are consumed` · `virtio-net, virtio-blk, virtio-gpu, virtio-input` (the guest-side transport enumeration). |
| **R-6** | **SMP topology claims beyond the named profiles** — the bounded R0.2B profile only: UEFI/ACPI, valid MADT, BSP xAPIC, ≤4 enabled type-0 LAPIC records, `apic_id ≤ 255`. Type-9/x2APIC, IDs above 255, BSP x2APIC, hotplug, NUMA, and changed routing are **unsupported** — x2APIC is `3 / não suportado` on the Tier table. | `docs/ring0/HARDWARE_SUPPORT_POLICY.md` :: `Type-9/x2APIC, IDs above 255, BSP x2APIC mode, hotplug, NUMA` · `3 / não suportado` + `docs/ring0/R0_2B_SMP_BOOTSTRAP_PLAN.md` :: `Ficam fora do perfil` · `apic_id`.

## 6. The disjointness discipline

- **Exhaustive.** Every claim the project makes lands in exactly one
  list: evidence-resolved cells in §3, named gates/bounds/carries in §4,
  normative refusals in §5. The gate audit's live carried set ⊆ §4 —
  §4.3's table is the verification (the pin asserts it cell-by-cell).
- **Disjoint.** A supported cell never appears in the gated list, and a
  gated cell never hides in supported prose. Where the same machinery
  carries both postures (the VT-d backend, the `-smp` fixture, the
  vCPU-family surface), the cells name different subjects — the emulated
  lifecycle (S-4) vs the real transitions (G-4/G-5); `-smp 1` TCG (S-1)
  vs `-smp` beyond 1 (G-7); the refused-execution posture inside G-1's
  cell is a recorded posture, never a support claim.
- **No fourth class.** An item that belongs nowhere in the three lists
  is flagged for the architect verbatim — never smoothed into the
  nearest list. No such item was found this lane.

## 7. Findings for the architect

Nothing surfaced that the three lists could not carry verbatim:

- **No weak cells.** Every §3 cite resolved at lane HEAD — the pins
  (§8) grep each `path :: needle` pair, and every pair resolved. No
  supported cell's evidence was thinner than claimed; the cells whose
  honest posture is bounded carry the bound inside the cell (S-3's
  lacunae, S-5's model-class bound, S-4's emulated-backend bound,
  S-1's scripted-serial shape).
- **The in-flight set is recorded, never resolved.** G-15 records
  G-corr-3 and 42.3 at branch state; the boundary's picture of "what 1.0
  is" is complete without them, and their landing updates this doc's
  record at 42.6's sweep — per DQ-42-5(a) an honest in-flight cell beats
  a staged closure.
- **A-42-1-2 honored:** this document reads `HYPERVISOR_STATE.md`'s
  phase tails, never its stale body parity matrix, for the hypervisor
  posture (the current posture lives in the tails — the finding's own
  caution).
- **w2-choreo-pool-headroom custody door (corr amendment):** the lane
  mints a bootcheck↔init RPC door (WRITE-only endpoint at init slot
  52 / bootcheck literal 52, served by `choreo_rpc_thread`) so the
  choreo drives its anchor custody steps where §2.4 admits them. This
  is a *SystemManager proxy*: `SYS_DEVICE_CLAIM`'s profile gate is
  unchanged and every claim still executes under init's root, but the
  door delegates that gated authority to a Minimal-profile caller —
  bounded server-side to declared DRIVER_DOMAINS territory only
  (`OP_REVOKE` to the anchor bands `anchor_base..+2*requests.len()`
  with the machinery set refused first; `OP_CLAIM` to declared
  `(namespace, record_id, base_slot, access, cnode_slot)` request
  tuples), length-gated against short messages, and refused verbs
  reply `u64::MAX`. The boundary claim is: the §2.4 gate is preserved
  in scope — the proxy exposes strictly less than the profile grants,
  never more.

## 8. The lane's own pins

`kernel/tests/r01a-host/src/r42_4.rs` — structural pins over this
document: the doc present with its authority block; §3 is exactly
S-1..S-6 in order; every supported cite resolves (each `path :: needle`
pair greps the cited file); every gated cell names class + park; the
audit §5 live-carry set ⊆ the gated list (§4.3's table); disjointness in
both directions (no S-subject reappears gated; no refused id appears in
§3/§4); every refused cite resolves to its normative text; the evidence
classes verbatim; F-39-2-A/B recorded LANDED `b6dfa430`; the in-flight
set recorded never done; sidecar fields; the 42.4 ledger row at END.

---

*Sidecar: `kernel/logs/solo-integration/r42-4-boundary.cmd.txt`. Suite
at lane HEAD: **2904 passed / 0 failed / 19 ignored + 19 doctests**;
`tools/check-abi-freeze.sh` exit 0; both cargo checks clean.*

## 9. Normative corrective amendments

Append-only record of corrections to the normative text above. An
amended cell keeps its committed prose verbatim -- a corrective never
silently rewrites a published claim; the cell carries an
`<!-- Amended (...) -->` marker pointing here, and each row below
names the cell, the correction, and the authority.

| id | lands on | corrective (normative) | authority |
| --- | --- | --- | --- |
| **AMD-1** (REVIEW-REVISAO1 **M-1**, `feat/w16-doc-drift`) | S-6 + G-12 + §4.3 | The S-6 cell's "75-row frozen ABI ... reserved-unknown **78, 79**" and G-12's "reserved-unknown **72/78/79**" predate the wave that armed rows 78-92. The machine-derived manifest -- the authority the freeze guard regenerates byte-identical -- carries rows to **92**, every one with a `kernel/src/syscall/mod.rs` dispatch arm. Rows **78-92** implemented and dispatched: **78** `SYS_SHAREDFRAME_PROTECT`, **79** `SYS_SHAREDFRAME_DMA_BIND`, **80** `SYS_TCB_EXIT_STATUS`, **81** `SYS_SHAREDFRAME_DERIVE`, **82** `SYS_SHAREDFRAME_MAP`, **83** `SYS_SHAREDFRAME_UNMAP`, **84** `SYS_SHAREDFRAME_DMA_PROGRAM`, **85** `SYS_SHAREDFRAME_DMA_UNBIND`, **86** `SYS_SHAREDFRAME_DMA_WIDEN`, **87** `SYS_TCB_SET_IPC_BUFFER`, **88** `SYS_IRQ_CONTROL`, **89** `SYS_NBSEND`, **90** `SYS_NBRECV`, **91** `SYS_REPLY`, **92** `SYS_TCB_BIND_NOTIFICATION`. **The alias-pair story:** arming a reserved row never renumbers it -- the manifest keeps `SYS_DEVICE_RESERVED_78: u64 = 78` beside `SYS_SHAREDFRAME_PROTECT: u64 = 78` and `SYS_DEVICE_RESERVED_79: u64 = 79` beside `SYS_SHAREDFRAME_DMA_BIND: u64 = 79`, the same pairing rows 71-77 already use (`SYS_DEVICE_RESERVED_77` / `SYS_INTERRUPT_MSI_BIND` at 77, `SYS_DEVICE_RESERVED_76` / `SYS_VCPU_KICK` at 76): the frozen `SYS_DEVICE_RESERVED_*` name stays a declared alias at the same row while the implemented name is the live dispatch entry. The frozen surface is therefore the 75-row set **plus** rows 78-92; "reserved-unknown 78/79" in S-6/G-12/§4.3 stands as the historical claim this row corrects. | `conformance/abi-freeze-1.0.manifest.txt` rows 78-92 + the `SYS_DEVICE_RESERVED_*` alias pairs; `kernel/src/syscall/mod.rs` dispatch arms (78@`:8206`, 79@`:8088`); REVIEW-REVISAO1.md M-1 (E11-E14) |
| **AMD-2** (REVIEW-REVISAO1 **M-3**, `feat/w16-doc-drift`) | G-13 + §4.3 | G-13's "zero in-tree `virtio_dma_unmap` callers post-39.4" carry was discharged nine days before the review's HEAD: `28af08bde` (phase41 41-ev) landed the first in-tree `SYS_VIRTIO_DMA_UNMAP` consumer -- vmm_smoke's `vblk_ev_unmap_reclaim` arc, callers at `vmm_smoke/src/pt_leg.rs:1195/1216/1224` -- and the TCG leg landed at w1-dma-unmap-tcg (`kernel/logs/tcg-dma-unmap/`, 3-iteration ptvblk evidence). The cell and the §4.3 row are updated in place -- a live contract cell, not a frozen claim; `R0_14_GATE_AUDIT.md` §5 stays the unedited point-in-time snapshot its pins bind verbatim. | `28af08bde` + `vmm_smoke/src/pt_leg.rs:1179-1224`; `PLAN-PHASE42.md` §5-outside-plan-time row ("Re-dispositioned at 42.6 ... landed `28af08bd`"); REVIEW-REVISAO1.md M-3 (E20/E21) |
