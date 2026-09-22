# AUDIT-REPORT-PHASE39-39.2 — the external adversarial audit cycle

**Engagement:** `docs/audits/AUDIT-BRIEF-PHASE39-39.2.md` — the Phase-39.2
external adversarial audit cycle commissioned by the architect, discharging
the recorded HOLD `audit: brief delivered, cycle pending`.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, current HEAD
`4955721b` (the commissioning note directs the cycle at current HEAD; the
brief's `0978ca22` pins are re-anchored below — §A).

**Adversary:** R-LDD-4 verbatim — a compromised guest. Reach: (a) its own
guest RAM, (b) DMA traffic within its own `DmaDomain` (GPA-identity,
INV-PT-1), (c) its vsock peer (the vmm) as input, (d) published-service
input. Boundary: other domains' memory, undelegated caps, the kernel,
other devices.

**Method:** door → cap-space → object → backend call-graph walk per §8;
every read of adversary-authored state enumerated; host pins reproduced
before trusting (§C); races labeled by observability class (§6.4);
static-only reasoning labeled, never claimed dynamic.

**Verdict: `findings-filed`** — 2 findings (1 MAJOR boundary defect,
1 MAJOR fail-closed defect), 0 critical, context register below. The
record moves from `cycle pending` to `cycle delivered: findings-filed`.

---

## A. Pinned-vs-current anchor drift table

Every §4 cite re-anchored by content search at `4955721b`. Kernel-side
anchors shifted +15/+41 (a mid-file insertion above the door layer and
the new 41.2 VMX decode model in `vm.rs`); domain-side files
(`vmm_smoke/`, `shared/`) are verbatim at pinned positions.

| brief cite (pinned `0978ca22`) | current `4955721b` | disposition |
|---|---|---|
| `syscall/mod.rs:5069-5119` SYS_VCPU_RUN arm | `syscall/mod.rs:5084-5135` | +15, verbatim arm (marker→CAP_SPACE→run→encode order intact) |
| `sched/scheduler.rs:1789` `enter_vcpu_run` | `sched/scheduler.rs:1788` | verbatim, −1 |
| `cap/space.rs:6139-6177` `vcpu_run_prepare` | `cap/space.rs:6180-6216` | +41, verbatim gates (Vcpu+WRITE+live CDT→raw ptrs) |
| `vm.rs:1346-1493` `VcpuObject::run` | `vm.rs:1346-1491` | verbatim at pin (dying refusal, Parked→Entered, publish :1383, entry consume :1385, `entered_backend` currency rule, Parked on every return :1490-1491) |
| `vm.rs:2085-2201` `svm_vcpu_run` | `vm.rs:2344-2480` | +259 — the Phase-41.2 `vmx_exit_reason_to_vmexit` block (:2148-2329) inserted above it; the function itself verbatim incl. P29-R5 NRIPS/NP gates, BSP-only, `SvmExitRecord`, fold consume :2474-2476 |
| `vm.rs:1962-2046` `svm_exitcode_to_vmexit` | `vm.rs:1962-2046` | verbatim — total decoder, `other => Unknown{raw}` terminal arm |
| `vm.rs:377` `VmExit` enum / encode | `vm.rs:377-452` | verbatim — 17 kinds + `encode` (Unknown{raw}→RDX, guest-authored payloads only; `ExternalInterrupt{vector}` carries the parked host LAPIC vector — the one host-derived scalar, sanctioned DQ-29-8) |
| `arch/x86_64/vmx.rs` `handle_vmexit` (:3244) | `vmx.rs:1149` | **dead cite** — the full VMX decode region removed post-pin at 39.4 (`720ca22`); survives as a print-and-Stop skeleton; the decode model re-formed as `vm.rs:2148-2329` (`#[allow(dead_code)]`, K-Intel carrier unwired) |
| `syscall/mod.rs:5023` `SYS_VM_INJECT_INTERRUPT` | `syscall/mod.rs:5038` | +15; impl `space.rs:6050` → `:6091` (+41) |
| `syscall/mod.rs:5039` `SYS_VM_SET_MSR_INTERCEPT` | `syscall/mod.rs:5054` | +15; impl `space.rs:6085` → `:6126` (+41) |
| `syscall/mod.rs:5054` `SYS_VM_SET_IO_INTERCEPT` | `syscall/mod.rs:5069` | +15; impl `space.rs:6111` → `:6152` (+41) |
| `syscall/mod.rs:5121` `SYS_VCPU_PAUSE` | `syscall/mod.rs:5136` | +15; impl `space.rs:6176` → `:6217` (+41) |
| `syscall/mod.rs:5138-5161` `SYS_VCPU_KICK` | `syscall/mod.rs:5153-5176` | +15; impl `space.rs:6219` → `:6260` (+41) |
| `vm.rs:1523-1568` `VcpuObject::kick` | `vm.rs:1544-1570` | re-anchored +21 — verbatim logic (try_lock for dying bit only, flag Release, resident Acquire, IPI under `hypervisor-svm` cfg) |
| `arch/x86_64/smp.rs:2356-2365` `send_vcpu_kick_ipi` | `smp.rs:2360-2375` | +4, verbatim (vector 254, IDT stub EOIs) |
| `vmm_smoke/src/virtio/queue.rs` (:38/:61/:64/:647/:694/:767/:846/:909/:943/:984/:1006) | same | verbatim at every pinned line — file untouched post-pin |
| `vmm_smoke/src/virtio/guestmem.rs` (:109/:125/:133/:142/:149) | same | verbatim |
| `vmm_smoke/src/pt/*.rs` (bookkeep :285/:309; msi :46/:150/:179/:194; cfgshadow :110/:114/:120/:955-1000) | same | verbatim |
| `syscall/mod.rs:4498` `SYS_VIRTIO_SETUP_QUEUE` | `syscall/mod.rs:4513` | +15; truncations pin :4514/:4516 → current `:4533-4534` (`frame.rsi as u16`, `frame.rdx as u16` inside the `setup_queue` call) |
| `syscall/mod.rs:4538` `SYS_VIRTIO_NOTIFY` | `syscall/mod.rs:4553` | +15, verbatim |
| `syscall/mod.rs:4567` `SYS_VIRTIO_READ_ISR` | `syscall/mod.rs:4588` | +21, verbatim |
| `syscall/mod.rs:4724` `SYS_VIRTIO_DMA_MAP` | `syscall/mod.rs:4739` | +15 — arm verbatim incl. `entry.authority.authorize` + `validate_dma_window` + `dma_map_and_record` chain |
| `syscall/mod.rs:4783` `SYS_VIRTIO_DMA_UNMAP` | `syscall/mod.rs:4798` | +15, verbatim |
| `syscall/mod.rs:5243` `SYS_DMA_MAP` | `syscall/mod.rs:5258` | +15; impl `dma_domain_map` `space.rs:3968` (+refcount :4077) |
| `syscall/mod.rs:5270` `SYS_DMA_UNMAP` | `syscall/mod.rs:5285` | +15; impl `dma_domain_unmap` `space.rs:4090` (exact-match, saturating decrement :4129) |
| `syscall/mod.rs:5323` `SYS_DMA_ATTACH_DEVICE` | `syscall/mod.rs:5338` | +15; impl `dma_domain_attach_device` `space.rs:4810` (lifecycle gate `Created\|Active` stands — 39.6-corr) |
| `dma_map_and_record` pin `:5754` | `syscall/mod.rs:5769` | +15, verbatim — **no frame retention** (finding F-39-2-A) |
| `cap/space.rs:2727` claim mint / chunk loop `:2860-2900` | `device_claim` `:2739`, chunk-mint loop `:2843-2895` | re-anchored; `MAX_CLAIM_IOMEM_MINTS` 192 `:1084` verbatim — the pinned `MAX_CLAIM_IOMEM_PAGES` 72 whole-set bound is a sanctioned rename to per-chunk mint granularity (A-38-1); bound still enforced at `:2884` — **drift note, not a finding**; `r33_6`'s doc header still names the old constant (nit) |
| `syscall/mod.rs:4984` `SYS_GMEM_MAP_IOMEM` | `syscall/mod.rs:4999` | +15; impl `gmem_map_iomem` pin `space.rs:5857-5922` → `:5898-5963` (+41) — all gates verbatim (WRITE×2, live CDTs, `cap_names_live_object`, leaf-granule {12,21,30} :5936, `owner_cspace_root` :5944, `hpa_end` `checked_add` :5947, P32-R7 exclusivity :5952-5959) |
| `syscall/mod.rs:5010` `SYS_GMEM_UNMAP` | `syscall/mod.rs:5023` | +13; impl pin `space.rs:6023-6044` → `:6064-6084` (+41) — WRITE+CDT→`unmap_4k`, **no DMA consult** (triangle leg, see F-39-2-A) |
| `syscall/mod.rs:5402-5449` `SYS_INTERRUPT_MSI_BIND` | `syscall/mod.rs:5417-5464` | +15; `reap_dead_bound_interrupts` pin `:5412` → current `:5427` (before CAP_SPACE hold — correct ordering); impl pin `cap/space.rs:3271` → `:3273` (+2) — dedupe twice (pre-route + in-insert-hold, m-36-1), vector-before-route band ordering, full unwind discipline |
| `shared/src/d3_contract.rs:121-123` `D3_CHUNK_BYTES`=48 | same | verbatim |
| `shared/src/g3_contract.rs:44` `D3_MAX_SECTORS`=4 | same | verbatim |
| `shared/src/d3_session.rs` (238) | same | verbatim — bounded tables, per-tid `find` isolation |
| `crates/virtio-blk-driver/src/main.rs` provider loop ~:1990-2185 | mailbox decoder :1915-1993, door decoder :1993-2160 | two decode sites verbatim-shaped; **STORE_CHUNK bound defect present in both (F-39-2-B: :1949, :2139)** |
| `guest_control/` + svm.rs/vmx.rs linux-guest regions | removed post-pin at 39.4 (`720ca22`) | **moot post-removal** — §5's own exclusion; recorded, never audited |

---

## B. Surface dispositions

### 4.1 — `vmm` exit dispatch + the `VCPU_RUN` fold: **CONFORMANT** (part-moot post-removal)

Walked: `SYS_VCPU_RUN` arm (:5084) → `enter_vcpu_run` (:1788) →
`vcpu_run_prepare` (:6180) → `VcpuObject::run` (:1346) →
`svm_vcpu_run` (:2344) → `svm_exitcode_to_vmexit` (:1962) → `encode` (:414).

- **Hostile-input fidelity:** the fold's exit payload comes from
  `SvmExitRecord` — exitcode + hardware-typed exitinfo fields, all
  guest-own-exit data; `encode` publishes kinds 0-16 + `Unknown{raw}`.
  The only host-derived scalar reaching ring 3 is
  `ExternalInterrupt{vector}` (the parked LAPIC vector number) —
  sanctioned by DQ-29-8's host-tick-as-exit design; a u8 allocation
  detail, bounded, context.
- **Boundary:** `vcpu_run_prepare` resolves Vcpu+Vm+GuestMemory under
  `CAP_SPACE` with live-CDT checks, then drops the lock before `run` —
  the `active_vcpu` marker is published **before** `CAP_SPACE` is taken
  and `delete_thread`'s authoritative in-hold re-check (:3487) sees it
  even across the prepare→run window; `PinReason::VcpuInFlight` covers
  the same window for frame/object reclaim. The latch spans the whole
  `vmrun`; `dying` refusal precedes entry; `entered_backend` prevents
  refused arms fabricating currency; `Parked`+`resident_cpu=NONE` on
  every return path. Conformant.
- **Posture-vs-source drift:** none — `svm_exitcode_to_vmexit` is total
  (`other => Unknown{raw}`), mounted exactly as `r29_3`/the door claims.
- **Races:** kick-vs-entry resolved at two consume points (entry :1385,
  fold :2474) — a kick latched between publish and consume is caught;
  a mid-flight kick lands at the fold; a post-fold kick stays pending
  for the next entry. The `resident_cpu` staleness window (publish→IPI
  read) is bounded to a spurious IPI on the BSP (fixture is
  single-CPU; IDT stub EOIs — 4.5). Labeled: **K-or-HW-parked** for the
  multi-CPU variant (no SMP guest executes here); the BSP-ordering legs
  are static-verified.
- **Resource bounds:** exit rate is kernel-unbounded — the only bound
  is `MAX_EXITS` 8 (`vmm_smoke/src/main.rs:146`) — domain policy, not
  kernel enforcement. Bounded by construction: the runner is the
  caller's own thread burning its own scheduling share; the armed INTR
  intercept + host ticks force exits (DQ-29-8), so a "never exits"
  guest cannot pin its runner past the next tick; `delete_thread`
  refusal is until the in-flight run returns. Availability bounded →
  context (§5).
- **Sanctioned passthroughs:** `Unknown{raw}` is as wide as sanctioned
  (the guest's own exitcode — P29-R6 totality); guest vectors via
  `SYS_VM_INJECT_INTERRUPT` land in the guest's own VMCB `int_vector`
  — self-targeted, no bound needed; MSR/IO intercept arms bound the
  guest's own intercept space only.
- **Moot post-removal:** the pinned `vmx.rs:3244` `handle_vmexit`
  in-kernel decode died at `720ca22`; the surviving skeleton (:1149)
  prints ctx and returns `Stop`; the 41.2 `vmx_exit_reason_to_vmexit`
  model (:2148-2329) is total but `#[allow(dead_code)]`-unwired — its
  carrier is the K-Intel leg, outside this cycle's emulated evidence.

### 4.2 — virtio-pci/virtqueue models: **CONFORMANT**

Walked: `vmm_smoke/src/virtio/queue.rs` whole engine + `guestmem.rs` +
`vsock.rs`/`console.rs` consumers + the door surface
(`SYS_VIRTIO_SETUP_QUEUE` :4513, `SYS_VIRTIO_NOTIFY` :4553,
`SYS_VIRTIO_READ_ISR` :4588) + `virtio/transport.rs::setup_queue` (:339).

- **Hostile-input fidelity — validate-and-consume are the same bytes:**
  `pop_avail` reads `avail_idx` once (:909+), `avail_ring(slot)` once,
  `desc_entry` once per link — every read a fresh `copy_out` snapshot
  into locals; the device consumes the `ValidatedDesc` snapshot, never
  the live table. A guest mutating the table between reads diverges
  only its own view — ordering confusion bounded to guest RAM (the
  brief's (b) "in reach but bounded" — context).
- **Bounds enforced before use, everywhere:** `head < qsize`;
  `AvailIdxJump` refusal on `adv > qsize` (cursor NOT advanced on Err
  → `NEEDS_RESET`, fail-closed); visited-bitmap cycle detection
  (`VISITED_WORDS` 1024); `VIRTQ_DESC_F_KNOWN`-only flags;
  indirect-negotiated-only + nested-indirect refusal + `len%16==0` +
  16-align + in-RAM + ≤65536 entries (`walk_indirect` :846);
  `check_buffer` `addr.checked_add(len) ≤ mem.len()` (:647);
  `total_bytes` `checked_add` (dead-safe: 32768 × u32::MAX can't wrap
  u64, the guard is belt-and-suspenders); `ChainTooLong` at qsize;
  `ScratchTooSmall` on `out[]` overflow.
- **Aliasing:** a WRITE desc may target the queue's own metadata — the
  only check is in-RAM — bounded to the guest's own structures →
  context.
- **`used` forged contents:** no consumer trusts `used` — the device
  writes it (`complete` writes entry then idx, :943+); `needs_irq`
  reads only the guest's `used_event`/flags for suppression — a forged
  value suppresses or forces IRQs, availability-bounded → context.
- **`total_bytes` consumers:** vsock uses it only as a comparison bound
  (`ShortPacket`, `LenMismatch` — `total - VSOCK_HDR_LEN` only after
  `total ≥ 44`); `ParkedBuf.cap` records it, copies go per-desc through
  `gather_read`; `MAX_BUF_DESCS` bounds parking; `pkt` is a fixed
  static. No allocation is sized by it → conformant.
- **CPU-burn:** a legal ≤32768-entry chain walks O(qsize) inside the
  vmm's own timeslice — the domain burns its own share → context.
- **`SYS_VIRTIO_SETUP_QUEUE` raw GPAs (4.2f):** `setup_queue`
  (`transport.rs:339`) writes caller `desc/avail/used` u64s straight
  into the device's common cfg — unvalidated against recorded windows.
  The SLPT is the only fence — and it holds: an IOVA outside recorded
  windows faults to `Quarantined` (37.2 emulated proof, TCG-emulated
  leg); page-granular SLPT means no near-boundary partial admit; an
  in-window GPA reaches only the caller's own mapped DMA region.
  Documented, sanctioned, bounded → context. The `as u16` truncations
  of `queue_idx`/`queue_size` (:4533-4534) program a wrong-but-valid
  queue on the caller's own device — caller-consistent nit → context.
- **`SYS_VIRTIO_NOTIFY`:** writes caller `queue_idx` (truncated) to the
  recorded `queue_notify_offset` — the offset was pinned at setup;
  bounded → context.

### 4.3 — D3/N1 wire (`shared/` + the blk/vfs providers): **FINDING F-39-2-B**

Walked: `d3_contract.rs`, `d3_session.rs`, `g3_contract.rs`,
`ddenv.rs`, `vfs_server::serve` (:485+), `virtio-blk-driver` mailbox
(:1915+) and door (:1993+) decoders.

- `D3SessionTable` — bounded `D3_VFS_MAX_SESSIONS`/`D3_VFS_MAX_FDS`,
  idempotent same-tid bind, per-tid `find` isolation → NO_SESSION,
  `owns_fd` per-session tokens, pull-lapse on non-NEXT → conformant.
- `vfs_server` — per-message cap-deposit revoke, sessions-full
  admission sweep with `tcb_bind_thread` liveness probe, typed
  `d3_vfs_err(code)` refusals → conformant.
- blk single-epoch ride-along — foreign-tid ops ride an open session
  deliberately (28.8/F-6, `door_probe` is the named rider) —
  documented, sanctioned, bounded → context per §10.
- Taxonomy incoherence — blk emits bare `D3_OP_ERR` (reason out-of-band
  via `err_marker` print) where vfs returns typed codes — wire callers
  can't distinguish refusals on the blk leg → nit, context.

#### F-39-2-B — `STORE_CHUNK` offset bound wraps; one wire word panics the blk provider (MAJOR)

- **surface:** `crates/virtio-blk-driver/src/main.rs:1949` (mailbox
  leg) and `:2139` (door leg) — the `D3_OP_STORE_CHUNK` arm:
  `let off = req[1] as usize; if off + d3::D3_CHUNK_BYTES > 2048`.
- **stream:** the published D3 wire — mailbox leg: any mailbox client
  (R-LDD-4(d) published-service input); door leg: any requester while
  a session is open (the sanctioned ride-along — only HELLO enforces
  tid) plus the bound opener itself. `req[1]`/`out[5]` is a full
  wire-authored u64.
- **reach:** published-service input — the crash primitive lands in the
  provider domain itself.
- **bound analysis:** the wire's enforced bound is "malformed request →
  typed `D3_OP_ERR`, fail-closed" — every neighboring arm does exactly
  that. Here `off + 48 > 2048` computes-then-checks (§6.5 axis
  verbatim): for `off ∈ [u64::MAX-47, u64::MAX]` the add wraps to
  ≤47 → the check passes → `stage[off + i*8 .. off + i*8 + 8]` slice
  indexes a 2048-byte static at ~2^64 → **panic in all builds**
  (release: wrap → slice-index panic; debug: the `+` itself panics on
  overflow). The panic kills the provider's serve loop — every bound
  session and the vfs storage backend die with it. Same-file second
  site, same axis: `count as usize * 512` eager multiply at
  `LOAD_RANGE`/`STORE_RANGE` (:1918, :2086, :1964, :2154) — release
  inert (`count > D3_MAX_SECTORS` rejects before use), **debug panics
  on the multiply for `count ≥ 2^55`** — the check runs after the
  arithmetic it was meant to guard.
- **severity + trigger sketch:** MAJOR — a single `D3_OP_STORE_CHUNK`
  with `off = u64::MAX` (deliberate-breakage shape, `conformance/blk`'s
  `Mutation`-enum precedent) deterministically panics the provider.
  Observability class: **static-only** (host-buildable — the harness
  runs the driver as a host test only as far as the decoder arms are
  reachable; the defect itself is reachable on the real wire).
- **owner suggestion:** a corrective row — e.g. `39-corr` scope or a
  named carry — converting both sites to a checked form
  (`off > PROVIDER_STAGE.len() - D3_CHUNK_BYTES`, or
  `off.checked_add(48)`) and reordering the `count` bound ahead of the
  multiply. Audit lane does not fix.

### 4.4 — the IoMem claim → guest-NPT-map → identity-DMA triangle: **FINDING F-39-2-A**

Walked: `device_claim` (:2739, chunk-mint :2843-2895, bound :2884),
`gmem_map_iomem` (:5898-5963, all gates verbatim), `gmem_unmap` (:6064),
`SYS_DMA_MAP`→`dma_domain_map` (:3968, retention :4077),
`dma_domain_unmap` (:4090), `SYS_VIRTIO_DMA_MAP` (:4739) →
`validate_dma_window` (:5580) → `dma_map_and_record` (:5769) →
`iommu::map_domain_iova` (:1859), `SYS_VIRTIO_DMA_UNMAP` (:4798) →
`unmap_iova` (:462+), reclaim paths (`unmap_frame_translations` :8720,
`destroy_vspace` `mm/vmm.rs:1299`, `dma_ref_count` gates :8651/:8960).

- Claim mint: per-chunk caps under `MAX_CLAIM_IOMEM_MINTS` 192, live
  CDT, plan→preflight→install ordering — conformant. The renamed bound
  (72 pages → 192 mints) is sanctioned A-38-1 granularity drift —
  enforced, not a finding.
- `gmem_map_iomem`: every pinned gate stands (WRITE on both caps, live
  CDTs, `cap_names_live_object`, leaf-granule {12,21,30}, caller-owner,
  `hpa_end` `checked_add`, P32-R7 all-gmems exclusivity) — conformant.
- `SYS_DMA_MAP` leg: Frame resolved by cap, rights-vs-perms checked,
  `dma_ref_count` `checked_add` (:4077), reclaim refuses while >0
  (:8651, `PinReason::DmaRefCount` :7908/:8960) — the retention bound
  is enforced → conformant on this leg.
- `INV-PT-1` (`bookkeep.rs:285`): `dma.set_eq(&gmem_ram)` at attach,
  `attached` latch :309 — attach-time only, no post-attach re-check —
  the documented P32-R5 shape → context per §10.

#### F-39-2-A — `SYS_VIRTIO_DMA_MAP` pins an SLPT IOVA→HPA with zero frame retention (MAJOR)

- **surface:** `kernel/src/syscall/mod.rs:4739` (door arm) →
  `validate_dma_window` :5580 → `dma_map_and_record` :5769 →
  `kernel/src/iommu/mod.rs:1859` `map_domain_iova`. Pinned cites:
  `mod.rs:4724`, `:5754` — same structure at pin.
- **stream:** the vmm (VirtioDevice-cap holder) maps a caller-VSpace
  `vaddr` into the device's DMA domain — the sanctioned window leg the
  pt legs ride (`pt_leg.rs:296`, authority-checked via
  `entry.authority.authorize` at :4758).
- **reach:** R-LDD-4 boundary class — **other domains' memory / the
  kernel**, via device DMA after retype.
- **bound analysis:** the kernel's enforced bound on the *other* map
  leg is retention: `SYS_DMA_MAP` resolves the `Frame` object and bumps
  `frame.dma_ref_count` — reclaim refuses while any DMA mapping lives.
  On this leg the HPA is a **one-shot snapshot** of the caller's PTE
  (`validate_dma_window` proves vaddr→contiguous-phys *at map time*,
  never touches a `Frame` object); `dma_map_and_record` records only
  `DmaWindow{iova,hpa,len}` on the handoff entry. Nothing retains the
  backing frame, and nothing sweeps the SLPT when it dies:
  `unmap_frame_translations` (:8720) walks `frame.mappings()` VSpace
  PTE records only; `destroy_vspace` (`mm/vmm.rs:1299`) frees
  leaf/table frames with zero IOMMU consultation; `gmem_unmap` (:6064)
  has no DMA gate; the reclaim gate checks only `dma_ref_count` —
  which this leg never bumps. Chain: caller (or a guest-driven
  teardown sequence the vmm runs — guest reset/destroy frees gmem
  frames while a queue-armed domain still maps them) drops the vaddr's
  frame → `dma_ref_count==0` → reclaim → retype to another owner → the
  device keeps writing IOVA→stale-HPA into the new owner's frames.
  The :5197 `released_held` comment shows the dead-*domain* leg was
  found and fail-closed (retired-DID stamp cleared); the dead-*frame*
  leg is its unhandled twin. SLPT liveness is the triangle's own
  bound — enforced on one leg, absent on the other.
- **severity + trigger sketch:** MAJOR — cross-owner DMA write into a
  retyped frame (confidentiality/integrity boundary defect). Minimal
  deliberate-breakage shape: claim+attach → `VIRTIO_DMA_MAP` a window →
  free the backing vaddr (`gmem_unmap` or vspace teardown) → retype
  the frame → drive a device write to the IOVA. Observability class:
  **static-only** for the stale-map leg (the 37.2/38.5 fault probes
  prove the *other* direction — unmapped IOVA→fault→`Quarantined`;
  no in-tree leg exercises mapped-but-frame-dead); a live exploit is
  K-or-HW-parked.
- **owner suggestion:** corrective row — e.g. `39-corr` scope or a
  named carry — either (i) resolve the backing `Frame` objects at
  `validate_dma_window` and take `dma_ref_count` for the life of the
  SLPT record, released on `SYS_VIRTIO_DMA_UNMAP`/
  `revoke_domain_mappings` (parity with `dma_domain_map`), or
  (ii) sweep domain SLPT records by HPA in
  `unmap_frame_translations`/reclaim before retype. Audit lane does
  not fix.

Context on this leg: `unmap_iova` removes the in-memory record only on
exact `(iova,len)` match while the hardware unmap is unconditional —
a wrong-len unmap leaves a stale record claiming a mapping hardware
lacks — bookkeeping overestimate in the fail-closed direction → nit,
context.

### 4.5 — `VCPU_KICK` latch/IPI/fold under adversarial timing: **CONFORMANT**

Walked: `SYS_VCPU_KICK` (:5153) → `vcpu_kick` (:6260) →
`VcpuObject::kick` (:1544) → `send_vcpu_kick_ipi` (`smp.rs:2360`);
consume points `vm.rs:1385` (entry) and `:2474` (fold).

- The door never spins the vCPU latch (`try_lock` for the dying read
  only — documented, since `run` holds it whole-flight); the flag
  stores Release on static object memory — a kick racing teardown
  posts a pending flag to a dead-but-static slot; harmless write, no
  UAF, consumed at next entry or dropped with the object → bounded.
- `resident_cpu` publish(:1383)-vs-read staleness: a stale id sends a
  spurious IPI to the named CPU — the fixture is BSP-only; the IDT
  stub EOIs and returns; spurious-IPI cost bounded → context.
  Multi-CPU staleness is **K-or-HW-parked** (no SMP in this tree's
  execution evidence); labeled, not claimed.
- Kick flood: per-call IPI when resident — rate bounded by the door
  rate (availability, bounded by construction) → context.
- Post-fold kick window (fold consume → `resident_cpu=NONE` clear):
  flag stays set, kicker may IPI a just-exited CPU — spurious, EOI'd,
  consumed at next entry → bounded.
- Coalesced kicks return `Ok` on an already-latched flag (P36-R2) —
  idempotent, conformant.

### 4.6 — the MSI-X table intercept: **CONFORMANT**

Walked: `SYS_INTERRUPT_MSI_BIND` (:5417) → `interrupt_msi_bind`
(:3273) → `msi_bind_route` → `BOUND_INTERRUPTS` registry; domain side
`pt/cfgshadow.rs` authored caps + `pt/msi.rs` bind/program/notify/ack.

- Kernel leg: `table_index ≤ 0x7FF` (11-bit MSI-X bound), owner-match
  on the claim generation, kind-level `InterruptSource` gate (no
  silent INTx bind), destination-slot-empty, vector-allocated-before-
  route (DQ-36-5(a) — no half-published state on band refusal),
  (claim,table_index) dedupe **twice** — pre-route and inside the
  insert hold (m-36-1 closes the pre-route→insert race), full unwind
  discipline on every failure path, minted cap is `(v<<16)|v`
  singleton-encoded with kernel-band vector → claim-bound for the ack
  gate + claim-death sweep → conformant.
- Door-leg reap: `reap_dead_bound_interrupts` runs **before** the
  `CAP_SPACE` hold (:5427) — the m-36-2 dead-letter case is handled
  without lock-ordering inversion → conformant.
- Guest-side (4.6b): `cfgshadow` bounds guest msg-ctrl writes to
  Enable+Function-Mask (`MSIX_MC_DOOR_MASK 0xC000_0000`), forwards via
  `device_cfg_write_msix_mc`, commits the shadow only on door success;
  Table-BIR/PBA dwords are real-and-read-only — the guest cannot
  redirect the real table. `notify` injects the **recorded** vector
  (written by `program` via the sanctioned programming leg), never
  re-reads the guest's table — a post-bind table rewrite cannot
  reroute the injection; unprogrammed → `Unprogrammed` leg, no inject.
- Cross-domain vectors (4.6e): the minted cap's vector is
  kernel-allocated band (`msi_vector_alloc`); the guest-chosen vector
  travels only into the guest's own VMCB via `VM_INJECT` — no
  cross-domain vector path exists → conformant.

---

## C. Reproduction notes (§8 — machine-checkable claims re-run)

Re-run at `4955721b`, neutral cwd, `RUST_MIN_STACK=16777216`:

- host suite `kernel/tests/r01a-host`: **2821 passed, 0 failed, 19
  ignored** + 19 doctests — the ≥2821 floor holds at current HEAD;
  every structural pin this cycle relied on reproduces.
- `tools/check-abi-freeze.sh`: **PASS, exit 0**.
- `cargo check -p veridian-kernel --target x86_64-unknown-none
  --features iommu-program`: clean (warnings only).
- `cargo check -p veridian-shared -p init -p libveridian -p vmm_smoke
  --target x86_64-unknown-none`: clean (warnings only).

Pins trusted-vs-re-derived: the suite ran in full (all pins
re-executed); the anchor pins this report's tables cite were
additionally re-derived by content search at HEAD (every §A row is a
re-derivation, not a trust). No pin was found mounting a different
path than the adversary's (axis 3 sweep clean — the surviving door
arms are the same functions the pinned cites named).

## D. Findings summary

| id | surface | file:line (current) | severity | observability |
|----|---------|---------------------|----------|---------------|
| F-39-2-A | 4.4 triangle | `kernel/src/syscall/mod.rs:4739` / `:5580` / `:5769`; `kernel/src/iommu/mod.rs:1859`; absence at `kernel/src/cap/space.rs:4077` (the parity cite) | **MAJOR** — boundary (cross-owner DMA write post-retype) | static-only (live exploit K-or-HW-parked) |
| F-39-2-B | 4.3 D3 wire | `crates/virtio-blk-driver/src/main.rs:1949`, `:2139` (STORE_CHUNK); `:1918`, `:2086`, `:1964`, `:2154` (eager multiply, debug-panic leg) | **MAJOR** — fail-closed defect (wire→provider panic) | static-only |

Counts: 0 critical / 2 major / 0 minor-filed (minor items live in the
context register per §10 — documented, sanctioned, bounded).

## E. Verdict

**findings-filed.** The surviving surface is disciplined — the door
fold, queue engine, session tables, kick latch, and MSI intercept all
enforce their stated bounds; every gap the brief named as a suspect
resolve to documented, sanctioned, bounded posture except the two
defects above: one missing retention bound on a sanctioned map leg
(F-39-2-A), one wrapping bound check that converts a typed refusal
into a panic on the published wire (F-39-2-B). Both carry owner
suggestions; neither is fixed here. The cycle's HOLD cell discharges:
`audit: cycle delivered — findings-filed (0c/2M/0m)`, recorded by the
architect.
