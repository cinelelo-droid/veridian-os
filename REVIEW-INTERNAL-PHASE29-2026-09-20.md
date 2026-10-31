# REVIEW-INTERNAL-PHASE29 — adversarial + fidelity review

- **Date:** 2026-09-20
- **Audited tree:** `hoplite/parion-f1e092d0` @ `8ed3cff` (all Phase-29 steps merged)
- **Scope:** `git diff cf7216e..HEAD` — the six 29-rev axes from `PLAN-PHASE29.md`
- **Lane:** `p29/rev` — read-only review; nothing in kernel/init/conformance was modified
- **Normative inputs:** `shared/src/d3_contract.rs` + `shared/src/g3_contract.rs` (P29-R4), `kernel/docs/ARCH-DECISION-2.md` + `ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md`, `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (rows 50–59), PLAN-PHASE29 rulings P29-R1..R10 + DQ-29-1..8 dispositions
- **Method:** full-diff read of the phase's code (`vm.rs` +388, `svm.rs` +241, `loader.rs` +28, `conformance/blk*` new, `vmm_smoke` rewrite), byte-level check of every checked-in log artifact against its ledger/NOTES claims, all host gates re-run on this lane's tree.

## Verdict

**REVISE** — the phase's *evidence* is honest: every T-class claim re-verified byte-for-byte, every H-class pin mounts and exercises the code it names, the refusal ordering and table totality are real, and the ledger's per-row claims check out against artifacts. But the merge carries one genuine defect in the K-parked runtime leg — `set_guest_boot_real_mode` leaves guest `EFER.SVME` clear, so the "executes unmodified on the AMD box" claim (P29-R5/R6 parked legs, DQ-29-5a "code-landed and parked") is overclaimed: the first real `vmrun` would exit `VMEXIT_INVALID` before fetching a guest instruction. Two fidelity gaps (wire-vacuous assertions in BLK-CONF's door-wire leg; an unbounded residual inside the `spawn_agent` guard window) and ledger bookkeeping that reads cumulative but is lane-local round it out. Nothing reached shipped behavior — TCG runs refuse before the defective write — so this is a correctness fix to the parked code plus a wording pass, not a regression.

## Findings

| # | Severity | Area | Summary | Code citation |
|---|----------|------|---------|---------------|
| F-29-01 | **major** | `svm.rs` / `vm.rs` | Guest `EFER` written `0` in the cold-boot path — guest `SVME=0` fails the VMRUN consistency check (`VMEXIT_INVALID`) on real hardware; every other guest-state path sets `EFER_SVME` | `svm.rs:1226` (`self.set_guest_efer(0)?`), contrast `svm.rs:1606`, `1665`, `2537`, `2830`; consumed by `vm.rs:~1566` (`vmcb.set_guest_boot_real_mode()` inside `svm_vcpu_run`) |
| F-29-02 | minor | `conformance/blk` | A subset of the case assertions is structurally vacuous on the door wire (offset match, payload-zero, no-extra-message) and load cases never check content — the pinned 10-case table overstates observational power vs the loopback leg | `conformance/blk/src/cases.rs:68-87,99` vs `conformance/blk-tcg-client/src/main.rs:209-249` |
| F-29-03 | minor | `init/src/loader.rs` | `AGENT_MAX_IDX` guard covers only idx≥4; inside the bound an idx-3 agent staging >32 pages still collides with the `3500+idx*32` worker band — fail-partial persists (quantified by the pin, not eliminated) | `init/src/loader.rs:45-53,381-385`; `r29_5.rs` budget pin |
| F-29-04 | note | `PLAN-PHASE29.md` | Ledger host counts are lane-local, not cumulative (29.2 reports 1721 = 1714+7 on a base without r29_1; 29.5 reports 1720 = 1714+6) — final 1748 reconciles exactly (1714+34), but intermediate rows can be misread | `PLAN-PHASE29.md` rows 29.2/29.5 |
| F-29-05 | note | `kernel/docs/ARCH-DECISION-2.md` | Refined-by line says "PROPOSED at Phase 29.1; binds on ratification" — historically accurate but reads stale now that AD3 is RATIFIED | `ARCH-DECISION-2.md` status header |
| F-29-06 | note | `vmm_smoke/src/main.rs` | `guest exit matrix observed (K-class)` prints for *any* nonempty exit sequence — including a stream of `UNKNOWN` exits from a consistency-check refusal | `vmm_smoke/src/main.rs` run-loop tail |
| F-29-07 | note | `kernel/logs/r29-2/` | Serial interleave artifact (` drv-err=8` glued before `[BLK-CONF] BLK-CONF v1`) — recorded honestly, runner matched on tear-proof prefixes; noted so a re-run doesn't surprise | `r29-2-blk-conf-tcg.r*.log` |

### F-29-01 detail — guest `EFER.SVME` dropped (the load-bearing finding)

`VmcbPage::set_guest_boot_real_mode()` (`kernel/src/arch/x86_64/svm.rs:1218-1233`) writes a complete real-mode save state — segments, CR0 `ET|NE` (PE clear), CR3, CR4 `MCE`, DR6/DR7 reset, CPL 0, RIP/RSP/RAX/CR2/PAT — and `set_guest_efer(0)`. APM Vol 2 §15.5.1 lists `EFER.SVME = 1` among the guest-state consistency checks `VMRUN` performs before entry; with it clear the instruction exits `VMEXIT_INVALID` (`EXITCODE = 0xFFFF_FFFF_FFFF_FFFF`) without executing guest code. Every pre-existing guest-state path in the same file sets it: `1665` and `2830` write `EFER_SVME` outright, `1606` inherits the host's (already-SVME) EFER, `2537` ORs it into the MSR-emulation state. Nothing in `svm_vcpu_run` restores it — the arm writes only control fields after `set_guest_boot_real_mode` (`vm.rs:1566-1580`).

**Why it matters despite being unreachable today:** the ledger and the arm's own comment claim the run arm is "K-complete … executes unmodified the first session the AMD nested-KVM box exists" (`vm.rs:1361-1367`) and DQ-29-5(a) says the K legs are "code-landed and parked." As written they are not — on the box, K-1/K-2 would produce `exit=UNKNOWN` rows (`Unknown{raw: u64::MAX}` → `VCPU_RUN_EXIT_UNKNOWN`), never the expected repeated `CPUID`, and the run would still close on `guest exit matrix observed (K-class)` (F-29-06). The fix is one line (`set_guest_efer(EFER_SVME)`), but per this lane's read-only charter it is *reported*, not applied.

**Reproduction reasoning:** on an AMD host with nested SVM, run the r29-k invocation block (NOTES.md, verified executable-shaped); `SYS_VCPU_RUN` passes the `np`/`nrips` gates, `svm_vmrun_stub` executes, hardware writes `EXITCODE=-1`. First `vcpu_run[0] exit=UNKNOWN p0=0xffffffffffffffff`. Not reachable on TCG — the nrips gate correctly refuses first — so no T-class evidence is tainted.

### F-29-02 detail — what the wire leg actually observes

`DoorLink::recv` (`main.rs:205-251`) synthesizes the CHUNK frame locally: `msg[0]=CHUNK`, `msg[1]=self.stream_off`, words zero-filled beyond what the pull returned. Consequences for `cases.rs` assertions on the native leg:

- `chunk offset mismatch` (cases.rs:99-101) compares the provider's count to the *client's own counter* — it can only fail if the adapter miscounts, never because the provider lied about an offset (the wire carries none).
- `ERR payload was not zero` / `DONE payload was not zero` (cases.rs:68-70, 80-82) test `ERR_MSG`/`DONE_MSG` — constants the adapter synthesized (`[op,0,0,0,0,0,0,0]`). Structurally always-pass.
- `extra message after ERR/DONE` (cases.rs:71-75, 83-87): after a terminal word the client never issues another call — `recv` returns `Timeout` locally — so a provider's stray send to the deposited client endpoint sits undrained and unobserved.
- `load-single`/`load-max` validate op-shape, chunk *count* (truncation/overflow caught via the `expected_chunks` loop and `expect_done`), and zero tail padding — but never payload *content*. A provider that streams correct framing of all-zeros passes both. `store-readback` (cases.rs:234-266) is the only content check on the wire, and it is a real one.

The pinned `expected/native-tcg.txt` table reports the same 10 PASS rows as `loopback-host.txt` — literally true, and the suite still exercises the contract's op vocabulary, HELLO binding, ACK/DONE/ERR legs and the NEXT pull on real IPC. But "same conformance suite" (CRIT-DECAY-d's oracle) delivers strictly weaker observational power on the door wire; neither `conformance/blk/README.md` nor the 29.2 ledger row states the restriction. Minor because the contract is honest about the wire shape (F-7 sentinel restriction documented at main.rs:222-226); a fidelity note, not a silent cheat.

### F-29-03 detail — inside-the-bound residual

The guard (`loader.rs:381-385`) is correctly fail-closed — it is the first statement of `spawn_agent`, before the `Spawning agent` print and every `retype`/`mint`; idx=4's frame band base (4500) is refused before side effects, and idx=3's declared footprint (~13 slots for the vfs fallback) sits inside the 32-page budget to the Llm@1 worker TCB band at 3532 (`r29_5.rs` pins all of this). The residual: the bound limits *index*, not *footprint* — an in-band agent staging more than 32 frames still walks `301+idx*10`-style strides into the worker/notif bands and dies mid-spawn. The pin quantifies this; the code does not close it. Acceptable as recorded; flagged so the next band resize doesn't silently inherit it.

## §1 — BLK-CONF fidelity (axis 1)

| Contract clause (`d3_contract.rs`) | Wire behavior observed | Verdict |
|---|---|---|
| `HELLO 0x30` = cap transfer, one requester/door epoch | `DoorLink::hello` deposits `CLIENT_ENDPOINT_SLOT`@99, expects `ACK`; driver binds `session_tid`, foreign-tid HELLO → busy ERR, re-HELLO idempotent | consistent |
| `no-hello` actually executes pre-HELLO (`fresh_provider: true`) | `run_all` sends `LOAD_RANGE` before `hello()`; driver replies ERR ("no-hello") as the call reply, client queues it, HELLO ACKs, case observes the pending ERR | genuine on the wire (present in all 6 TCG logs) |
| `STORE_CHUNK 0x33` → `ACK 0x36` | driver ACKs; client `send` consumes the call's own ACK reply; `NoAckOnStoreChunk` mutation fails store-readback on loopback (`missing_store_chunk_ack_fails_store_readback`) | consistent (P29-R4 honored) |
| `LOAD_RANGE 0x31` → `CHUNK` stream + `DONE` | driver replies CHUNK word0, stages stream; client pulls 6 words/frame via `NEXT`; `DONE` terminates | consistent |
| `NEXT 0x38` per-word pull; reply past end = `DONE` | `recv` pulls exactly `D3_CHUNK_DATA_WORDS` per frame; mid-pull `DONE`/`ERR` yields partial frame + queued terminator; lapsed pull poisons stream → `Closed` (NEXT is not idempotent — fail-closed is the right call) | consistent |
| `DONE 0x35`/`ERR 0x37` terminators, zero payload | enforced on loopback; on the wire the zero-payload check is adapter-synthesized (vacuous — F-29-02) | consistent, with the noted caveat |
| Typed `ERR` shapes (oversized range, oversized chunk, unknown op, device-io, busy) | all four ERR cases execute real refusals on TCG (`load-zero`, `load-oversized`, `store-chunk-oversized`, `unknown-op`, `device-io` → `drv-err=8`) | consistent |
| Table pinning | all 6 extracted `blk-conf-table.r{1,2,3}.txt` (intremap×{0,1} × N=3) are **byte-identical** to `expected/native-tcg.txt` (md5 `ce8425af…`); `verdict=PASS` on every iteration | verified |
| Staging honesty | client built as `blk-conf-tcg-client`, staged as `vfs_server.elf`, `blk-conf-profile` suppresses only the vblk service choreo (`sync.is_some() && service.is_some()` — vblk is the sole spec with both); provider door stays live on the fresh claim generation | does not weaken the claim — the domain *is* the vfs claims-free spec's client endpoint |
| Post-verdict residual | every iteration's log carries the `KERNEL PANIC … UnknownLogicalId` (`smp.rs:2328`) after the last marker — the recorded 28.6(b) ai_daemon artifact; runner asserts panic byte-offset > last chain marker | honestly recorded, not a phase regression |

## §2 — Charter consistency (axis 2)

- `ARCH-DECISION-3` status `RATIFIED` at `3c396c0`; DQ-LDD-1..4 dispositions recorded in the header — faithful to the sign-off block.
- `ARCH-DECISION-2` diff = exactly one status-header line ("Refined by ARCH-DECISION-3 …"); body untouched (pin asserts `matches("ARCH-DECISION-3")==2` — the line + the pointer).
- No contradiction AD2↔AD3: INV-SYM→R-LDD-2, CRIT-DECAY(d)→R-LDD-7 (native must pass the same suite — BLK-CONF is that oracle), INV-POSIX→R-LDD-6. §3's future doors are named by amendment suffix (`GMEM_MAP_IOMEM`/A-32-1, `VCPU_KICK`/A-36-1, A-36-2) — verified: neither resolves to a `SYS_*` const in `shared/` and every `SYS_*` the charter cites does resolve (`SYS_DEVICE_CLAIM`, `SYS_DMA_MAP`, `SYS_GMEM_MAP`).
- R-LDD-1..9 internally consistent; the five-spec `DRIVER_DOMAINS` reality matches the fixture table.

## §3 — Evidence-class honesty (axis 3, P29-R8)

- Every 29.3/29.4 claim is labeled T or H; zero runtime assertions on TCG beyond the refusal — verified end to end. The runner even hard-fails if `guest exit matrix observed` appears on a TCG leg (anti-false-positive gate, `run-r29-4-tcg.sh:342-345`).
- r29-4 `NOTES.md` 12-marker chain: all 12 markers present **in order** in `r29-4-tcg-refusal.log` (lines 216-249); `KERNEL PANIC` at line 614 — after the last evidence marker, matching the recorded-offset claim and the 28.6(b) carry.
- `r29-dq` QMP transcripts are verbatim and match the NOTES table exactly: `qemu64` svm=true/npt=false/nrip=false; `EPYC` nrip-save=**true** (the recorded anomaly — honestly noted, not actioned); `max` and `qemu64,+svm,+npt` nrip-save=false, vendor=AuthenticAMD.
- Exit-table host pins genuinely exercise `svm_exitcode_to_vmexit` — `vm.rs` is `#[path]`-mounted into r01a-host (`lib.rs:6503`), not source-scanned; `exit_table_is_total` calls the function over the whole 0x0..=0x500 band plus named codes.
- `vmm_smoke` K legs are gated by the kernel's typed refusal at the real `SYS_VCPU_RUN` — legs run unmodified, nothing skipped; GMEM maps + intercepts execute on TCG first.
- `payload/blob.bin` is data: checked-in 4 KiB blob, byte-pinned in `blob_layout_pinned` (xxd-verified: `66b8…0fa2` CPUID at 0x06, `a1 0020 f4` load+hlt at 0x27); `blob.asm` is documentation only — no assembler in the build path (P29-R7 honored).
- **The one dark corner:** H pins verify the *translation table* and *ordering*; the VMCB guest-state contents written by `set_guest_boot_real_mode` are invisible to host tests (svm.rs is not host-mountable) — which is exactly why F-29-01 survived.

