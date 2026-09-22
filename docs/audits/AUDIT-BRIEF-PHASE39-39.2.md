# Engagement Brief — Phase 39.2 External Adversarial Audit (the LDD surface)

**Auditor:** external cycle (to be named by the architect — read-only)
**Repository:** `veridian-os`, integration branch `hoplite/parion-f1e092d0`
**Pinned HEAD:** `0978ca22c6824523ac6cb4c37895fc489e47904f`
**Adversary definition:** `docs/ring0/THREAT_MODEL.md` Phase-39 status tail (39.1) — quoted verbatim in §2
**Commissioned by:** architect, per `PLAN-PHASE39.md` step 39.2 + DQ-39-7(a)
**Date:** 2026-09-22

**Cycle state (verbatim):** `audit: brief delivered, cycle pending`

The roadmap's exit cell for this work is the *external cycle's* verdict.
This brief is what the phase delivers; CONFORMANT is only ever claimed
when the external cycle returns it — it is never fabricated here
(P39-R8, DQ-39-7(a)). Until the cycle runs, the recorded state is the
HOLD above — not a verdict.

---

## 1. Mission

The attack surface has a new shape: a whole Linux guest, driven by the
network, sits behind `vmm`'s exit handlers, virtqueue parsers, and the
passthrough window. This audit adversarially reviews **the surface an
LDD (Linux Driver Domain) guest can drive** — the domain-side exit
dispatch, the virtio-pci/virtqueue device models, the D3/N1 wire, the
IoMem claim → guest-NPT-map → identity-DMA triangle, the `VCPU_KICK`
latch/IPI/fold machinery, and the MSI-X table intercept — and reports
findings against it.

The adversary definition is the claim; the source is the truth. Audit
bidirectionally: kernel/domain behavior the adversary model does not
bound is a finding, and bounds the model claims that the source does
not implement are findings.

## 2. The adversary (self-contained)

VeridianOS is an x86\_64 `no_std` Rust capability microkernel.
Untrusted software — including Linux guest VMs and their driver
stacks — runs in **Ring-3 driver domains**, reached through a door
layer of syscalls. `vmm` is the privileged domain that owns a guest:
it holds the guest's frames (guest RAM), programs the guest's virtual
CPU state, claims real devices into the guest's `DmaDomain`, and
serves the guest's virtqueues. `vmm_smoke/` is the reference vmm; its
`pt/` tree is the passthrough machinery. The Phase-39 adversary class
is a **compromised guest** — a Linux driver domain whose every
inbound byte is attacker-authored.

The adversary definition this cycle audits against is `docs/ring0/
THREAT_MODEL.md`'s Phase-39 status tail (landed by 39.1), which
quotes the normative ruling R-LDD-4 (`kernel/docs/
ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md`, RATIFIED Phase 29.1)
verbatim. It is reproduced here so the brief stands alone:

> **Guest-RAM TCB honesty.** Guest RAM is the adversary's own address
> space: every value the door layer reads back out of it — DDENV
> contents, virtqueue descriptor/ring contents, cfg-space contents —
> is adversary-controlled input. R-LDD-4 verbatim: *"The kernel
> therefore treats data crossing from the LDD (D3/N1 replies,
> virtqueue contents) as hostile input — the same rule that already
> binds `virtio-core` consumers (EN-03, typed errors, no silent
> success)."* The trust class is the R0\_8 §7.3 honesty row verbatim:
> *"`vmm` (and therefore the guest) is in the guest-RAM TCB for the
> frames it holds, and in the DMA TCB of its `DmaDomain` for the
> devices it claims. It is **not** in the kernel TCB, the capability
> TCB, or any other domain's TCB."*

> **The compromised guest's reach (R-LDD-4 verbatim):** *"its own
> guest RAM, DMA within its `DmaDomain` (GPA-identity mapped guest RAM
> — INV-PT-1), its vsock peer (`vmm`), and whatever the services it
> publishes accept as input."*

> **Its boundary (R-LDD-4 verbatim):** *"It cannot reach: other
> domains' memory, capabilities it was not delegated, the kernel,
> other devices."*

