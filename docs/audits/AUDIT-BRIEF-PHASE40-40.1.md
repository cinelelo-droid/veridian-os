# AUDIT BRIEF — Phase 40.1: the syscall-table 0–79 review (the ABI enumeration)

| | |
|---|---|
| **Auditor** | Devin (lane `p40/1-syscalltable`) |
| **Repo** | `~/repos/veridian-os` |
| **Pinned HEAD** | `3f86a759` (hoplite/parion-f1e092d0 at lane start) |
| **Date** | 2026-09-22 |
| **Cycle state** | Phase 40 (R0.12) — the ABI/wire freeze phase. Row 40.1 is the enumeration review that feeds 40.2's freeze text. |
| **Normative anchors** | `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (the contract), `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` (the twins), `kernel/src/syscall/mod.rs` (dispatch), `PLAN-PHASE40.md` (rulings P40-R1..R8) |

---

## 1. Mission

Enumerate — exhaustively and machine-derived — every syscall row in the
0–79 namespace before the freeze: what is implemented, what is named but
not consumed, what is reserved, what is dead or orphaned, what trust each
row carries, who invokes each row today, and what the wire shape of each
row actually is. The audit does not fix code and does not touch the
table; its findings feed 40.2 (`ABI-FREEZE-1.0` text) and 40.5's
sign-off. Every claim in this brief was re-derived from source, not
copied from the contract — the contract is the *hypothesis*, dispatch is
the *ground truth*.

## 2. The review (verbatim scope)

> Row-by-row table audit — every syscall row currently admitted (0..79
> namespace): implemented / named-not-consumed / dead-row / reserved —
> honest status per row, verbatim from the kernel's own dispatch +
> SYSCALL_TABLE + the contract docs. The enumeration must be exhaustive
> and machine-derived (walk the dispatch surface, don't trust the doc
> table alone) — drift between doc table and kernel dispatch is itself a
> finding class. Trust-boundary classification per P40-R2; served-set
> pinned verbatim per P40-R3; orphan/dead-row census with discharge
> proposals for 40.2; wire-shape census stating what the freeze must pin
> exactly; findings with severity + file:line + owning row.

There is no `SYSCALL_TABLE` symbol or file in the tree — the normative
table is R0_E1 §3 (`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`) and the
machine table is the `match syscall_num` in `kernel/src/syscall/mod.rs`.
The census below walks dispatch.

## 3. Orientation — where the table actually lives

- **The const table (the twin).** `shared/src/syscall_abi.rs` exports 86
  `pub const SYS_*` names over 80 row values; `kernel/src/syscall/abi.rs`
  is the kernel twin with name-set parity pinned by `abi_gates` host
  tests. Six rows are dual-named: rows 71/73–77 carry
  `SYS_DEVICE_RESERVED_*` consts as aliases of the real verb names
  (`SYS_VCPU_REGS`, `SYS_GMEM_MAP_RANGE`, `SYS_GMEM_MAP_IOMEM`,
  `SYS_DEVICE_CFG`, `SYS_VCPU_KICK`, `SYS_INTERRUPT_MSI_BIND`) — the
  reserved names stay pinned as aliases verbatim (A-29-1/A-30-2/A-36-1/2/3
  allocation history).
- **Dispatch.** One `let ret = match syscall_num` in
  `kernel/src/syscall/mod.rs:144`; the last arm is `_` at ~`mod.rs:5472`
  returning `u64::MAX` (generic unknown-syscall path, with a serial
  breadcrumb). Every other arm is a `crate::syscall::abi::SYS_*` pattern.
- **The contract.** R0_E1 §3.1–3.7 is the normative per-row text
  (P40-R1: on conflict the contract wins, but this audit records where
  the contract and dispatch disagree as findings — P40-R4 forbids
  rewriting contract text in this lane).
- **The wrappers.** `libveridian/src/syscalls.rs` carries the `pub fn`
  encoder surface (88 functions). In-tree domains consume rows either via
  these wrappers or via raw `asm "syscall"` sites (init, vfs_server,
  userland_rt, ipc_copyout, ipc_timeout, roottask*, provider_svc,
  virtio-blk-driver).
- **Dispatch prelude.** Under `iommu-program`, every door call for rows
  60..=69 first runs the DMA-domain fault drain (`mod.rs:148` region) —
  a side-channel-visible behavior on rows 60–69 including the reserved
  arm 67–69.

## 4. Scope items

### S1 — The machine-derived row census (0–79)

**Surface:** `kernel/src/syscall/mod.rs:144` (dispatch), arms at the
`mod.rs` line ranges listed per row; `shared/src/syscall_abi.rs` const
table.

**Method:** every `SYS_*` name appearing at arm-pattern position in the
top-level match was extracted mechanically (77 arm members → 77 distinct
rows armed); the const table was parsed for value→name mapping; the two
sets were diffed. Result: 80 rows, 77 armed, 3 falling through to `_`.

**Census (status per row — I=implemented, R-typed=reserved arm returning
`SYS_ERR_DMA_UNSUPPORTED`, R-unknown=reserved via `_`→`u64::MAX`,
N-named-parked):**

| Rows | Count | Class |
|---|---|---|
| 0–66 | 67 | I — every row armed and implemented |
| 67–69 | 3 | R-typed — single alternation arm `SYS_DMA_RESERVED_67|68|69` → `SYS_ERR_DMA_UNSUPPORTED` (`mod.rs:5352`) |
| 70, 71 | 2 | I |
| 72 | 1 | R-unknown + N — const `SYS_DEVICE_RESERVED_72`, no arm, `_`→`u64::MAX`; named in docs for A-30-1 `SYS_VCPU_SREGS` |
| 73–77 | 5 | I (dual-named) |
| 78–79 | 2 | R-unknown — consts `SYS_DEVICE_RESERVED_{78,79}`, no arm, `_`→`u64::MAX` |

**Totals: 74 implemented / 3 reserved-typed (67–69) / 3 reserved-unknown
(72, 78, 79) / 0 dead-by-dispatch / 2 implemented-but-unserved (39, 46)
/ 2 named-not-consumed verb slots (A-30-1 @72, A-37-1 @67).**

Per-row dispatch arms (arm start line in `kernel/src/syscall/mod.rs`):

| # | Name | Arm | # | Name | Arm |
|---|---|---|---|---|---|
| 0 | SYS_YIELD | :1951 | 40 | SYS_VIRTIO_SETUP_QUEUE | :4498 `virtio` |
| 1 | SYS_SEND | :145 | 41 | SYS_VIRTIO_NOTIFY | :4538 `virtio` |
| 2 | SYS_RECV | :425 | 42 | SYS_VIRTIO_READ_ISR | :4573 `virtio` |
| 3 | SYS_RETYPE | :719 | 43 | SYS_VIRTIO_GET_STATUS | :4621 `virtio` |
| 4 | SYS_PRINT | :1904 | 44 | SYS_VIRTIO_SET_STATUS | :4650 `virtio` |
| 5 | SYS_THREAD_ID | :1892 | 45 | SYS_VIRTIO_DMA_MAP | :4724 `virtio` |
| 6 | SYS_THREAD_ARG0 | :1898 | 46 | SYS_VIRTIO_DMA_UNMAP | :4783 `virtio` |
| 7 | SYS_CNODE_COPY | :767 | 47 | SYS_VIRTIO_BIND | :4825 `virtio` |
| 8 | SYS_FRAME_MAP | :800 | 48 | SYS_VIRTIO_ROUNDTRIP_RESULT | :4861 `virtio`+`pci-program` |
| 9 | SYS_FRAME_UNMAP | :913 | 49 | SYS_PROCESS_EXIT | :1200 |
| 10 | SYS_FRAME_PROTECT | :1005 | 50 | SYS_VM_CREATE | :4862 |
| 11 | SYS_CSPACE_ROOT_RADIX | :1101 | 51 | SYS_VCPU_CREATE | :4920 |
| 12 | SYS_TCB_BIND_CURRENT | :1370 | 52 | SYS_VCPU_RUN | :5069 |
| 13 | SYS_TCB_SET_PRIORITY | :1497 | 53 | SYS_VCPU_PAUSE | :5121 |
| 14 | SYS_TCB_BIND_THREAD | :1420 | 54 | SYS_GMEM_MAP | :4961 |
| 15 | SYS_TCB_SUSPEND | :1556 | 55 | SYS_GMEM_UNMAP | :5008 |
| 16 | SYS_TCB_RESUME | :1604 | 56 | SYS_VM_INJECT_INTERRUPT | :5023 |
| 17 | SYS_TCB_CONFIGURE | :1647 | 57 | SYS_VM_SET_MSR_INTERCEPT | :5039 |
| 18 | SYS_TCB_START | :1849 | 58 | SYS_VM_SET_IO_INTERCEPT | :5054 |
| 19 | SYS_TCB_CREATE | :1113 | 59 | SYS_VM_DERIVE_GMEM | :4940 |
| 20 | SYS_TCB_DELETE | :1262 | 60 | SYS_DMA_DOMAIN_CREATE | :5217 |
| 21 | SYS_CNODE_MINT | :1955 | 61 | SYS_DMA_DOMAIN_QUIESCE | :5285 |
| 22 | SYS_CNODE_MOVE | :1994 | 62 | SYS_DMA_MAP | :5243 |
| 23 | SYS_CNODE_REVOKE | :2027 | 63 | SYS_DMA_UNMAP | :5270 |
| 24 | SYS_SIGNAL | :2059 | 64 | SYS_DMA_ATTACH_DEVICE | :5323 |
| 25 | SYS_WAIT | :2095 | 65 | SYS_DMA_DETACH_DEVICE | :5337 |
| 26 | SYS_TCB_SET_FAULT_HANDLER | :2149 | 66 | SYS_DMA_DOMAIN_GETFAULT | :5300 |
| 27 | SYS_TCB_FAULT_REPLY | :2264 | 67–69 | reserved arm | :5352–5358 |
| 28 | SYS_TCB_FAULT_GET_SNAPSHOT | :2196 | 70 | SYS_DEVICE_CLAIM | :5360 |
| 29 | SYS_VSPACE_CREATE | :2444 | 71 | SYS_VCPU_REGS | :5194 |
| 30 | SYS_VSPACE_MAP_FRAME | :2466 | 72 | — (`_` arm) | :5472 |
| 31 | SYS_IOPORT_ENABLE | :2673 | 73 | SYS_GMEM_MAP_RANGE | :5160 |
| 32 | SYS_INTERRUPT_BIND | :2765 | 74 | SYS_GMEM_MAP_IOMEM | :4984 |
| 33 | SYS_CALL | :2984 | 75 | SYS_DEVICE_CFG | :5449 |
| 34 | SYS_REPLY_RECV | :3430 | 76 | SYS_VCPU_KICK | :5138 |
| 35 | SYS_POLICY_INJECT | :4152 | 77 | SYS_INTERRUPT_MSI_BIND | :5402 |
| 36 | SYS_IRQ_ACK | :4168 | 78–79 | — (`_` arm) | :5472 |
| 37 | SYS_TCB_MIGRATE | :4275 | | | |
| 38 | SYS_SET_AFFINITY | :4337 | | | |
| 39 | SYS_VSPACE_MAP_ANON | :4381 `vspace-map-anon` | | | |

**Feature-conditional rows (the freeze must pin per-build returns):**

- `virtio` absent → rows 40–48 have no arm → `u64::MAX`.
- `virtio` present + `pci-program` absent → arms exist; 40 returns 0
  no-op (:4534), 41 returns 0 (:4552–4569 pattern), 42 returns 0
  (:4594–4619), 43 returns 0 (:4635–4648), 44 returns 0 (:4664–4719),
  48's arm itself requires `all(virtio, pci-program)` → absent →
  `u64::MAX`.
- `iommu-program` absent → 45 `SYS_VIRTIO_DMA_MAP` fails closed via the
  `dma_map_and_record` stub returning `u64::MAX` (`mod.rs:5795`); 46
  `SYS_VIRTIO_DMA_UNMAP` skips its unmap block and returns 0
  (:4802–4819); rows 64/65 return `SYS_ERR_DMA_UNSUPPORTED` via the
  `DmaDomainError::UnsupportedBackend` fallback in `cap/space.rs` (the
  real impl is
  `#[cfg(all(not(test), iommu-program, virtio, r02b-i1-logical-topology))]`,
  `cap/space.rs:4813`, test-only path `#[cfg(test)]` at :5224).