## §4 — 29.5 bound pins (axis 4)

Derivation re-verified: radix-12 root CNode = 4096 slots. Frame band base `500+idx*1000` → idx 4 → 4500 (out of range) — the biting bound. Worker TCB/notif bands `3500/3600+idx*32` hold through idx 15 (`LLM_WORKER_COUNT=3`); cnode/tcb/endpoint strides `200/201/300/301+idx*10` hold through idx 379. `AGENT_MAX_IDX=3` is the correct minimum bound — pinned by `agent_max_idx_is_the_radix_bound` in both directions (idx 3 admitted, idx 4 refused). Guard placement verified: refusal is the *first statement* of `spawn_agent`, before the spawn print and before any `SYS_RETYPE`/`CNODE_MINT` — fail-closed, no partial spawn. Declared set {0,1,2,3} fits the residual budget.

## §5 — 29.6 doc accuracy (axis 5)

- `r29-k/NOTES.md` invocations are real and executable-shaped: pinned build triple, objcopy→ESP staging, OVMF pflash pair, `-accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save -smp 4` — the r29-4 recipe with the KVM swap, as stated.
- F-22-9 wrapper-coverage claim is **true** — spot-checked all 10 Vm-family rows (50–59): `vm_create`, `vcpu_create`, `vcpu_run`, `vcpu_pause`, `gmem_map`, `gmem_unmap`, `vm_inject_interrupt`, `vm_set_msr_intercept`, `vm_set_io_intercept`, `vm_derive_gmem` all exist in `libveridian/src/syscalls.rs`; `vmm_smoke` exercises every row except INJECT_INTERRUPT (honestly marked "not on this leg").
- Carries sweep present and faithful: DQ-28-7/DQ-29-7 verbatim re-affirmation, F-13/F-15 carried open, 28.6 deferrals carried-not-scheduled — matching the carries table; nothing dropped.
- `RING0_ROADMAP` tail + `HYPERVISOR_STATE` paragraph match reality (classes correct, K-pending correctly labeled).
- One caveat attaching here rather than §3: the NOTES/roadmap promise "executes unmodified" for the K legs — F-29-01 falsifies the *code-completeness* half of that promise (the legs run, but produce `UNKNOWN` exits).