The DMA half of that boundary carries one emulated proof, named
verbatim in the tail: the 37.2 containment verdict (QEMU 6.2
`intel-iommu` under TCG, `tools/run-r37-2-tcg.sh`,
`kernel/logs/r37-2/ptvblk-ir1/`; sidecar
`kernel/logs/solo-integration/r37-2-tcg.cmd.txt`) — a device claimed
into the guest's `DmaDomain` DMA-read an unmapped IOVA (`0x8400000`)
and the domain was contained to `Quarantined`,
`containment_confirmed=true`, while kernel and other domains' memory
stayed out of reach. **TCG proves the emulated path only** (P39-R4 /
R-LDD-9): no guest executes under TCG (MissingInvariantTsc —
DQ-29-1's answer stands), and every guest-executing or silicon leg in
this brief is K/HW-parked run-ready, self-labeled "not evidence".
Treat every TCG-derived bound in §4 as *emulated-path* bound, never a
hardware claim.

## 3. Orientation (an auditor who has not read this repo)

Layout terms used below:

- `kernel/src/` — Ring 0. `syscall/mod.rs` is the door dispatch (one
  arm per `SYS_*`); `cap/space.rs` is the capability space (every
  door resolves caps through it); `vm.rs` is the hypervisor object
  layer (`VmExit`, `VcpuObject`, `GuestMemoryObject`);
  `arch/x86_64/{svm.rs,vmx.rs,smp.rs}` the hardware backends.
- `shared/src/` — wire contracts shared by kernel and userland
  (`ddenv.rs` device-environment block, `d3_contract.rs`/`d3_session.
  rs`/`g3_contract.rs` the D3 wire, `syscall_abi.rs` the door table).
- `vmm_smoke/` — the reference vmm **domain** (Ring 3). `src/virtio/`
  is the device-model tree (`queue.rs` the split-queue engine,
  `pci.rs` the virtio-pci transport, `vsock.rs`/`console.rs`/
  `guestmem.rs`); `src/pt/` the passthrough tree (`bookkeep.rs`
  INV-PT-1, `msi.rs` the MSI-X model, `cfgshadow.rs` the config-space
  shadow); `src/pt_leg.rs` the real-hardware legs.
- Provider domains that decode the D3 wire: `vfs_server/src/main.rs`,
  `crates/virtio-blk-driver/src/main.rs`.
- `kernel/tests/r01a-host/` — the host-side pin suite (cargo test;
  mounts kernel + `vmm_smoke` sources via `#[path]` and pins
  structural/behavioral claims; current floor 2515 passed / 0 failed
  / 19 ignored + 19 doctests). Files cited as `rXX_Y` below are
  `kernel/tests/r01a-host/src/rXX_Y.rs`.
- `conformance/blk/` — the blk provider conformance oracle
  (`loopback.rs` carries a mutation hook: deliberate-breakage legs
  used as adversarial-provider proofs).
- `kernel/logs/` — run records; `kernel/logs/solo-integration/`
  per-lane sidecars (`*.cmd.txt`); `kernel/logs/r37-2/`,
  `kernel/logs/r38-2/` the TCG passthrough legs.
- `docs/ring0/` — normative Ring-0 docs (never edited by this audit).

## 4. Scope (in)

The scope is PLAN-PHASE39 row 39.2's verbatim set — six surfaces.
Each item gives: the surface (file:line at the pinned HEAD), what a
hostile stream can ask for, the coverage that already exists (pins /
logs), and the named gaps (what is *not* covered — each a candidate
finding, not a claimed defect).

### 4.1 `vmm` exit dispatch — the domain-side exit handlers + the door layer's `VCPU_RUN` fold

**Surface.**

- `kernel/src/syscall/mod.rs:5069-5119` — `SYS_VCPU_RUN` arm: the
  caller thread becomes the *runner* (`enter_vcpu_run` publishes the
  TCB `active_vcpu` marker, `kernel/src/sched/scheduler.rs:1789` —
  `delete_thread` refuses while set), resolves the vCPU under
  `CAP_SPACE` via `vcpu_run_prepare`
  (`kernel/src/cap/space.rs:6139-6177` — `Vcpu` cap + `WRITE` + live
  CDT, then hands back raw object pointers), runs, and encodes the
  exit into `RDX`/`R8`/`R9` via `VmExit::encode`
  (`kernel/src/vm.rs:377-452`; kinds `VCPU_RUN_EXIT_*` 0–16).
- `kernel/src/vm.rs:1346-1493` — `VcpuObject::run`: the fold proper.
  Holds the vCPU latch for the whole in-flight `vmrun`; `dying`
  refusal; `Parked → Entered`; publishes `resident_cpu` (:1384);
  consumes an entry kick (:1385); dispatches ModelOnly / SVM / VMX
  (:1391-1466); currency records only when `entered_backend`; back to
  `Parked` (:1490).
- `kernel/src/vm.rs:2085-2201` — `svm_vcpu_run`: P29-R5 gates on the
  guest-visible control fields the domain rewrites (NRIPS/NP
  :2096-2101); BSP-only :2106; VMCB intercept arms :2122-2134; the
  `svm_vmrun_stub` :2161; `SvmExitRecord` build :2175-2186; fold-side
  kick consume :2197-2199.
- `kernel/src/vm.rs:1962-2046` — `svm_exitcode_to_vmexit`: a *total*
  mapping (P29-R6) — unmapped exitcodes surface as
  `VmExit::Unknown { raw }`, the raw hardware exitcode delivered to
  Ring 3.
- `kernel/src/arch/x86_64/vmx.rs` — `handle_vmexit` (:3244), the VMX
  twin's exit handler (host-gated at runtime; source-reviewable).
- Domain side: `vmm_smoke/src/main.rs` — the bounded run loop
  (:469-501), `MAX_EXITS = 8` (:144-151, an anti-non-termination
  bound, smoke-local), `describe_exit` (:202-219).
- Intercept arms a domain may request: `SYS_VM_SET_IO_INTERCEPT`
  (`syscall/mod.rs:5054` → `cap/space.rs:6111`), `SYS_VM_SET_MSR_
  INTERCEPT` (`:5039` → `cap/space.rs:6085`), `SYS_VCPU_PAUSE`
  (`:5121` → `space.rs:6176`), `SYS_VM_INJECT_INTERRUPT`
  (`:5023` → `space.rs:6050`).

**What a hostile exit stream can ask for.** The guest chooses which
armed intercept fires, at what rate, and with what payload (port,
size, value for PIO; MSR id/value for MSR ops; leaf/subleaf for
CPUID; GPA/access for NPT faults). A guest-controlled stream is a
request stream to the domain's dispatch — and, through the domain, a
stream of door calls to the kernel.

**Coverage.** `r29_4` (5 pins: NRIPS ordering, total EXITCODE→VmExit
table exercised host-side on the mounted `vm.rs`, svm.rs twin-const
drift); `r05_vmexit_decode` (§3 taxonomy skeleton); `r36_1` (kick
consume at entry + fold — see 4.5). ModelOnly path host-mounted;
`run-r29-4` leg prints the refusal marker under TCG.

**Named gaps.** (a) No KVM on this box and no guest executes under
TCG — a *real* `vmrun` exit stream was never driven by a hostile
guest; the P29-R5 gates are pinned pass-by-refusal, never exercised
with a malicious control-field write mid-flight. (b) `VmExit::Unknown
{ raw }` surfaces raw exitcodes to Ring 3 — sanctioned today (P29-R6
totality), but the information flow is the auditor's to confirm
(payload bits a guest should not learn). (c) Exit rate is kernel-
unbounded — one `vmrun`+door round trip per exit; a guest that can
force exits burns the runner CPU (the only bound, `MAX_EXITS`, is
domain policy, not kernel enforcement). (d) A guest that never exits
pins its runner thread (`active_vcpu` marker held → `delete_thread`
refusal). (e) The VMX leg is source-reviewed only (host gate returns
`UnsupportedBackendFeature`; never executed anywhere).

### 4.2 virtio-pci/virtqueue models — `vmm_smoke/src/virtio/` (split-queue walk under hostile indices/lengths)

**Surface.**

- `vmm_smoke/src/virtio/queue.rs` (1019 lines, `#![forbid(unsafe_
  code)]`) — the split-queue engine: `QueueLayout::compute` (:283);
  `desc_entry` (:498), `avail_idx` (:531), `avail_ring` (:540);
  `walk_chain` (:767-839 — head < qsize, visited-bitmap cycle
  detection, `VIRTQ_DESC_F_KNOWN`-only flags, negotiated-indirect
  only, `check_buffer` :647-662 in-RAM bound, `total_bytes`
  `checked_add`, `ChainTooLong` at qsize); `walk_indirect` (:846-900 —
  len ≠ 0, len % 16, 16-aligned, in-RAM, ≤ `MAX_INDIRECT_ENTRIES`
  65536); `walk_indirect_table` (:694-756 — nested indirect refused);
  `pop_avail` (:909+ — the cursor is *not* advanced on `Err`, the
  queue lands `NEEDS_RESET`); `pending_avail` (:616); `needs_irq` /
  `vring_need_event` (:984/:1006). Constants: `DESC_ENTRY_BYTES` 16,
  `MAX_QSIZE` 32768, `VISITED_WORDS` 1024.
- `vmm_smoke/src/virtio/guestmem.rs` — `GuestMem`, the only bridge
  into guest RAM the models use: `check` :109, `check_aligned` :125,
  `copy_out` :133, `copy_in` :142, `read/write_obj` :149-173.
- `vmm_smoke/src/virtio/pci.rs` (1391 lines) — the virtio-pci device:
  cfg-space negotiation, doorbell, MSI-X core.
- `vmm_smoke/src/virtio/vsock.rs` (1865 lines) — the vsock frame
  parser (r31_4's pinned parser; 39.3's corpus seed);
  `vmm_smoke/src/virtio/console.rs`.
- Adjacent kernel surface (the doors the domain rides):
  `SYS_VIRTIO_SETUP_QUEUE` (`syscall/mod.rs:4498` — takes qsize +
  desc/avail/used GPAs from the caller and programs them into the
  device's common cfg; `frame.rsi as u16`/`frame.rdx as u16`
  truncations at :4514/:4516), `SYS_VIRTIO_NOTIFY` (:4538),
  `SYS_VIRTIO_READ_ISR` (:4567), `SYS_VIRTIO_DMA_MAP` (:4724 — see
  4.4).

**What a hostile stream can ask for.** The guest authors every
descriptor, ring entry, avail idx, event_idx, and cfg write the
models consume — the canonical split-queue hostile-input class:
invalid/aliasing indices, over-length chains, indirect-of-indirect,
cyclic chains, buffers pointing at the queue's own metadata,
event-idx suppression games, mid-walk mutation.

**Coverage.** `r31_1` (transport + queue engine pins), `r31_2` (14
pins — the P31-R8 hostile-input suite: routed-and-illegal vs
legal-and-bad across cfg writes, doorbell GPA, every byte of queue
state), `r31_3` (console), `r31_4` (vsock wire bytes as pins),
`r31_5` (VB1 codec). `GuestMem` host image + `Geom` helpers in
`r31_2`'s harness.

**Named gaps.** (a) **Coverage-in-progress, named verbatim:** 39.3
authors `conformance/fuzz/` harnesses over this surface — absent at
the pinned HEAD (`conformance/` holds only blk/blk-tcg-client/assist
trees); cite it as pending, never as existing coverage. (b) **TOCTOU**
— every `GuestMem` access is a fresh read of guest RAM; `pop_avail`
reads the avail idx, then the ring slot, then each 16-byte descriptor
entry as separate snapshots — a guest may mutate between reads, so
the chain the walk validates and the chain the device consumes can
diverge (bounded to guest RAM, but ordering-confusion is in reach).
(c) **Aliasing** — a WRITE descriptor may point at the desc/avail/
used tables themselves; in-RAM is the only gate, so device
used-writes can corrupt the guest's own structures (bounded — but
does any consumer trust `used` contents a guest could have forged?
`used` is device-writable *and* guest-writable). (d) Walk cost is
`O(qsize)` per avail advance under a bitmap — 32768-entry chains are
legal input; CPU-burn is the model's own budget. (e) `total_bytes`
bound is the spec's u32 wrap check, not any staging capacity —
staging consumers' assumptions are worth tracing. (f)
`SYS_VIRTIO_SETUP_QUEUE` truncates caller args (`as u16`) and
programs caller-supplied ring GPAs into the real device's common cfg
with no check that they are the guest's queue region — the SLPT is
the only fence between the device and arbitrary GPA (see 4.4's
triangle).