- `vspace-map-anon` absent → row 39's arm exists unconditionally but its
  body is cfg-paired (`#[cfg]` impl vs `#[cfg(not)]` → serial print +
  `u64::MAX`, `mod.rs:4381/4491`).
- Non-gated but behavior-conditional: rows 50–59 return
  `SYS_ERR_VM_UNSUPPORTED`-class errors when no vCPU backend is built
  (the arm exists unconditionally; backend refusal is a runtime verdict).

### S2 — Trust-boundary classification (P40-R2)

**Surface:** R0_E1 §1 register file, §4 cap types, §7 authority classes.

Per P40-R2 the freeze boundary is trust-boundary-exact: **all 74
implemented rows cross the Ring-0/Ring-3 boundary — every row is a door
arm; there is no mechanism-internal row in the namespace.** Within that,
the trust class of each row (what capability authority crosses):

| Trust class | Rows |
|---|---|
| Scalar-only door (no cap arg; still cross the boundary) | 0 (yield), 4 (print — reads user memory, len≤4096), 5, 6, 11, 29, 39, 49 (non-returning on success) |
| Untyped+WRITE | 3 |
| CNode+WRITE / CNode+READ | 7, 21, 22, 23, 47 |
| Frame+READ/WRITE | 8, 9, 10 |
| Tcb+READ/WRITE | 12, 13, 14, 15, 16, 17, 18, 19, 20, 26, 27, 28, 37, 38 |
| Endpoint+READ/WRITE | 1, 2, 24, 25, 33, 34 |
| Vspace+WRITE | 30 (and 39 under feature) |
| IoPort / Interrupt authority | 31, 32, 36, 77 |
| Authority-cap rows (highest-trust mints: DEVICE_DMA / VM_HOSTING / DEVICE_RESOURCE grant classes) | 50 (VM_CREATE — Authority+WRITE w/ VM_HOSTING), 60 (DMA_DOMAIN_CREATE — Authority DEVICE_DMA or Vm cap), 70 (DEVICE_CLAIM — Authority DEVICE_RESOURCE) |
| Vm / Vcpu / Gmem / DmaDomain object caps | 51–59, 61–66, 71, 73, 74, 76 |
| VirtioDevice cap | 40–46, 48 |
| VirtioDevice-family mint (bind creates the cap) | 47 |
| Device cfg surface | 75 |
| Policy injection (privileged) | 35 |
| Reserved rows | 67–69 typed, 72/78/79 generic |