## §6 — Dead axes (attacks that fail)

- **Refusal-before-state ordering (P29-R5):** `svm_vcpu_run` order is caps-read → `np` → `nrips` → gmem `ncr3` → `cpu!=0` → `ensure_bsp_host_svm` → `set_guest_boot_real_mode` → control fields → stub. Gates precede *both* host mutation and guest writes; the pin (`nrips_precondition_precedes_guest_state`) binds the same order.
- **Table totality (P29-R6):** `svm_exitcode_to_vmexit` is exhaustive — named codes, exception window 0x40..=0x5f, `other => Unknown{raw}`; malformed IOIO size codes return `Unknown` carrying the raw attribute word instead of inventing a size. No panic path; `VM_SVM_EXIT_INVALID` sentinel lands in `Unknown{raw: u64::MAX}`.
- **Currency-record fabrication:** `run()` writes `last_cpu`/`ever_entered`/`run_cpu_mask` only under `result.is_ok()` — a refused entry leaves §9.5 clean.
- **`spawn_agent` boundary:** idx=3 passes the guard fully; idx=4 refuses before side effects.
- **HELLO/session attacks:** foreign-tid HELLO while open → busy ERR; same-tid re-HELLO idempotent; pre-HELLO op → ERR; the loopback's deferred-pending model matches the wire's immediate-reply observability.
- **Stream-shape attacks:** truncation, short final chunk, lapsed pull — all fail closed; sentinel-value restriction (F-7) is documented contract text.
- **`SvmInterceptBitmaps` bounds:** `intercept_io_range` saturates at the 0x10000 port space; `intercept_msr` returns `BadBitmap` outside the three MSRPM ranges; direction-blind IOPM is documented (IN/OUT flag narrows reporting, hardware still traps both).
- **LAPIC vector read:** `lapic_exit_vector` MMIO window reads are valid — the kernel never enables x2APIC (no programming path in tree), so the page-0xFEE00000 direct-map read is well-defined.
- **`VmExit::encode` totality:** every variant maps to a `VCPU_RUN_EXIT_*` kind — all 15 constants exist in `shared/src/syscall_abi.rs` and `kernel/src/syscall/abi.rs`.