### 4.3 D3/N1 translation — the `shared/` wire surfaces the LDD publishes

**Surface.**

- `shared/src/d3_contract.rs` — the D3 wire: `HELLO` 0x30,
  `LOAD_RANGE` 0x31, `CHUNK` 0x32, `STORE_CHUNK` 0x33, `STORE_RANGE`
  0x34, `D3_VFS_HELLO` 0x40, `CLOSE`/`NEXT`/`DONE`/`ERR`/`ACK`;
  A-31-BLK v1.1 (the ratified amendment — session teardown, pull-
  cursor lifetime/lapse rules, per-op device-fault semantics that
  never poison the session). Fixed-shape messages (8-word records on
  a 128-byte `RecvOutput`).
- `shared/src/d3_session.rs` — `D3SessionTable` (bounded
  `D3_VFS_MAX_SESSIONS`/`D3_VFS_MAX_FDS`): `bind` (same-tid
  idempotent; full → `D3_VFS_ERR_SESSIONS_FULL`), `find`, `release`,
  `owns_fd`, `add_fd` — cross-session isolation is a token match.
- The decoders (the hostile-input rule's concrete form — spread
  across provider domains, no single wire decoder):
  `vfs_server/src/main.rs` op dispatch (~:476-660 — HELLO bind,
  CLOSE release, NEXT pull, OPEN/READ/LS/STAT; typed `d3_vfs_err`);
  `crates/virtio-blk-driver/src/main.rs` provider loop (~:1990-2185 —
  HELLO/CLOSE epoch, `busy`/`no-hello` gates, `LOAD_RANGE` bound
  `count == 0 || count > D3_MAX_SECTORS || byte_len > 2048`,
  `D3_OP_NEXT` per-word pull from `STREAM_OFF`/`STREAM_LEN`,
  `STORE_CHUNK` `off + D3_CHUNK_BYTES > 2048` bound, `STORE_RANGE`,
  `unknown-op`; the 2048-byte `PROVIDER_STAGE`).
  `shared/src/g3_contract.rs:44` — `D3_MAX_SECTORS = 4`.