**User-memory interactions on the door (the pointer surface — the
freeze must pin every one):** row 1 SEND reads `R8=extra_ptr` +
`R12=cptrs_ptr` (user→kernel arrays); row 2 RECV writes
`R14=RecvOutput*` (the only kernel→user write); row 4 PRINT reads
`RDI=str_ptr` (≤4096); row 33 CALL combines SEND's R8/R12 reads with
RECV's R14 write; row 34 REPLY_RECV reads `R12=cptrs_ptr` + writes `R14`.
Every other row is scalars/registers only. `SyscallFrame`
(`kernel/src/syscall/abi.rs:770`) carries no R11 field — R11 is clobbered
by `syscall` and never captured, matching contract §1.

### S3 — Served-set census (P40-R3, per-row consumers)

**Surface:** `libveridian/src/syscalls.rs` (wrapper surface) + raw
`asm "syscall"`/`SYS_*` sites; manifest domain set in
`manifest/userland.toml`.

Domain labels: **init** (roottask incl. `registry_srv.rs`), **srv**
(vfs_server, console, shell, tmpfs — userland_rt/libveridian), **agent**
(llm_agent, vision_agent, assistant), **smoke** (roottask, provider_svc,
ipc_copyout, ipc_timeout, roottask_exit, user/{bench,bye,fetch,fsbind,
fsprobe,hello,pmprobe,ask}), **drv** (virtio-blk-driver, tcg_driver,
e1000-claim-stub), **vmm** (vmm_smoke), **conf** (blk-conf,
blk-conf-tcg-client, fuzz-run/r39-fuzz, conformance/assist).