## Per-ledger-row evidence audit

| Row | Claim | Verified? | Notes |
|---|---|---|---|
| 29.1 | AD3 ported+adapted, PROPOSED→RATIFIED; AD2 refined-by line; 7 pins; host 1721/0/19 | ✅ | count is lane-local (1714+7); ratification landed via `3c396c0` + pin-followup `09ac607` |
| 29.2 | blk-conf 5/0 host, 10/10 loopback pinned; TCG 6/6 `pinned_match` + `verdict=PASS`; residual panic recorded | ✅ with caveat | host tests re-run this lane (5/0 + binary 10/10 vs `expected/loopback-host.txt`); all 6 tables byte-identical to `native-tcg.txt`; panic honest — **but** the row doesn't note the wire-vacuous subset (F-29-02) and 1721 is lane-local (F-29-04) |
| 29.3 | QMP transcript verbatim; class-K conclusion; 4 host pins | ✅ | transcripts checked programmatically; EPYC anomaly recorded |
| 29.4 | T 12-marker chain + refusal; H 5 pins; exit matrix K-pending; blob is data | ✅ with caveat | log re-verified marker-by-marker; pins exercise the real function — **but** "the arm is K-complete / executes unmodified" is overclaimed: F-29-01 makes the parked path defective on hardware |
| 29.5 | bound derivation + fail-closed guard + 6 pins; host 1720/0/19 | ✅ | derivation recomputed independently; 1720 is lane-local (1714+6); in-band residual quantified-not-closed (F-29-03) |
| 29.6 | 4 K legs recorded + carries sweep + roadmap/hv paragraphs; host 1748/0/19 | ✅ | host suite re-run this lane: **1748/0/19 + 19 doctests**; all wrapper rows exist; invocations executable-shaped |