- `conformance/blk/src/loopback.rs` — the `Mutation` enum, the
  adversarial-provider oracles: `DropDone`, `WrongChunkOffset`,
  `CorruptPayload`, `StickyPull`, `StrictHello`, `StrictClose`,
  `NoErrOnOversized`, `NoBusyOnForeignHello`, `NoBusyOnForeignClose`,
  `NoAckOnStoreChunk` — deliberate-breakage legs used as the
  provider-side hostile-input proof.
- **The N1 half is absent** — `shared/src/n1_contract.rs` does not
  exist. The net-provider contract is the roadmap's Phase-34
  milestone (34-K1), K-parked wholesale
  (`kernel/logs/r36-k/NOTES.md:1584`, `kernel/logs/r37-k/NOTES.md:
  1690`); R-34-1 names the intended shape (HELLO/TX\_FRAME/RX\_FRAME/
  LINK/ERR over Endpoint IPC + a shared-frame ring). There is no
  decoder, no provider, no wire — the N1 half of this scope item is a
  named gap *by construction*, not coverable surface.

**What a hostile stream can ask for.** A peer (the guest, another
domain, or a rogue provider) authors every op word, session token, fd
token, cursor, lba, count, offset, and payload word the provider
reads — classic wire-decoder hostile input: HELLO floods, foreign-
token rides, oversized ranges, stale pull cursors, op-ordering
abuse, ERR-forging.

**Coverage.** `r27_x`/`r28_x` (D3 session pins), `r29_2` (BLK-CONF
oracle port), `r31_6` (the A-31-BLK amendment pins — teardown,
cursor lapse, per-op fault), `r31_7` (the F-30-05-1 corrective —
used-entry consume on *every* path including error legs),
`conformance/blk` oracle + `blk-tcg-client` TCG legs, the mutation
hooks as deliberate-breakage proofs. The 39.1 tail's R-LDD-4 row
(§2) is the rule under audit.

**Named gaps.** (a) **N1 absent** (above). (b) Decode is spread
across provider domains — no single wire decoder; inconsistent
refusal taxonomies between `vfs_server` and `virtio-blk-driver` are
a coherence question the audit may test. (c) HELLO flood →
`SESSIONS_FULL` starves legitimate clients (bounded by design —
availability class, not memory safety). (d) The `LOAD_RANGE`/
`STORE_RANGE` bound computes `byte_len = count * 512` *before* the
`count` check (eager multiply-then-check — a `count` near 2^54 wraps
`byte_len` in release and panics in debug; the `count > 4` check
still rejects it — evaluation-order shape worth one audit look).
(e) A cap-deposit rides the HELLO — forged or misdelivered caps are
in the wire's reach; `D3_SVC_HANDOFF` likewise. (f) Carried opens:
F-30-05-3, n-31-6 (the STORE_CHUNK carry) — still open at the
pinned HEAD, not filed here as findings. (g) Session isolation rests
on `owns_fd`/tid matching — an op carrying another session's fd
token is the intended hostile shape.