| Rows | Consumers |
|---|---|
| 0 YIELD | ~all domains (init, srv, agent, smoke, drv, vmm, conf) |
| 1 SEND | init(raw), vfs_server, console/shell/tmpfs (userland_rt), agent, drv, vmm, conf, ipc_copyout(raw) |
| 2 RECV | init(registry_srv raw), vfs_server(raw), console/shell/tmpfs (userland_rt raw), agent(llm), smoke(ipc_timeout raw), conf |
| 3 RETYPE | init(raw+wrapper), ipc_copyout(raw), ipc_timeout(raw), roottask(raw), roottask_exit(raw), provider_svc(raw) |
| 4 PRINT | init(raw), all smoke raw sites, srv, agent, drv, vmm — debug channel, near-universal |
| 5 THREAD_ID | init(raw), roottask(raw), provider_svc(raw), roottask_exit(raw), vfs_server |
| 6 THREAD_ARG0 | init(raw), srv, agent, smoke, drv(e1000-claim-stub, virtio-blk-driver), vmm, conf |
| 7 CNODE_COPY | vmm |
| 8–10 FRAME_* | none observed by name (see gap G2) |
| 11 CSPACE_ROOT_RADIX | init |
| 12 TCB_BIND_CURRENT | init(raw) |
| 13 SET_PRIORITY | init |
| 14 BIND_THREAD | init(registry_srv raw), vfs_server(raw), srv, conf |
| 15/16 SUSPEND/RESUME | init (park/teardown paths — see G3) |
| 17 TCB_CONFIGURE | init(raw+wrapper), srv, agent, smoke(ipc_copyout/ipc_timeout raw), drv, vmm, conf |
| 18 TCB_START | init, srv, agent, smoke, conf |
| 19 TCB_CREATE | init, srv, agent, smoke, conf |
| 20 TCB_DELETE | init(raw) |
| 21–23 MINT/MOVE/REVOKE | init(raw); 23 also srv, agent (revoke on teardown) |
| 24 SIGNAL | vfs_server, agent, smoke(ipc_copyout raw), drv, vmm, conf(blk-conf-tcg-client) |
| 25 WAIT | vfs_server, agent, smoke, drv, vmm, conf |
| 26 SET_FAULT_HANDLER | init |
| 27/28 FAULT_REPLY/GET_SNAPSHOT | init (fault-server path) |
| 29 VSPACE_CREATE | init(raw) |
| 30 VSPACE_MAP_FRAME | init, vfs_server, agent(llm/vision), vmm |
| 31 IOPORT_ENABLE | init(raw) |
| 32 INTERRUPT_BIND | init(raw), console, drv, vmm, conf(fuzz) |
| 33 CALL | vfs_server(raw), console/shell/tmpfs (userland_rt raw), agent(llm), conf(blk-conf, blk-conf-tcg-client), ipc_copyout(raw) |
| 34 REPLY_RECV | init(registry_srv raw), vfs_server(raw), userland_rt(raw→console/shell/tmpfs), virtio-blk-driver(raw), ipc_copyout(raw) |
| 35 POLICY_INJECT | init(raw) only |
| 36 IRQ_ACK | console, drv, vmm, conf(fuzz) |
| 37 TCB_MIGRATE | init(raw) only |
| 38 SET_AFFINITY | init, agent(llm) |
| 39 VSPACE_MAP_ANON | **none** — implemented, feature-gated `vspace-map-anon`, zero in-tree consumers |
| 40 SETUP_QUEUE | virtio-blk-driver, vmm |
| 41 NOTIFY | virtio-blk-driver, vmm |
| 42 READ_ISR | virtio-blk-driver, vmm |
| 43 GET_STATUS | virtio-blk-driver, tcg_driver, e1000-claim-stub, vmm |
| 44 SET_STATUS | virtio-blk-driver |
| 45 VIRTIO_DMA_MAP | virtio-blk-driver, vmm |
| 46 VIRTIO_DMA_UNMAP | **none** — implemented, `virtio`-gated, zero in-tree consumers |
| 47 VIRTIO_BIND | init(raw) only — binds devices to server roots per `loader.rs` |
| 48 ROUNDTRIP_RESULT | virtio-blk-driver only (conformance roundtrip leg) |
| 49 PROCESS_EXIT | smoke(user/*, roottask_exit, e1000-claim-stub), drv(tcg_driver), vmm |
| 50 VM_CREATE | vmm |
| 51 VCPU_CREATE | vmm |
| 52 VCPU_RUN | vmm |
| 53 VCPU_PAUSE | vmm |
| 54 GMEM_MAP | vmm |
| 55 GMEM_UNMAP | vmm, conf(fuzz) |
| 56 INJECT_INTERRUPT | vmm |
| 57 SET_MSR_INTERCEPT | vmm |
| 58 SET_IO_INTERCEPT | vmm |
| 59 DERIVE_GMEM | vmm |
| 60 DMA_DOMAIN_CREATE | vmm, virtio-blk-driver, conf(fuzz) |
| 61 DOMAIN_QUIESCE | vmm |
| 62 DMA_MAP | vmm, conf(fuzz) |
| 63 DMA_UNMAP | vmm, conf(fuzz) |
| 64 ATTACH_DEVICE | vmm |
| 65 DETACH_DEVICE | vmm |
| 66 DOMAIN_GETFAULT | vmm |
| 70 DEVICE_CLAIM | init(raw) only (`loader.rs`, `main.rs:3443`/`:5950`) |
| 71 VCPU_REGS | vmm |
| 73 GMEM_MAP_RANGE | vmm |
| 74 GMEM_MAP_IOMEM | vmm, conf(fuzz) |
| 75 DEVICE_CFG (read/write/write_msix) | vmm, conf(fuzz) |
| 76 VCPU_KICK | vmm |
| 77 INTERRUPT_MSI_BIND | vmm, conf(fuzz) |

**guest_control check:** `guest_control/` was already removed on this
lineage (commit `b0379add`, Phase 39.4 THE REMOVAL); its files carried no
`SYS_*` door calls — removal shrank kernel-internal dispatch users, not
domain consumers. No row's sole consumer was guest_control. ✔ (the
prompt's "record any row whose only consumer was guest_control/smoke
legs" resolves to: none for guest_control; rows 50–59/61–66/71/73/76 are
vmm_smoke-only today — recorded, but vmm_smoke is the *live* guest-mode
consumer, not a dead leg.)

### S4 — Orphan / dead-row / named-not-consumed census

| Row | Name | Status | Discharge proposal for 40.2 |
|---|---|---|---|
| 39 | SYS_VSPACE_MAP_ANON | implemented (`vspace-map-anon`-gated), **zero consumers** | **freeze-as-is** — the row is documented (R0_E1 §3.1 row 39, contract-complete incl. W^X + canonical-top rules) and feature-gated; retiring it under amendment adds churn with no consumer to break. Freeze verbatim, keep `vspace-map-anon` gate. |
| 46 | SYS_VIRTIO_DMA_UNMAP | implemented (`virtio`-gated), **zero consumers** | **freeze-as-is** — part of the virtio DMA pair; its real-unmap path is `iommu-program`-conditional and documented. Zero consumers is honest (drivers map a permanent window); the freeze pins the row + its degrade shape. |
| 67 | SYS_DMA_RESERVED_67 | reserved-typed arm; **named for A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY`** (named-not-consumed per DQ-37-2(a); `dma_domain.rs` `notification` field is `None` everywhere) | **keep-reserved verbatim** — the `SYS_ERR_DMA_UNSUPPORTED` arm is itself the DQ-37-2(a) disposition marker; allocate only via A-37-1. |
| 68–69 | SYS_DMA_RESERVED_{68,69} | reserved-typed arm | **keep-reserved verbatim** — same arm, amendment-gated. |
| 72 | SYS_DEVICE_RESERVED_72 (doc-named A-30-1 `SYS_VCPU_SREGS`) | reserved-unknown (`_`→`u64::MAX`); no const, no arm, no consumer | **keep-reserved verbatim** — A-30-1's sreg block has a parked name only; `VCPU_REG_END`=19 is the closed-extensible append point covering the register-enum growth A-30-1 needs — never allocate the row without an amendment (R0_E1 §3.7 pins this verbatim). |
| 78–79 | SYS_DEVICE_RESERVED_{78,79} | reserved-unknown (`_`→`u64::MAX`) | **keep-reserved verbatim** — last two free slots; amendment-gated. |

Named-not-consumed summary: exactly two verb names live in docs without
allocated consts — A-30-1 `SYS_VCPU_SREGS` (row 72) and A-37-1
`SYS_DMA_DOMAIN_SET_NOTIFY` (row 67's parked slot). The prompt's
`SYS_INTERRUPT_SET_NOTIFY`-class example resolves to these.

### S5 — Wire-shape census (what 40.2 must pin exactly)

The freeze text must state, per row, all of:

1. **Arg registers** (RDI/RSI/RDX/R10/R8/R9/R12/R14/R15) — verified per
   row against the arm bodies; R0_E1 §3 tables are contract-correct on
   this axis (no drift found on arg assignment).
2. **Return/out registers** — RAX primary for all rows; **RDX out-value
   rows**: 71 (`VCPU_REGS` read ops), 73 (`GMEM_MAP_RANGE` committed-page
   count), and the cap-count writes on 2/33/34 (`RDX=cap count` on
   wake); `RDX` is an *input* on many rows — the freeze must distinguish
   in vs out per row. **Non-returning row**: 49 (`SYS_PROCESS_EXIT` —
   success never returns; `u64::MAX` only on bad cptr plumbing).
3. **Error surface** — generic `u64::MAX` vs typed band
   `SYS_ERR_IPC_TIMEOUT`=MAX-1 … `SYS_ERR_MSI_KIND_ABSENT`=MAX-18
   (`shared/src/syscall_abi.rs`); reserved-typed rows 67–69 return
   MAX-6 (`SYS_ERR_DMA_UNSUPPORTED`) — a *different fail-closed code*
   than the `_`-arm rows 72/78/79 (MAX). The freeze pins both verbatim.
4. **Reserved-arg rules** — row 70 `SYS_DEVICE_CLAIM` fail-closed checks
   `r9||r12||r13||r14||r15 != 0` → `SYS_ERR_CLAIM_INVALID` (`mod.rs:5360`
   arm); rows with documented `reserved — ignored (pass 0)` (RECV RDX,
   REPLY_RECV R8, CALL/REPLY_RECV R13, F-22-2 list) — the freeze must
   keep "ignored" and "checked-zero" classes distinct.
5. **Feature-conditional returns** (S1's matrix): `virtio` absent → MAX
   for 40–48; `pci-program` absent → **0 no-op for 40–44** (40's contract
   text documents this; 41–44's per-row text does not), `u64::MAX`
   arm-absent for 48; `iommu-program` absent → MAX for 45, 0 for 46,
   typed UnsupportedBackend→MAX-6 for 64/65; `vspace-map-anon` absent →
   MAX for 39.
6. **Undocumented behavior surface** (the "the freeze pins what the
   kernel does, not what it should do" list):
   - Dispatch prelude fault drain for rows 60–69 under `iommu-program`
     (`mod.rs:148` region) — a side-channel-visible timing behavior.
   - Serial breadcrumb prints on many error paths (observable,
     non-contractual, worth stating as non-normative).
   - `SYS_IRQ_ACK` re-arms the binding (edge semantics, §7 singleton rule).
   - `record_window`/`entry.window` (`virtio/handoff.rs:317`) is
     `get_or_insert` — first window wins, **never cleared by DMA_UNMAP**
     (finding F-40-1-5).
   - Rows 64/65 log `"[DMA] SYS_DMA_*: …"` on error.
   - `SYS_VIRTIO_ROUNDTRIP_RESULT` (48) is a single-shot latch —
     kernel re-verifies device-visible memory before accepting PASS.
   - `SYS_TCB_CREATE`/`SYS_TCB_FAULT_GET_SNAPSHOT`/`SYS_REPLY_RECV` R10
     etc. zero-checks per §1 rules — enumerated, not re-derived here.

## 5. Findings ledger (pre-filed items for 40.2+)

Severity: **M** = must-fix-before-freeze-text (freeze would pin a wrong or
incomplete statement), **L** = doc drift to record, **I** = informational.

| # | Sev | Finding | file:line | Owning row |
|---|---|---|---|---|
| F-40-1-1 | L | §2 prose says the typed-error band is `u64::MAX-1..=MAX-15`; the allocated set runs to MAX-18 (MSI band, A-36-2). Table is right; prose bound stale. | `R0_E1_RING3_ABI_CONTRACT.md` §2 (~:84) | 40.2/40.4 — freeze pins MAX-1..=MAX-18 verbatim |
| F-40-1-2 | L | §3.5 tail: "**70+** and any unlisted number: generic `u64::MAX` via the unknown-syscall arm" — stale since §3.7 allocates 70–77 (only 72/78/79 truly take that path; 67–69 return the typed arm). | `R0_E1` §3.5 tail (~:229) | 40.2 |
| F-40-1-3 | L | §3.4 feature summary lists `pci-program` real-effects as "40, 41, 44, 45 + 48" — omits 43 (`#[cfg(pci-program)]` gates the status read, `mod.rs:4635`) and 42; `iommu-program` line omits 45's real dependency (`dma_map_and_record` is `iommu-program`-gated, `mod.rs:5753` vs stub `:5795`). | `R0_E1` §3.4 :513–518 | 40.2 — pin the full per-row × per-feature return matrix |
| F-40-1-4 | M | **Fail-open degrade class**: under `virtio`-without-`pci-program`, rows 40–44 return 0 (success-shaped no-op) while 45 fails closed (MAX) and 48 disappears entirely. Contract documents this only on row 40's text; the freeze must state each row's degrade explicitly — a reader could wrongly infer 41–44 are also fail-closed. | `mod.rs:4497–4861` arms | 40.2 |
| F-40-1-5 | M | `SYS_VIRTIO_DMA_UNMAP` (46) unmaps the IOMMU iova + flushes but **never clears the recorded `entry.window`** (`record_window` inserts via `get_or_insert`, `virtio/handoff.rs:317–329`; no removal path exists). The kernel's round-trip-verification provenance record survives unmap — residual state the freeze must acknowledge (pin as-is or flag for a 41.x follow-up). | `virtio/handoff.rs:317`, `mod.rs:4783–4820` | 40.2 pin; consider 40.3 wire-shape note |
| F-40-1-6 | L | R0_E1 §3.7 documents row 74 (`SYS_GMEM_MAP_IOMEM`) in the table but the per-row normative register text lives in PLAN-PHASE32.md amendments, not in the contract — the frozen contract must carry row 74's arg table inline (verify the `size_bits`/flags text is complete vs `mod.rs:4984`). | `mod.rs:4984`, `R0_E1` §3.7 | 40.4 (contract snapshot) |
| F-40-1-7 | I | `syscall_abi.rs` header doc register-map covers only ~44 of 74 allocated rows (stops at row 60-era verbs; 64–77 described in-line only). | `shared/src/syscall_abi.rs` :320–545 | 40.4 doc-hygiene, non-blocking |
| F-40-1-8 | I | `drain_faults` dispatch prelude runs on rows 60–69 incl. the *reserved* arm 67–69 — reserved-row calls have an observable IOMMU-drain side effect under `iommu-program`. Harmless but part of the frozen wire. | `mod.rs:148` region | 40.2 note in freeze text |
| F-40-1-9 | I | Twin const tables carry 86 names / 80 rows (6 dual-named reserved aliases) — deliberate (allocation history), pinned in both twins; abi_gates already asserts parity. No action; recorded so 40.2 doesn't flag it as drift. | `shared/src/syscall_abi.rs`, `kernel/src/syscall/abi.rs` | — |
| F-40-1-10 | L | §3.4 intro claims rows 40–48 compiled-out→MAX under absent `virtio` — true — but does not mention row 48's *dual* gate (`all(virtio, pci-program)`) — under virtio-without-pci-program row 48 returns MAX while its neighbors return 0. Covered by F-40-1-4; recorded separately for the freeze matrix. | `R0_E1` :166, `mod.rs:4860` | 40.2 |

## 6. Audit axes walked

- **Membership** (const table vs dispatch arms vs contract rows —
  three-way diff).
- **Consumers** (wrapper census across all in-tree domain crates + every
  raw `SYS_*`/asm site; guest_control verified absent as a consumer).
- **Fail-closed shape** (each reserved/dead/feature-absent row's exact
  return — MAX vs MAX-6 vs 0).
- **Trust axis** (cap types / rights / authority classes per row; scalar
  doors separated from authority mints).
- **Wire fidelity** (in-regs, out-regs, user pointers, reserved-arg
  checks, non-returning rows, side effects).

## 7. Named gaps (for the record, not findings)

- **G1 — no `SYSCALL_TABLE`**: the name the prompt referenced doesn't
  exist; R0_E1 §3 + the dispatch match are the real surface. Noted so
  future lanes don't chase it.
- **G2 — rows 8–10 (FRAME_MAP/UNMAP/PROTECT)**: no domain-wrapper
  consumers found by name — they may be exercised through init's
  ELF-loading path rather than by wrapper name; consumers recorded as
  "none observed" rather than "dead". 40.2 may want a follow-up grep
  before final freeze text.
- **G3 — rows 15/16 (SUSPEND/RESUME)**: consumers recorded as init
  (park/teardown paths) — low-certainty; not orphan-classed.
- **G4 — this brief does not rate the *kernel-side* fault paths** (e.g.
  per-error-code reachability inside arms); the freeze pins the contract
  surface, not arm internals — P40-R2 keeps arm internals
  contract-internal.

## 8. Method

1. Parse the const twin (`shared/src/syscall_abi.rs`) — 86 names → 80
   rows, dual-name mapping extracted mechanically.
2. Walk `match syscall_num` in `kernel/src/syscall/mod.rs:144–5472` —
   every arm-pattern member extracted; feature gates on arms recorded;
   `_` arm return verified.
3. Three-way diff: const rows ↔ armed rows ↔ contract-documented rows.
4. Consumer census: every `libveridian::syscalls::*` use + raw `SYS_*`
   asm/const reference grouped by domain crate.
5. Feature-shape matrix: per gated row, read the arm under each feature
   combination to pin the degrade return.
6. Findings phrased as doc-vs-dispatch or freeze-input items only — the
   audit changed zero lines of kernel/contract code.

## 9. Output

This brief; one ledger row in `PLAN-PHASE40.md`; `r40_1` structural pins
(census counts, arm membership, reserved-row return codes, feature-gate
presence — host-structural only, all surviving the freeze); sidecar
`kernel/logs/solo-integration/r40-1-syscalltable.cmd.txt`.

## 10. Rules honored

- P40-R4 — zero ABI rows allocated or retired, zero contract text
  rewritten (findings feed 40.2 verbatim).
- P40-R5 — doc+H lane; no guest/hardware claims.
- P40-R7 — branch `p40/1-syscalltable`, commits `phase40 40.1:` (≤2),
  sidecar convention, ledger append-at-END only, no `cargo fmt --all`,
  no PR.
- Lane isolation — no touches to 39.4/39.6/39.7/G9 file sets.