## Residuals and carries — nothing dropped

- Post-verdict `ai_daemon`/`smp.rs:2328` panic on `-smp 1`: present in every r29-2/r29-4 log, recorded with the offset gate — matches 28.6(b) carry exactly.
- DQ-28-7/DQ-29-7, F-13, F-15, 28.6(a)/(b), I.3B HOLD — all carried verbatim, none silently closed.
- Host gates on this lane's tree: `cargo check -p veridian-kernel --target x86_64-unknown-none` green; host suite **1748/0/19** (+19 doctests); `conformance/blk` 5/0 + loopback 10/10 vs pinned table — all from `/tmp`/`/` cwd per sidecar convention (repo-root `.cargo/config.toml` injects build-std).

## Suggested revision scope (for the fix lane — not applied here)

1. `svm.rs`: `set_guest_efer(EFER_SVME)` in `set_guest_boot_real_mode` (one line; F-29-01).
2. `conformance/blk` README + ledger wording: state which assertions are wire-vacuous on the reply-bound leg (F-29-02); optionally note the `K-class` marker's any-exit semantics (F-29-06).
3. Ledger rows: mark lane-local counts or restate as cumulative (F-29-04); optionally a one-word refresh of the AD2 refined-by line (F-29-05).

## Dispositions — corrective lane (29.7, branch `p29/f-corrective`)