### 4.4 `GMEM_MAP_IOMEM` + INV-PT-1 — the IoMem claim → guest-NPT-map → identity-DMA triangle

**Surface.**

- The claim-mint side (A-38-1): `kernel/src/cap/space.rs:2727`
  `device_claim` — per-window chunk enumeration
  (:2860-2900) driven by `ddenv::iomem_chunk_size_bits`
  (`shared/src/ddenv.rs:88-101` — greatest admitted granule in
  `{30,21,12}` dividing phys, re-picked per offset), `MAX_CLAIM_
  IOMEM_MINTS` 192 (:1084), `MAX_CLAIM_WINDOW` (:1089); per-chunk
  `ClaimSlot::IoMem`; the plan→preflight→install ordering (every
  capacity check before the first mutation); `MAX_CLAIM_IOMEM_
  PAGES` 72 (the whole-set bound, `r33_6`-pinned).
- `shared/src/ddenv.rs` — the DDENV v2 block itself (`DDEV` magic
  :20, `VERSION` 2 :27, `MAX_DEVICES` 8/`MMIO` 4/`IRQ` 2,
  `DDENV_MAP_VADDR 0x0000_7FFF_FD00_0000` :45, `IOMEM_CHUNK_SIZE_
  BITS [30,21,12]` :81, `window_chunk_count` :103,
  `Ddenv::corroborate` :295-358 — the A-38-1 per-chunk cap_slot run
  init authors).
- The door: `SYS_GMEM_MAP_IOMEM` (`syscall/mod.rs:4984`) →
  `cap/space.rs:5857-5922` `gmem_map_iomem` — `WRITE` on both caps,
  live CDTs, `cap_names_live_object`, leaf-granule gate (:5896),
  `owner_cspace_root == caller` (:5902), **P32-R7 exclusivity**
  (:5914-5921 — one IoMem extent ↔ one gmem across *all* gmems),
  `hpa_end` `checked_add` — → `GuestMemoryObject::map_iomem`
  (`kernel/src/vm.rs:701` — `EXEC` refused :709, UC leaf,
  backend dispatch :926 incl. the A-38-1 2 MiB/1 GiB PS leaves).
- `SYS_GMEM_UNMAP` (`syscall/mod.rs:5010`) → `space.rs:6023-6044`
  → `gmem.unmap_4k` — **no attach/refcount gate on in-flight DMA**.
- The identity-DMA side: `SYS_VIRTIO_DMA_MAP` (:4724 —
  `entry.authority.authorize(vaddr, len, perms)`, alignment +
  `validate_dma_window` contiguity proof, then
  `dma_map_and_record` :5754 — stamp+bdf recorded under one
  table-lock hold → `iommu::map_domain_iova` SLPT iova→hpa +
  `record_window`), `SYS_VIRTIO_DMA_UNMAP` (:4783), `SYS_DMA_MAP`
  (:5243), `SYS_DMA_UNMAP` (:5270), `SYS_DMA_ATTACH_DEVICE`
  (:5323).
- INV-PT-1 (P32-R5): `vmm_smoke/src/pt/bookkeep.rs` — `PageSet`
  insert/remove/set_eq; `note_gmem_map/unmap`, `note_iomem_map/
  unmap` (:233-250); `dma_map` :253-262, `dma_unmap` :269+; the
  **attach gate** :282-309 — attach is refused unless
  `dma_map == gmem_map` (the identity triangle's set-equality
  statement); `order_log` :347.

**What a lying record or a racing unmap buys the adversary.** The
triangle is: claim mints IoMem chunks → `GMEM_MAP_IOMEM` maps them
into the guest's NPT/EPT → `*_DMA_MAP` identity-maps the guest's RAM
into the device's SLPT → attach checks the two sets equal. The
adversary's levers: (i) a record/DDENV shape whose declared window
mints chunks the domain then maps somewhere unintended (the
record→cap corroboration is init-authored, the domain's readback is
its own consistency problem); (ii) `SYS_GMEM_UNMAP` racing live DMA —
the NPT leaf drops while the SLPT identity map and in-flight device
transactions stay (what does a GPA that is gone from the NPT but
still in the SLPT buy?); (iii) set divergence *after* attach —
INV-PT-1 gates attach only.

**Coverage.** `r32_3` (22 pins — the pt model + the INV-PT-1 gate,
H-pinned; TCG-exercised 32.4/32.6), `r33_6` (the 72-page whole-set
fail-closed bound), `r34_1`/`r34_2` (held-binding release lattice,
claim-attach), `r38_1` (chunk mint `{30,21,12}` + the per-page
non-regression), `r38_2` (ptgpu TCG grid, `VMM_CLAIM_SPAN` 32..160),
`r38_3` (the `iomem_chunk_size_bits` contract), `r33_1` (the cap-
chain walk), `r37_6` (`armed_notify_for_bdf` indexed). Logs:
`kernel/logs/r37-2/{pt-ir0,pt-ir1,ptvblk-ir0,ptvblk-ir1}`,
`kernel/logs/r38-2/{pt-ir0,pt-ir1,ptgpu-ir0,ptgpu-ir1,ptvblk-ir0,
ptvblk-ir1}` — the 38.1/38.2 DDENV v2 + chunk-mint + mirror machinery
the roadmap names; the 37.2 verdict (§2) is the emulated containment
proof the triangle leans on.

**Named gaps.** (a) **INV-PT-1 is attach-time only** — post-attach
`gmem_unmap` without a matching `dma_unmap` leaves the SLPT identity
map live over a GPA the guest's NPT no longer maps: device writes
into HPAs the guest cannot observe through its own NPT (a secrecy/
corruption channel — is anything re-checking set equality after
attach? nothing found; treat as candidate finding). (b) **n-34-2,
carried verbatim:** the VT-d invalidation window does not fence
posted writes — a bounded-poll + fault-probe posture documents it;
what a device can still land during the race is the audit's to
bound. (c) **A lying DDENV record** — corroborate() is init's
authoring; the domain re-derives `cap_slot` runs from the block —
a record that mints legal chunks over a *wrong* phys range maps an
IoMem the domain didn't intend (still claim-bounded, but the
record↔cap consistency is domain-trusted today). (d) DMA into a
reclaimed frame — if `gmem_unmap` frees/retypes backing while the
SLPT still maps it; reclaim/CDT is the guard — verify the unmap
ordering actually holds it closed. (e) `SETUP_QUEUE` programming
arbitrary ring GPAs (4.2f) is this triangle's consumer — the SLPT is
the only fence; an IOVA outside every window faults to `Quarantined`
(the 37.2 posture) — the audit should confirm no near-boundary
window admit. (f) The triangle's TCG legs are emulated-VT-d only;
the silicon legs are K/HW-parked (§2 honesty rule applies).

### 4.5 `VCPU_KICK` races — the 36.1 latch/IPI/fold surface under adversarial timing

**Surface.**

- `kernel/src/syscall/mod.rs:5138-5161` — `SYS_VCPU_KICK` arm →
  `cap/space.rs:6219` `vcpu_kick` (`Vcpu` + `WRITE` + valid CDT; the
  door never spins on the latch — see below).
- `kernel/src/vm.rs:1523-1568` — `VcpuObject::kick`: `try_lock`s the
  latch only to read `dying` (the latch is held for the whole
  in-flight `vmrun`, so a blocking take could never observe
  `Entered` anyway); `kick_pending.store(Release)`;
  `resident_cpu.load(Acquire)` → `send_vcpu_kick_ipi` under
  `hypervisor-svm` (`kernel/src/arch/x86_64/smp.rs:2356-2365` —
  `VCPU_KICK_IPI_VECTOR` 254).
- The fold side (consume points): entry consume
  `vm.rs:1385`, fold consume `vm.rs:2197-2199` — A-36-1's
  latch/IPI/fold triple: flag coalesces (P36-R2 — a second kick on a
  latched flag returns `Ok`), currency records only when the kick
  actually enters a backend.
- Domain side: `vmm_smoke/src/main.rs` kick legs (:671-708).

**What adversarial timing can ask for.** Kick is posted per door
call: a kicker's stream is per-call IPIs against a resident vCPU
(flag coalesces, the IPI does not); kick-vs-`vmrun`-entry races
(flag consumed at entry :1385 *and* at fold :2197 — a kick that
lands between them is seen by neither until next entry);
kick-vs-dying (`try_lock` contended → treated as in-flight — the
flag lands on a vCPU being torn down); `resident_cpu` staleness —
publish at :1384 vs the IPI read — a stale CPU id sends a spurious
IPI (cost-only, or worse if the id ever resolves wrongly).

**Coverage.** `r36_1` (10 pins — A-36-1: latch shape, consume-at-
entry, coalesce, no-currency-on-entry-kick); `r35_1`/`r35_2`
(quiesce/drain, door arms) adjacent. Emulated legs under
`kernel/logs/r36-k/`.