| # | Disposition | Where |
|---|---|---|
| F-29-01 | **Fixed** — `set_guest_boot_real_mode` arms `EFER_SVME`; every guest-EFER writer audited (5/5 keep SVME armed). Pins `r29_7::cold_boot_arms_svme_source_pin` + `every_guest_efer_writer_keeps_svme_pin`. The "executes unmodified" claim is honest again. | `svm.rs:1230`; `29.7a` |
| F-29-02 | **Fixed** — `D3Link::observability` declares `DOOR_WIRE` on the TCG client; unobservable cells render `n/a-wire:<cells>` instead of vacuous PASS; load cases check payload (D1 LBA-0 prefix + non-zero body on TCG, byte-exact vs loopback image on host). `expected/native-tcg.txt` re-pinned; TCG legs re-run intremap 0 AND 1 — `pinned_match`, `verdict=PASS` both. | `conformance/blk*`; `29.7b` |
| F-29-03 | **Fixed** — `spawn_agent` budgets `agent_staged_pages` (PT_LOAD spans + safetensors + stack) against `agent_frame_budget` (nearest populated-or-reserved claimant) and refuses `band budget` before the first retype. | `init/src/loader.rs`; `29.7c` |
| F-29-04 | **Fixed** — ledger rows 29.1/29.2/29.5 mark the counts lane-local. | `PLAN-PHASE29.md`; `29.7d` |
| F-29-05 | **Fixed** — AD2 refined-by line now reads "RATIFIED at Phase 29.1". | `ARCH-DECISION-2.md`; `29.7d` |
| F-29-06 | **Fixed** — the `(K-class)` matrix marker now requires at least one named (non-`UNKNOWN`) exit; an all-UNKNOWN stream prints `guest exits all-UNKNOWN — consistency check?` instead. | `vmm_smoke/src/main.rs`; `29.7d` |
| F-29-07 | **Recorded — no fix needed** — already honest in the 29.2 logs + runner; reproduced identically under 29.7b's re-runs (` drv-err=8` glue before `[BLK-CONF] BLK-CONF v1`, tear-proof prefix matching). | `kernel/logs/r29-7/` |