**Named gaps.** (a) The adversarial-timing cells that need real
concurrency or a running guest are **K-parked** — TCG cannot observe
concurrency (the same bound 37-K1/37-K2 carry; 39.6's lifecycle
matrix owns its emulated half). (b) Kick-flood = per-call IPI flood
(flag coalesces, the IPI posts per call — P36-R2's honesty row
says coalescing is about *visibility*, not delivery rate — CPU/
IPI-storm bound unmeasured). (c) `resident_cpu` staleness: publish
(:1384) → unpublish ordering vs the atomic read (:1523+) — a kick
observing a CPU the vCPU already left posts an IPI at the wrong
target (harmless if the vector's handler no-ops; verify the
handler's discipline on a foreign CPU). (d) The dying-bit read
under `try_lock` — a contended latch means "in-flight", so a kick
can land a flag on a vCPU mid-teardown; the consume-point ordering
vs the teardown path is the audit's trace.

### 4.6 MSI-X table intercept — claimed-IoMem table walks + row-77 binds over adversary-written tables

**Surface.**

- `kernel/src/syscall/mod.rs:5402-5449` — `SYS_INTERRUPT_MSI_BIND`
  (A-36-2, row 77): dead-binding reap *before* the `CAP_SPACE` hold
  (:5412), then `cap/space.rs:3271+` `interrupt_msi_bind` (the real
  impl, `#[cfg(any(feature = "virtio", test))]`): `table_index`
  ≤ 0x7FF; `VirtioDevice` + `WRITE` + live CDT;
  `ownership::binding_of` owner check; `declares_msi` via
  `claim_inventory_tree`; notification-cap resolution; out-slot
  empty; `IrAbsent` without `iommu-program` (:3392);
  `msi_vector_alloc`; **dedupe `(claim, table_index)` checked
  twice** — the m-36-1 recheck inside the insert hold (:3442+);
  `msi_bind_route`; mint of the `Interrupt` cap `(v << 16) | v`;
  `bind_cap`; outcome `{ message_addr: encode_remappable_msi_
  address, message_data: VTD_IR_MSI_DATA, irte_index, vector }`.
  Fallback stub :3567.
- `vmm_smoke/src/pt/msi.rs` (240 lines) — the domain's MSI model:
  `bind` :150-172 (calls the row-77 door → route record + authored
  pair), `program` :179-187 (records the *guest-programmed*
  vector), `notify` :194-224 (`VM_INJECT` of the guest's vector —
  never the IRTE's; `Unprogrammed` leg = evidence), `ack` :229-239,
  `MAX_MSI_ROUTES` 8; the passthrough-table policy comment P36-R3
  :20-25.
- `vmm_smoke/src/pt/cfgshadow.rs` — authored MSI (0x05) / MSI-X
  (0x11) caps (:30-50 comment): `CAP_ID_MSIX` 0x11 :110,
  `MSIX_CAP_LEN` 12 :114, `MSIX_MC_DOOR_MASK` 0xC000_0000 :116-120 —
  the guest's msg-ctrl writes forward via `device_cfg_write_msix_
  mc` while table-BIR/PBA stay read-only (:955-1000); hostile cfg
  shapes land typed errors into a `DropHistogram`.
- `vmm_smoke/src/pt_leg.rs` — the real legs: the authored
  addr/data pair written into the **real** MSI-X table through the
  claim's IoMem (volatile writes :1752-1756, :2606-2615;
  `msix_vaddr` consts :586/:624/:662; `queue_msix_vector` :1899-
  1903; `msi_phase` :1465+ — bind idx 0, ack, the dup-refusal leg,
  program guest vec, writes into shadow MSI fields).

**What adversary-written tables can ask for.** The guest writes its
MSI-X table (it owns the table memory in its own RAM — P36-R3's
policy): addr/data pairs, per-vector masks — then doorbells. The
domain walks those tables to route interrupts, the kernel binds
`table_index` to an IRTE + vector, and the domain writes the
*authored* pair into the real device's table. Every value walked is
adversary-authored; every bind consumes an IRTE/vector; every
programmed vector is guest-chosen input to `VM_INJECT`.

**Coverage.** `r36_3` (12 pins — the A-36-2 kernel matrix:
`IrAbsent`/`BandExhausted`/`KindAbsent`, IRTE + vector bands);
`r36_4` (8 pins — the vmm MSI passthrough incl. the bounded
`MSIX_MSG_CTRL_DOOR_MASK`); `r36_5` (INTx); `r36_8` (isr\_253 EOI
stub, **m-36-1** the dedupe recheck, **m-36-2** the MSI dead
letter); `r34_1` (binding release lattice); `r37_6`
(`armed_notify_for_bdf`). TCG legs under `kernel/logs/r38-2/`.

**Named gaps.** (a) **Delivery never observed** — DQ-36-7's floor:
the IRTE→APIC delivery leg has never run on this box (38-K-3/38-HW
parked); every bind pin is door-side, the wire side is unproven
emulated-or-otherwise. (b) **Guest rewrites the table post-bind** —
the table is guest RAM; after the authored pair is bound the guest
can write any addr/data it likes into its own table — what the
domain's walk does with a rewritten row on the next doorbell is
the intercept's core question (does `notify` validate, or inject
whatever the table says?). (c) `MAX_MSI_ROUTES` 8 — table_index
enumeration vs route-slot exhaustion is a bounded-capacity probe.
(d) **m-36-2 named verbatim:** the MSI dead letter — a bind whose
owner/binding dies mid-flight leaves a dead route; the reap sites
are named (`:5412`), the audit may race them. (e) `notify` injects
the *guest-programmed* vector, never the IRTE's — the guest chooses
the vector the guest sees (self-consistent, but confirm no cross-
domain vector leaks via the `(v << 16) | v` mint shape).

## 5. Excluded (do not report)

- **`docs/ring0/` normative text** — out of scope for this cycle
  (P39-R5: zero ABI rows, zero contract text; 40 owns the freeze).
  Contract-vs-source fidelity findings over R0\_E1 belong to the 40.x
  venue, not here.
- **`guest_control/` and the linux-guest emulation machinery**
  (`svm.rs`/`vmx.rs` linux regions, `build.rs` payload generator) —
  39.4's removal set; findings on dead-to-be code are waste.
  `guest_control`'s `fuzz_harness` is 39.3's corpus mine, not an
  audit target.
- **The general kernel sweep** — general kernel audit work is
  DQ-39-7(b)'s rejected expanded sweep: 40 owns the ABI/freeze
  audit, 41 the matrix. This cycle is the six surfaces above.
- **Hardware/silicon legs** — every guest-executing or real-
  hardware leg is K/HW-parked run-ready; absence of silicon
  evidence is itself *not* a finding (it is the recorded honesty
  posture). What the emulated legs *claim* about themselves is
  auditable.
- **Availability findings the design already bounds by
  construction** (e.g. `MAX_SESSIONS` starvation, `MAX_MSI_ROUTES`
  exhaustion) — file them only if the bound itself is wrong or
  unenforced.
- **Style, dead code, perf nits** outside the six surfaces.

## 6. Audit axes

1. **Hostile-input rule fidelity (R-LDD-4/EN-03):** every value
   read back out of adversary space lands a typed error or a
   bounded accept — no silent success, no unbounded trust. Trace
   each scope item's *consume* sites, not just its validate sites.
2. **Boundary hold (the R-LDD-4 boundary):** can a stream over the
   six surfaces reach other domains' memory, undelegated caps, the
   kernel, or other devices? Each item's "what it can ask for"
   enumerates the stream; the boundary is the verdict question.
3. **Posture-vs-source drift:** every bound the coverage column
   cites (bitmap walks, dedupe rechecks, attach gates, mint
   budgets) — does the source actually enforce it, at the pinned
   HEAD, on the path the adversary drives? A pin that mounts a
   different path than the adversary's is a finding.
4. **Race windows:** TOCTOU between validation and use (4.2b),
   unmap-vs-DMA (4.4a/b), kick-vs-entry/dying (4.5), bind-vs-rewrite
   (4.6b). The evidence-honesty rule bounds what can be *observed*
   here — reason about reachability even where execution is
   impossible; mark every such finding "emulated-reach / K-parked-
   observable".
5. **Resource bounds as honesty:** every `MAX_*`/`D3_*`/band limit
   — enforced before allocation, fail-closed, non-wrapping. Eager
   arithmetic that computes-then-checks (4.3d) is an axis, not a
   nit.
6. **Sanctioned passthroughs:** `Unknown{raw}` exitcodes (4.1b),
   guest-programmed vectors (4.6e), raw GPAs into device cfg
   (4.2f) — each is a deliberate hole; the audit's question is
   whether the hole is *only* as wide as sanctioned.

## 7. Pre-filed items (already dispositioned — do not re-file)

- **n-34-2** — VT-d invalidation does not fence posted writes;
  documented unfenceable, bounded-poll + fault-probe posture
  accepted. Re-open only with a new reachable consequence.
- **F-30-05-3, n-31-6** — open carries on the D3 surface (named in
  4.3f); parked rows, not new findings.
- **MissingInvariantTsc (DQ-29-1)** — no guest executes under TCG;
  the standing answer, not a finding.
- **34-K1** — the N1 milestone K-parked wholesale (named in 4.3).
- **38-K-3 / 38-HW / DQ-36-7** — MSI delivery legs parked; named
  in 4.6a.
- **m-33-1, m-36-1, m-36-2** — found-and-fixed minors with pins
  (`r33_6`, `r36_8`); the fixes' adequacy is auditable, their
  existence is not news.
- **K-parked leg inventory** — `kernel/logs/r38-k`/`r38-hw` +
  per-phase `*-k` NOTES carry the parked evidence verbatim.

## 8. Method

- Read `PLAN-PHASE39.md` row 39.2 (the scope's verbatim source) and
  the 39.1 THREAT_MODEL tail (the adversary definition) first.
- For each scope item: walk the surface list's call graph door →
  cap-space → object layer → backend; enumerate every read of
  adversary-authored state; check the bound on each against §6's
  axes.
- The host pins (`kernel/tests/r01a-host`) are the machine-checkable
  claims — reproduce any bound they assert before trusting it;
  treat a pin that mounts a different path (host shim vs door path)
  as a drift suspect (axis 3).
- `conformance/blk`'s `Mutation` enum is the adversarial-provider
  precedent — the same deliberate-breakage pattern is the expected
  shape for findings that need a concrete trigger.
- Nothing on this box executes a guest or real concurrency: reason
  statically, label every race finding with its observability class
  (§6.4), never claim dynamic reproduction.
- Read-only. Do not modify the tree; do not "fix" a finding; report.

## 9. Output

A findings report keyed to the six scope items, each entry:

- **surface** (file:line at the pinned HEAD),
- **stream** (what the adversary sends and over which door/ring),
- **reach** (which R-LDD-4 reach class it lands in — own RAM /
  DmaDomain DMA / vsock peer / published-service input — or which
  boundary class it violates),
- **bound analysis** (the enforced bound, the bypass or absence,
  the observability class: host-pinned / TCG-emulated /
  K-or-HW-parked / static-only),
- **severity + a minimal trigger sketch** (deliberate-breakage
  shape preferred, per §8).

Plus a closing verdict for the cycle: **CONFORMANT** or
**findings-filed** — the cycle's verdict, recorded by the
architect, never pre-written here. Until then the record stands:
`audit: brief delivered, cycle pending`.

## 10. Rules

- The audit is against the pinned HEAD `0978ca22` on
  `hoplite/parion-f1e092d0` — cite file:line from it.
- The adversary definition is §2 verbatim — scope arguments resolve
  against R-LDD-4's reach/boundary lists, not intuition.
- Never claim a hardware/dynamic verdict from emulated or static
  evidence; the honesty classes in §6.4 are mandatory labels.
- Do not report the §5 exclusions; do not re-file §7.
- Findings are defects of the *bound or its enforcement* — a
  documented, sanctioned, bounded gap is context, not a finding.
- The HOLD above is the cycle's state; nothing in this brief
  pre-judges the cycle's result.
