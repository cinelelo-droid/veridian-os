# PLAN-PHASE28 — vfs as the first claims-free service domain + the IPC-liveness corrections the service scaffolding was hiding (R0.8 Track-E continuation)

**Base:** `hoplite/parion-f1e092d0` @ `46fff1c` (post-merge of the full
Phase-27 wave including the 27.8 review-majors corrective — door-loop
HELLO gate, tree-wide IPC asm fix, `spawn_unwind` notif coverage, and
`DOMAIN_DMA_EVIDENCE_SLOT` off the sync band).
**Track:** R0.8 → Track-E — Ring-3 services build-out on the
driver-domain claim model (RING0_ROADMAP: R0.8 is the last Ring-0
surface contract before the R0.12 ABI-freeze gate; the C-track closed
at R0.9 + R0.10, so Track-E services work is the remaining convergence
leg).

**Why now:** Phase 27 proved a claim-spawned domain can *serve* —
`virtio_blk_driver` publishes `blk` on its minted door, serves the D3
chunk protocol over the claim'd handle with a typed ERR taxonomy, and
survives revoke-under-service. But the phase also documented the seam
between what the claim model carries and what still rides scaffolding:
`vfs_server` still boots as a `spawn_agent` child and reaches `blk`
only through an init-owned mailbox bridge, because (a) a claim domain
spawn had no way to be a *pure* service (every spec carried device
requests, and the only service consumer was an agent) and (b) two
kernel IPC-liveness defects forced the evidence wire into its current
shape — the armed-deadline freeze (F-12, `SVC_PACER_TCB` is a
load-bearing workaround) and the spawn_agent endpoint-queue decay that
makes agent children unable to drive endpoint IPC late-boot (the
bridge + reply-bound wire exist because of it). The next Track-E
evidence is therefore twofold: prove the service model generalizes to
a domain with no device claim at all, and pull the kernel defects the
scaffolding was compensating for into the open.

**What Phase 28 produces:** `vfs` served from a claim-model domain —
`vfs_server.elf` spawned via `spawn_driver_domain` on a claims-free
`service`-only spec, resolving `blk` through its own minted registry
endpoint and mounting over **domain↔domain IPC** (no init bridge on
this path), registering `vfs` and serving `D3_VFS_*` on its own door —
plus the F-12 kernel correction (armed IPC deadlines lapse without a
runnable thread), a bounded diagnosis of the agent endpoint-decay
defect, retirement of the svc-profile scaffolding (mailbox bridge,
choreo-proxied registration, pacer thread), and the deferred-residuals
sweep (spawn_unwind's VSpace/TCB orphan → architect ruling; the 27-rev
minors).

Rulings **RATIFIED (architect-signed)** — confirmed at plan acceptance.

**Milestone selection (the evaluation the task asked for):**
- **(a) another service/domain milestone — CHOSEN.** Track-E's
  remaining R0.12 work *is* the Ring-3 services build-out; the claim
  model today carries exactly one provider and zero non-device
  domains. `vfs`-as-domain is the highest-value next proof: a
  claims-free spec shape, the first domain↔domain service traffic
  (vfs→blk mount inside a domain; the evidence client's →vfs leg in
  the other), registry-mediated discovery *between* domains, and the
  27.5 scaffolding comes down as part of the deliverable — the service
  fabric stops being an init-bridged special case.
- **(b) contract closeout for ABI freeze** — premature as a phase of
  its own: the only ABI-shaped item surfaced by the residuals is
  `SYS_VSPACE_DESTROY` (spawn_unwind's VSpace orphan), which this plan
  carries as DQ-28-4; the Provisional 70–79 block keeps accruing
  evidence through service phases like this one. Recorded, not
  scheduled.
- **(c) deferred kernel defects** — folded in as steps, not the
  milestone: F-12 (28.3) is a real fix (it dictated the 27.5 evidence
  architecture); the endpoint decay gets a bounded diagnosis leg
  (28.6); the spawn_unwind residual needs an architect ruling (28.7).
  Corrective-class work, no contract surface of its own.
- **(d) §11 host-doable items** — the remaining §11 rows are
  amendment-class (MSI/MSI-X door, trigger/polarity/destination,
  shared-IRQ — all need contract text first → DQ'd, not stepped),
  hardware-gated (`Failed` reset), or VMM-track (async VMM channel).
  The real-inventory remainder (BAR/class authoring) exists to serve
  the raw-MMIO e1000 path — evaluated in DQ-28-7 and deferred: under
  TCG its ceiling this phase would be a register-read (IRQ lines
  IsaCollide on the GSI-11 fixture; attach stays §5.1-gated; ring DMA
  needs a G3-scope ruling) — recommended Phase-29 headline, not a
  step here.

## Normative inputs (binding)

- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §1.5 shapes, §2 claim op +
  window order, §3.1 DDENV (frozen schema) + §3.2 publication, §4
  lifecycle, §5 IRQ singleton/declared-source rules + named deferrals,
  §6 authority model, §8 INV-DD-1..14, §10 evidence classes, §11
  carried deferrals.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 32/36 (Interrupt
  singleton), 40–48 (`SYS_VIRTIO_*`), 60–66 (DMA family), 70 (claim),
  CapType 18, `SYS_ERR_DEVICE_*`; §9 deferred register-only replies +
  F-22-9 wrapper coverage; ABI-amendment discipline (A-20-1/R-22-2).
- `shared/src/d3_contract.rs` — frozen D3 wire (HELLO/LOAD_RANGE/
  CHUNK/STORE_CHUNK/STORE_RANGE/DONE/ERR/NEXT + `D3_VFS_*`).
- `shared/src/slot_layout.rs` — frozen child-CSpace contract:
  `CHILD_CSPACE_*` agent band vs `DOMAIN_SERVICE_*` 96..102 +
  `DOMAIN_DMA_EVIDENCE_SLOT`=69; additive-only.
- `shared/src/ddenv.rs` — DDENV schema; `device_window_len` /
  zero-entry authoring semantics (INV-DD-11 boot-frozen).
- `init/src/loader.rs` — `spawn_driver_domain` (request resolve →
  claim → DDENV → sync/svc mints → thread start), `spawn_unwind`
  (post-mint rollback incl. the notif triple — its documented
  residual is a 28.7 item), `DRIVER_DOMAINS`/`DomainServiceSpec`,
  the 27.5 bridge + `svc_domain_up` suppression + `SVC_PACER_TCB`.
- `vfs_server/src/main.rs` — current agent shape: `blk` door minted
  by init, provider hops over `VFS_MBX_*` mailbox, `vfs` registered
  by choreo proxy, serve loop on `CHILD_CSPACE_SELF_ENDPOINT_SLOT`.
- `crates/virtio-blk-driver/src/main.rs` — the 27.4 arm-split
  precedent (`ServiceSlots`: `DOMAIN_SERVICE_*` vs `CHILD_CSPACE_*`),
  `vfs_client_leg` (the milestone's evidence client), door loop.
- `kernel/src/sched/scheduler.rs` — `schedule_next_timer`,
  `arm_ipc_timeout`, `timer_queue` (the F-12 surface);
  `kernel/src/ipc/endpoint.rs` — the endpoint-queue decay surface.
- `REVIEW-INTERNAL-PHASE27-2026-09-20.md` — F-5..F-15 dispositions
  this phase sweeps; test-coverage critique (§5) is binding on pin
  design.
- `PLAN-PHASE27.md` — format precedent + the ratified DQ table.
- `tools/run-r27-svc-tcg.sh` — runner shape this phase extends;
  `kernel/logs/r27-*/` — the shipped marker chains.

## Rulings

| ID | Ruling (RATIFIED — architect) |
|---|---|
| P28-R1 | The contract is normative. No `docs/ring0/` text is rewritten by implementation lanes; divergences are flagged to the architect (R-24-6 carried). `shared/src/d3_contract.rs`, `shared/src/slot_layout.rs`, `shared/src/ddenv.rs` are contract-frozen — additive-only, no renumbering. |
| P28-R2 | One commit per step, sidecar per step (`kernel/logs/solo-integration/r28-*-*.cmd.txt`), ledger rows here only. No `cargo fmt --all` (R-24-5 carried). |
| P28-R3 | No hardware claims. TCG evidence proves the emulated path only (§10). Authored inventory facts come from probed/firmware sources, never fabricated (P27-R7 carried). |
| P28-R4 | The D3 wire is unchanged. vfs serves the frozen contract as-is (`D3_VFS_*`, reply-bound shape); `D3_VFS_WRITE` stays unimplemented (DQ-27-7 carried). Typed ERR evidence remains provider-side markers. |
| P28-R5 | The claims-free domain is a spec-level generalization, not a contract change: `spawn_driver_domain` accepts `requests=&[]`, authors a zero-entry DDENV at `DDENV_MAP_VADDR` (uniform RDI door), and mints the `DOMAIN_SERVICE_*` set. A service domain carries no claim window and no `Authority`. |
| P28-R6 | The milestone profile composes existing surfaces: kernel `r02b-i1-logical-topology,pci-program,iommu-program-confirm`, driver `storage-d1`, initramfs `registry.elf` + domain ELFs. No new kernel feature flag unless the composition conflicts (P27-R6 carried). |
| P28-R7 | The F-12 correction is evidence-gated: the kernel fix lands first; `SVC_PACER_TCB` is deleted only after the milestone profile runs green pacerless under TCG (armed IPC deadlines lapse, resends fire). If the fix regresses, the pacer stays and the failure is a finding. |
| P28-R8 | Scaffolding retirement is scoped to the svc milestone profile. The `VFS_MBX_*` mailbox + bridge remain the transport for the *agent* vfs profile (non-domain spawns) unless the architect rules full delete (DQ-28-3). |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 28.1 | **Claims-free service-domain spec shape (init/loader).** `DRIVER_DOMAINS` entry for `vfs_server.elf` with `requests=&[]` + `service` block (`DomainServiceSpec{name:"vfs"}`); spawn accepts zero requests — the resolve loop no-ops, no claim windows minted, DDENV authors a zero-entry block. Fresh init-root band for the domain (cnode/tcb + svc staging incl. notif triple) audited disjoint from every occupied row — claim window 64/65, `DOMAIN_DMA_EVIDENCE_SLOT`=69, sync 67/68, svc band 96..102 (child-side), init-root staging 270..277, stage 342..399, anchors 416.., choreo 450..459, grant 490, mbx 491..495, agent bands — per the r27_6-pin lesson the audit table must be complete, not sampled. Slot-audit pin (`r28_1`) + zero-request spawn pins. | host | — |
| 28.2 | **vfs_server domain arm.** The 27.4 `ServiceSlots` pattern ported to vfs_server: domain arm selects `DOMAIN_SERVICE_*` slots (registry@96, svc EP@97, provider TCB@98, client EP@99, REQ/RSP notifs), agent arm keeps `CHILD_CSPACE_*` for the fallback profile. On the domain arm: `blk` resolved by `OP_LOOKUP` on the minted registry EP (cap-deposit reply path proven by 27.4's own register leg), provider hops become direct reply-bound `SYS_CALL`/`D3_OP_NEXT` legs on the looked-up door — mailbox transport unused; `vfs` self-registers through the registry EP; the serve loop runs on the svc EP (main thread serves directly — no provider TCB needed on this arm, or spawned per spec — DQ-28-2). DDENV read kept to magic/version/`device_count==0` corroboration. Host pins (`r28_2`): arm selection, lookup-then-register ordering, zero-entry corroborate, frozen-file append-only discipline. | host | 28.1 |
| 28.3 | **F-12 — armed-deadline liveness correction (kernel).** Root-cause and fix the armed-IPC-deadline freeze: `schedule_next_timer` can program `set_oneshot(0)` (LAPIC off) on a queue that later gains a timer event — `arm_ipc_timeout` pushes `TimerEvent` into `timer_queue` without re-arming the hardware (`sched/scheduler.rs:2175-2210,2328-2348`), so any arming path that doesn't go through a subsequent `schedule_next_timer` leaves a frozen deadline. Fix shape: every `timer_queue` push site re-arms the oneshot when the pushed deadline precedes `last_programmed_delay` (or when the hardware is disarmed), under the queue lock already held; the invariant to pin is *non-empty `timer_queue` ⇒ armed oneshot*. Audit every `timer_queue.push`/`pop` site for the same edge (migration-deadline users included). Markers: `IPC_TIMEOUT_ARMED`/fired leg evidence on the svc wire. Do NOT delete the pacer here — 28.5 retires it behind evidence (P28-R7). Host pins (`r28_3`) + `cargo check` triple. | host | — (parallel-safe: `kernel/src/sched` disjoint from init/crate files) |
| 28.4 | **TCG evidence — the domain↔domain milestone.** `tools/run-r28-svc-tcg.sh` on the 27.5 runner: kernel triple (P28-R6), `storage-d1` driver, `registry.elf` + domain ELFs (`virtio_blk_driver.elf`, `vfs_server.elf` — now domain-spawned), `build_d1_disk.py` image. Ordered chains: boot spine → vblk domain spawn → DDENV corroborated → `blk` registered → **vfs domain spawn (zero claims)** → vfs's domain-side `blk` lookup → mount-through-`blk` over direct endpoint IPC → `vfs` registered → evidence client leg (vblk main thread's `vfs_client_leg` unchanged: HELLO→OPEN `multisector.bin`→READ stream byte-verify→CLOSE) → named ERR legs → revoke-under-service tail (27.5 choreography retained on the vblk spec) → clean-shutdown PASS. Fail-pattern scan adds `spawn denied`, `mbx`, `mailbox`, `bridge` absence-proof on the vfs path. N=5 × `--intremap {0,1}`. `.cmd.txt` sidecars per run. | emulated (TCG) | 28.1, 28.2, 28.3 |
| 28.5 | **Scaffolding retirement (init/loader + crate).** Once 28.4 is green: delete the svc-profile bridge wiring — `VFS_MBX_*` staging/mint leg, the bridge thread spawn, the choreo-proxied `vfs` registration, the `svc_domain_up` deferred-spawn coupling (vfs is now an ordinary `DRIVER_DOMAINS` entry — F-11 closed by construction) — and the `SVC_PACER_TCB` mint + `svc_pacer_thread` body (F-12 workaround, retired per P28-R7's evidence gate: re-run the milestone profile pacerless, N=2/posture, deadlines lapse, chains green — **then** delete). 27-rev F-8 dead state swept here: `PENDING_ERR`, write-only `REQUESTER_EP`, dead `init_send_words`/`init_recv_out`, unused `VFS_MBX_EP` mint on the domain path. Frozen `CHILD_CSPACE_MBX_*`/`VFS_MBX_*` constants are not removed (additive-only file) — documented as agent-profile transport. | host + TCG | 28.4 |
| 28.6 | **Agent endpoint-decay — bounded diagnosis.** The second defect the 27.5 wire hides: a `spawn_agent` child's endpoint IPC decays late-boot (queued sends / CALL reply delivery wedge — the reason the bridge + reply-bound wire exist; `vfs_server` comments name it at HEAD). Bounded leg: reproduce on a host-model or instrumented TCG harness — a dedicated `spawn_agent` child running a CALL/SEND+RECV loop past the decay onset; bisect the mechanism (endpoint queue vs reply-binding vs spawn-shape provisioning delta vs the domain path, which demonstrably does NOT decay — the vblk domain drives registry/door IPC every run). Disposition: root cause small → fix + retire the workaround class; root cause structural → documented deferral naming the mechanism, and the agent-vs-domain provisioning difference recorded as the constraint. Explicitly bounded — this step diagnoses first, fixes only if cheap. | host + TCG | 28.4 (rides the milestone runner; standalone instrumented run acceptable) |
| 28.7 | **Residuals sweep — spawn-lifecycle residual + 27-rev minors.** (i) `spawn_unwind`'s documented residual — one orphaned VSpace (`vspace_create` returns a bare PML4 phys — no cap, no destroy verb) + one `SchedulerManaged` TCB object per failed spawn — goes to architect ruling: `SYS_VSPACE_DESTROY` verb design (authority model: who may destroy a phys-addressed VSpace), kernel-side teardown bound to CNode/TCB-object death, or permanent documented bound (DQ-28-4). (ii) 27-rev minors: F-5 stream aliasing (requester-keyed staging on badge vs pinned single-requester contract — disposition with a pin either way); F-6/F-7 bridge shape warts (consumed by 28.5's retirement — verify); F-9 `DomainServiceSpec` doc drift (RW→RW|GRANT text fix); F-10 unconditional `IRQ_NOTIF` mint (mint-on-demand vs documented inert); F-11 closed by 28.5; F-13 IRQ-driven fault drain stays deferred (§11 IRQ door); F-15 IRQ-leg-never-exercised honesty record re-affirmed. (iii) Verify the 27.8b tree-wide asm pass covered the two pre-existing carry-over sites (`init/src/main.rs:812`, `:1683`). (iv) F-22-9 wrapper check for any verb this phase's domains touch. Per-item dispositions in the Carries table; pins only where named. | host | — |
| 28-rev | Internal adversarial + fidelity review of the phase (24.7/25-rev/26-rev/27-rev precedent). | review | all |

Step numbering is provisional — the architect may re-scope. Lane
discipline: disjoint file ownership (28.1 `init/src/loader.rs` spec
table + `shared/slot_layout.rs` audit + `r28_1` pins; 28.2
`vfs_server/` + `crates/veridian-vfs-*` docs only; 28.3
`kernel/src/sched/` + `r28_3` pins; 28.4 `tools/` + `kernel/logs/`;
28.5 `init/src/loader.rs` + `init/src/main.rs` — sequence after 28.1
(same files); 28.6 `kernel/src/ipc/` + a fixture child — disjoint
from 28.3's sched surface but both kernel: sequence anyway for review
hygiene; 28.7 pins/docs cross-cutting, lands last before review),
`git pull --rebase` before push, ledger rows appended at table end.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| `vfs_server` boots as a `spawn_agent` child and reaches `blk` only through the init mailbox bridge | 27.5 evidence architecture (endpoint-decay workaround) | **Closed by 28.1/28.2/28.4** — vfs becomes a served domain; the milestone profile never builds the bridge |
| Armed IPC deadlines can freeze when the last runnable thread blocks with no near timer event; `SVC_PACER_TCB` is a load-bearing workaround | 27-rev F-12 (kernel `schedule_next_timer`/`arm_ipc_timeout` re-arm edge) | **Closed by 28.3 + 28.5** — kernel fix + pacerless TCG evidence gate, then delete |
| `spawn_agent` child endpoint IPC decays late-boot (the defect the reply-bound wire + bridge compensate for) | 27.5 lane record (`aed0499`), `vfs_server` source comments | **28.6** — bounded diagnosis; fix-if-small else documented deferral naming the mechanism |
| `spawn_unwind` residual: one orphaned VSpace (no `SYS_VSPACE_DESTROY` — VSpace is not a cap) + one `SchedulerManaged` TCB per failed spawn | 27.7 documented bound | **28.7 → DQ-28-4** — architect ruling on the ABI-amendment-class verb vs kernel-side teardown vs permanent bound |
| 27-rev F-5 stream aliasing (globals not requester-keyed) | 27-rev | **28.7** — disposition: requester-keyed staging or pinned single-requester contract |
| 27-rev F-6/F-7 bridge reply-discard + bit-consumption warts | 27-rev | **Consumed by 28.5** on the milestone profile; verify |
| 27-rev F-8 dead state (`PENDING_ERR`, `REQUESTER_EP`, dead helpers, `VFS_MBX_EP`) | 27-rev | **Closed by 28.5** |
| 27-rev F-9 `DomainServiceSpec` doc drift | 27-rev | **Closed by 28.7** (doc text) |
| 27-rev F-10 unconditional IRQ-notif mint | 27-rev | **28.7** — mint-on-demand or documented-inert disposition |
| 27-rev F-11 `svc_domain_up` coupling | 27-rev | **Closed by 28.5** — vfs is an ordinary domain entry |
| F-13 IRQ-driven fault drain | 25-rev carried | **Left open** — itself a §5/§11 IRQ-door item |
| F-15 IRQ bind/ack leg never executed (every TCG line `IsaCollision`/`PinAbsent` — QEMU routes 00:02.0/00:03.0 INTx onto the GSI-11 UART fixture) | 27-rev honesty record | **Left open** — needs a posture that authors a non-colliding line; the implemented leg stands untested-but-honest |
| MSI/MSI-X door; IRQ trigger/polarity/destination; shared-IRQ semantics; Shared-access shapes (§1.5); SharedFrame (§7.3); async VMM channel/exit deadline; `Failed` hardware-reset | contract §11 named deferrals | **Left open** — amendment-class (architect) or hardware-gated; evaluated in the milestone-selection block |
| Real-inventory authoring remainder (BAR/class codes — the part 27.6's IRQ slice did not consume) | §11 + DQ-26-6 | **Deferred to the e1000 phase** — DQ-28-7 records it needs a post-freeze authoring-point ruling (INV-DD-11) + the 26.5 window-size restrict revisit |
| Raw-MMIO driver model (e1000 real NIC: BAR windows + non-virtio transport + ring DMA + IRQ) | P26/P27 out-of-scope | **Deferred — recommended Phase-29 headline** (DQ-28-7); TCG ceiling analysis recorded there |
| `SYS_VIRTIO_*` OwningRoot check on use-verbs | DQ-26-3 ratified no | **Left open** — binding-table confinement stands |
| DQ-27-8 framebuffer console dead under TCG (26.5 restrict collateral) | 26-rev note — architect-owned | **Left open** — unchanged |
| REGISTRY wedge workaround (Phase-11.4) | carried | **Watch item** — a1 fix merged; registry remains an agent (DQ-28-8 records why it isn't moved this phase) |
| 25.12 real-hardware run; 24.7 formal external review | user-owned | **Left open** — user-owned |
| F-22-9 wrapper coverage (`libveridian` verbs the consuming phase needs) | ABI contract §9 | **28.7** — coverage check for verbs the vfs-domain leg touches |
| 27.8b pre-existing IPC-asm carry-over sites (`init/src/main.rs:812` `echo_srv_recv_word`, `:1683` `r01b3_recv_with_output`) | 27-rev F-2 note | **28.7** — verify the tree-wide pass covered them; pin if not |

## Design questions (provisional rulings — evidence may revise)

- **DQ-28-1 Claims-free domain env shape:** a `service`-only spec
  authors a zero-entry DDENV (`device_count==0`, magic/version
  intact) at the usual `DDENV_MAP_VADDR` — uniform RDI door, honest
  corroborate — vs. skipping the DDENV page entirely for
  deviceless domains. Recommend the zero-entry block: the domain's
  entry convention stays identical (spawn can't tell which arm it
  booted without reading env), and a missing page invents a second
  boot contract for no gain.
- **DQ-28-2 Provider thread on the vfs domain arm:** `DomainServiceSpec`
  mints a provider TCB at slot 98, but vfs's only job is serving —
  its main thread can serve directly (no evidence-client leg like
  vblk's). Options: (a) main thread serves on the svc EP, provider
  TCB minted but unused (recommended — simplest; the mint is
  spec-uniform); (b) spawn the provider per the uniform shape
  (keeps one code path but adds a thread for nothing); (c) spec
  flag to skip the provider mint (one more spec field for a
  cosmetic saving).
- **DQ-28-3 Bridge retention:** the `VFS_MBX_*` mailbox + bridge
  remain the only working transport for the *agent-profile* vfs
  spawn (endpoint IPC decays there — that's the defect 28.6
  diagnoses). Options: (a) retain bridge for the agent profile,
  unwire it on the milestone profile (recommended — the bridge is
  scaffolding for a live defect, not dead code, until 28.6's
  disposition lands); (b) delete outright and accept the agent
  profile's vfs being non-functional; (c) delete after 28.6's
  fix if it lands this phase. Architect decides the fallback
  contract.
- **DQ-28-4 `SYS_VSPACE_DESTROY`:** the spawn_unwind residual
  needs a VSpace teardown path. Options: (a) new syscall verb —
  but VSpace is a bare phys address, not a cap: the verb needs an
  authority design (any caller knowing the phys could destroy a
  foreign VSpace — a real contract question, not a small row);
  (b) kernel-side teardown bound to the owning CNode's destroy or
  the dead TCB's lifecycle (no new ABI, but the orphan VSpace was
  never bound to a live object — kernel tracking needed);
  (c) permanent documented bound (one VSpace+TCB pair per failed
  spawn — bounded, init-only, not unbounded). Recommend (b) as the
  no-ABI-amendment path if tractable; **architect-owned** — this
  is the ABI-freeze-relevant row.
- **DQ-28-5 Endpoint-decay step bound:** 28.6 is scoped diagnosis +
  fix-if-small, not a mandate to rewrite the IPC layer. If the
  mechanism is structural (e.g. the endpoint-queue design itself),
  the disposition is a documented deferral + the recorded
  agent-vs-domain provisioning delta as the operative constraint.
  Alternatives: fold diagnosis into 28.5 (rejected — retirement
  shouldn't wait on an open-ended investigation), or defer without
  diagnosis (rejected — the defect dictated the wire shape; leaving
  it unexplained mis-prices the workaround).
- **DQ-28-6 Pacer evidence gate:** retire `SVC_PACER_TCB` only after
  the milestone profile runs green without it — recommended gate:
  28.4 lands with the pacer still minted (fix in kernel, workaround
  in place), 28.5 removes the mint and re-runs N=2/posture
  pacerless; an `IPC deadline` lapse marker on the svc wire is the
  positive evidence the LAPIC is armed (previously impossible).
- **DQ-28-7 Second-transport timing (recorded evaluation):** the
  raw-MMIO e1000 domain is the honest Phase-29 candidate — a real
  NIC driver needs (i) BAR-window authoring: PCI probe data
  postdates the inventory freeze, so BAR authoring needs a
  post-probe amendment hook (INV-DD-11 boot-frozen — contract-visible)
  or a declared-fixture record (weaker: names TCG-fixed addresses,
  not probed ones); (ii) the 26.5 window-size restrict revisited or
  a per-page BAR-slice declaration (e1000 BAR0 = 128 KiB); (iii)
  ring DMA: claim-domain attach is §5.1-gated under TCG — the G3
  bypass route needs a ruling on whether it extends to a second
  endpoint; (iv) IRQ leg: 00:02.0's INTx IsaCollides on GSI-11 like
  vblk's. TCG ceiling this phase would be MMIO register-read
  evidence — real but thin for a headline. Recommend: defer; the
  two rulings it needs (authoring point + G3 scope) are architect's
  and could be pre-decided for Phase 29.
- **DQ-28-8 Registry-as-domain:** with vfs moved, `registry.elf` is
  the last service-role `spawn_agent` consumer in the milestone
  profile (llm/vision aren't staged). Options: leave registry an
  agent (recommended — domains register through it; a domain can't
  publish "registry" for itself, and the lookup path needs it live
  before the service legs run — self-hosting the naming service is
  a bootstrap-order project, not a step), or port it later.
- **DQ-28-9 Multi-requester service surface:** F-5's aliasing means
  the published doors are single-requester by construction today.
  Options: (a) pin the single-requester contract + a typed
  `busy`/`no-session` ERR marker when a second requester HELLOs
  (recommended — honest boundary, cheap); (b) requester-keyed
  staging (badge-keyed `PROVIDER_STAGE` — real provider work,
  defensible as its own step). Architect decides the contract's
  concurrency claim.

## Out of scope

Real-hardware steps (user-owned: 25.12); MSI/MSI-X door + IRQ
trigger/polarity/destination + shared-IRQ semantics (§11 —
amendment-class, evaluated and deferred); SharedFrame + async VMM
channel + `Failed` hardware-reset (VMM-track or hardware-gated);
raw-MMIO e1000 driver implementation (DQ-28-7 — recommended Phase-29
milestone pending two architect rulings); the full endpoint-queue
redesign (28.6 is bounded diagnosis + fix-if-small); `docs/ring0/`
text; `D3_VFS_WRITE`/`d3_contract.rs` wire changes (amendment-class);
registry-as-domain bootstrap work (DQ-28-8); 24.7 external review
(user-owned).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows; the planning lane records no ledger row) | — | — |
| 28.1 | **Claims-free service-domain spec shape (init/loader).** `DRIVER_DOMAINS` gains a fifth entry for `vfs_server.elf`: `requests=&[]` + `sync=None` + `service=Some(DomainServiceSpec{name:"vfs"})` — the skipped idx-4 stride (cnode 240 / tcb 241 / svc staging 242..247 / anchor 248 declared-never-minted) and the fresh staging window 600..639. `spawn_driver_domain` accepts zero requests: the inventory door is now gated on `!spec.requests.is_empty()` (a claims-free spec carries no inventory dependency), both loops iterate `spec.requests` and no-op, no claim window/`Authority` mints — and the DDENV is still authored zero-entry (`device_count=0`, magic/version intact) + mapped at `DDENV_MAP_VADDR` (uniform RDI door); the seven `DOMAIN_SERVICE_*` mints fire on `service=Some` identically to blk. `spec_claims_elf("vfs_server.elf")` gates `stage_vfs_elf` in main (P26-R8 model) — the agent-profile mailbox/bridge/`spawn_agent` path survives intact for profiles that drop the spec (DQ-28-3a); the blk choreo self-skips via `vfs_len != 0`. Pins `r28_1` (9 tests): spec block, table shape (5 specs/2 svc/3 None), zero-request acceptance, zero-entry DDENV door, child footprint {0,1,96..102}, sync-less no-choreo, agent-path retention, and the complete 42-row init-root disjointness audit + child-band audit. `r27_3` count pin updated 1→2 `service:Some`. Host 1651/0/19 +19 doctests; `cargo check` green (kernel default + iommu-program + milestone triple; shared/init/libveridian/vmm_smoke). Interim (expected): the domain-spawned vfs runs the agent-shaped arm — the domain-arm port is 28.2. Sidecar `r28-1-cfspec`. | done (host) | `phase28 28.1:` |
| 28.7 | **Residuals sweep — spawn-lifecycle residual + 27-rev minors.** **(i) DQ-28-4 → tractable (b), implemented — no new verb.** Three-piece kernel-side teardown: (a) the Tcb `SchedulerManaged` pin is conditional on a *live* binding (`bound_thread_idx` → `with_tcb_mut`), so unbound TCB shells are ordinary residue — routed through `free_residual_object` in both the reclaim pass and `free_orphan` (`report.tcbs` counted); (b) `SYS_TCB_DELETE` carries a last-binder hook — captures the deleted thread's `vspace_root` before the slot clears, then destroys the root via `destroy_vspace` iff it is `Registered` and no remaining thread binds it (the same contract `SYS_PROCESS_EXIT`'s reaper applies; refusal logs+retains, never fails the delete); (c) `spawn_driver_domain` moved `vspace_create`+`tcb_create`+`tcb_configure_rdi` ahead of staging so every post-bind abort unwinds through `tcb_delete` and reclaims the VSpace. **Remaining documented bound (per ruling (c) allowance): one VSpace per spawn that fails at `tcb_create`/`tcb_configure`** — phys-addressed, never bound, unreachable by lifecycle teardown by construction. Rejected alternatives: cnode-owner re-parenting (multi-cspace UAF hazard), orphan-sweep on "0 bound threads" (legit steady-state), unwind-time synthetic bind (fails under the PMM pressure causing aborts). **(ii) 27-rev minors:** F-5 → **DQ-28-9(a) implemented** — first HELLO binds `session_tid` (kernel-delivered `out[0]`) on the vblk phase-B door AND the vfs door; foreign-sender HELLO while open → typed `busy` marker + `D3_OP_ERR`, binding stands; same-sender re-HELLO idempotent (drop-ACK resend-safe); no session-close op — one requester per door epoch. `door_probe` dropped its HELLO (provider's own threads share the door but are not requesters). Phase-A mailbox loop unchanged — no sender id on the mbx transport, single-producer bridge by construction. F-9 → **closed** (`client_endpoint_slot` doc RW→RW\|GRANT). F-10 → **documented-inert** (mint-on-demand rejected — uniform DOMAIN_SERVICE band shape beats per-spec variability; consume-side gate `irq_slot==DDENV_SLOT_NONE→VBLK_IRQ_ABSENT` makes the unbound Notification provably inert). F-6/F-7/F-8/F-11 → **recorded for 28.5** (bridge retirement consumes the wart set: dead `REQUESTER_EP`/`CLIENT_EP` state + dual transport). F-13 → **deferred** (§11 IRQ door). F-15 → **re-affirmed** (IRQ leg never exercised on un-authored lines; `VBLK_IRQ_ABSENT` is the honest record). **(iii) 27.8b carry-over verified** — `echo_srv_recv_word` + `r01b3_recv_with_output` already conform (all kernel-written regs `inout(_)=>_`, r13 declared, `nostack`) — pin-only. **(iv) F-22-9 verified** — every verb the vfs-domain leg needs has a libveridian wrapper (`ipc_send`/`ipc_receive`/`ipc_receive_zero_copy`/`ipc_call`/`ipc_reply_recv`, `signal`/`wait`/`yield_now`, `tcb_create`/`tcb_configure`/`tcb_start`, `cnode_mint`/`cnode_copy`/`cnode_revoke`, `device_claim`; registry OP_LOOKUP/OP_REGISTER ride on IPC payloads, not verbs) — zero additive wrappers. Host pins `r28_7` (10 tests); suite **1661/0/19** (+19 doctests); `cargo check` green — kernel default + milestone triple, shared/init/libveridian/vmm_smoke/vfs_server, vblk plain + storage-d1. Sidecar `kernel/logs/solo-integration/r28-7-residuals.cmd.txt`. | done (host) | `phase28 28.7:` |
| 28.2 | **vfs_server domain arm (the 27.4 `ServiceSlots` port).** The ELF now boots two arms off the uniform RDI door: `rdi==0` → the untouched agent arm (mailbox transport, choreo-proxied register, READY doorbell — `VFS_LEGACY_MODE reason=no-rdi`); `rdi/arg0 != DDENV_MAP_VADDR` divergence → `VFS_RDI_MISMATCH` FAIL; `corroborate_ddenv_zero` (magic + version + `device_count==0` — claims-free, nothing resolved) → the domain arm. `SLOTS_DOMAIN` binds the minted band (registry EP@96 / svc door EP@97 / provider TCB@98 minted-unused per DQ-28-2a / client EP@99); `SLOTS_LEGACY` keeps `CHILD_CSPACE_*`. `domain_boot`: `OP_LOOKUP` "blk" on EP96 (cap-deposit reply → `cap_slots[0]`, 4096-bounded) → HELLO → mount via `domain_read_range`/`domain_write_range` — direct reply-bound `SYS_CALL`/`D3_OP_NEXT` legs on the looked-up door, mailbox never touched; dropped NEXT replies restart the whole LOAD_RANGE (the provider cursor already advanced) — → `OP_REGISTER` "vfs" carrying the service-door cap → `serve()` on EP97 **on the main thread** (no `tcb_*` call exists in the file). Lookup-before-register ordering pinned. DQ-28-9a landed here: serve() gained the HELLO gate (`no-session` ERR) + `session_tid` binding from `sender_tid` — foreign HELLO/op → typed `busy` ERR, same-tid HELLO re-ACKs (gen-2 continuity leg safe); the open-failed/short-args/read-failed/unknown-op markers complete the taxonomy. Pins `r28_2` (13 tests): RDI capture, arm select, both slot sets + band values, zero-entry corroborate, ordering, cap-deposit lookup, self-register wire, reply-bound transport (no mbx on domain arm), main-thread serve, single-requester contract, reply-bound wire, agent retention, frozen-file discipline. Host 1664/0/19 +19 doctests; `cargo check` green (kernel default + milestone triple; vfs_server/shared/init/libveridian/vmm_smoke). TCG leg is 28.4; serial markers listed in the sidecar. Sidecar `r28-2-vfsarm`. | done (host) | `phase28 28.2:` |
| 28.3 | F-12: `timer_queue` push sites re-arm the LAPIC oneshot — `push_timer_event` is the sole enqueue path and re-programs the oneshot when the post-push head precedes the armed instant or the hardware is masked (`kernel/src/sched/timer_rearm.rs` decision fns, host-pinned); armed fastpath ops (`try_fastpath_lookup` SYS_CALL/SYS_REPLY_RECV) decline `r15 != 0` so the deadline is armed on the slowpath. Evidence markers `IPC_TIMEOUT_ARMED`/`IPC_TIMEOUT_FIRED`. Pacer untouched (P28-R7 — 28.5's gate). Pins `r28_3` (14); host 1656/0/19. Sidecars `r28-3-svc-tcg`, `r28-3-milestone`. | done | `phase28 28.3:` |
| 28.4 | **TCG evidence — the domain↔domain milestone, GREEN 5/5 × {intremap 0,1}.** `tools/run-r28-svc-tcg.sh` on the 27.5 shape; ordered chain boot spine → vblk spawn → DDENV → `blk` registered → **vfs domain spawn (zero claims)** → domain-side `blk` lookup → mount over direct endpoint IPC → `vfs` registered → HELLO→OPEN `multisector.bin`→READ 768B byte-verify→CLOSE → named ERR legs → revoke-under-service tail → clean timeout-124 — `chains=ARBVCP`, `order_pairs=all_honored` on all 10 runs; `spawn denied`/`mbx`/`mailbox`/`bridge` absent (0 hits, every log). **Three real kernel corrections the scaffolding was hiding — named loudly per lane rules:** (a) `Tcb::reply_thread` carried both reply-link roles and a serving thread's nested SYS_CALL clobbered the owed binding → vfs READ reply wedge (`vfs-read-chunk`); split into `reply_owed` (receiver-side) vs `reply_thread` (caller-side), and a non-waiting reply target now drops the binding instead of re-wedging. (b) Two delivery paths transitioned a SYS_CALL caller to `BlockedOnReceive` without the 10.1 pair — the REPLY_RECV chained-client commit ("predates the pairing" in-tree) and a pending-sender resume arm — reply validation could never accept them (`svc-hello-deposit` repro on the intermediate kernel); both now pair `reply_thread`, and the fastpath chain's receiver-side write moved to `reply_owed`. (c) `local_ticks` is frozen between ticks so same-window arms share a deadline — a stale `TimerEvent` could alias a live wait; per-core monotone `next_wait_seq` now stamps `TimerEvent.wait_seq`/`Tcb.ipc_wait_seq` and the drain requires deadline+seq. `IPC_TIMEOUT_FIRED`=1/run (doomed-client leg — expected); `VBLK_IRQ_ABSENT` documented boundary unchanged. Pins `r28_4` (10) + F-20-1/F-20-8 self-test extensions; host **1697/0/19**; `cargo check` green (kernel default + milestone triple). Evidence `kernel/logs/r28-4/intremap-{0,1}/` (+`.cmd.txt` per run, `.out.txt` per posture); narrative `kernel/logs/solo-integration/r28-4-milestone.cmd.txt`. | done (TCG) | `phase28 28.4:` |
| 28.5 | **Scaffolding retirement — svc-profile bridge + pacer, gated then deleted.** P28-R7 gate ran first: `run-r28-svc-tcg.sh` pacerless (mint commented out, all else intact) — **N=2 intremap-0 only** (`chains=all_present_in_order`, `order_pairs=all_honored`, `IPC_TIMEOUT_ARMED`/`IPC_TIMEOUT_FIRED` per run, 0 fail-pattern hits; the ir1 invocation died on a mid-edit script parse error — corrected per 28-rev F-2) — then deleted; post-deletion runs cover both postures N=2 × `{0,1}` all green. **Pacer:** `SVC_PACER_TCB` mint + `svc_pacer_thread` gone (F-12 closed by 28.3's re-arm). **Bridge wiring:** `VFS_STAGE`/`stage_vfs_elf`, the choreo vfs leg (paced spawn + `svc_vfs_bridge_thread` + READY wait + proxied `registry_register_cap`), `VFS_MBX_EP`/`SVC_VFS_BRIDGE_TCB` + the `VFS_MBX_INIT_VADDR`/`REQ_POSTED`/`REQ_ACKED` staging statics, bridge-only helpers (`init_send_words`/`init_send_cap`/`init_call`/`init_recv_out`, `registry_lookup_hit`/`registry_register_cap`), and main's `svc_domain_up` deferral — vfs is an ordinary `DRIVER_DOMAINS` entry (F-11 closed by construction); the choreo keeps only BLK_LIVE → unconditional `SVC_I2D_VFS_UP` (same timing as the milestone profile). **F-8 sweep:** `PENDING_ERR`, write-only `REQUESTER_EP` + `requester_save` restores (driver), write-only `CLIENT_EP` (vfs_server). **Retained per DQ-28-3a:** `spawn_agent`'s VfsServer mailbox mints, the vfs agent arm, the unconditional `spawn_agent` fallback behind `spec_claims_elf`; frozen `CHILD_CSPACE_MBX_*`/`VFS_MBX_*` constants stay — `slot_layout.rs` doc-marked agent-profile transport. Pins `r28_5` (7) + retargeted `r27_4`/`r27_5`/`r28_1` structural pins; host **1704/0/19** +19 doctests; `cargo check` green (kernel default + milestone triple; init/vfs_server/vblk(+storage-d1)/shared/libveridian/vmm_smoke). Post-deletion TCG: N=2 × `{0,1}` all green (chains + absence proofs). Evidence `kernel/logs/r28-5/{pacerless-,}intremap-{0,1}/`; narrative `solo-integration/r28-5-retirement.cmd.txt`. | done (TCG) | `phase28 28.5:` |
| 28.6 | **Agent endpoint-decay — bounded diagnosis → root cause found, small, FIXED.** The decay still reproduced at head `6ae35e7` (post-28.3/28.4): every baseline run wedged deterministic-late-boot at `SYS_SEND: receiver slot 4 reused before delivery` — echo/registry never completed. Confirmed seed (live TCG, head-field membership probes): `SYS_RECV`'s pending-consume arm ran `unblock_thread(pending.sender_idx)` unconditionally for non-CALL pendings — but a `pending_ipc` producer is *running* when it deposits (a delivered send never blocks; a queued sender is woken by the `Received` arm that pops it). When the recorded sender had since re-blocked on a *different* endpoint's queue (shared `prev_blocked`/`next_blocked` pair; sole members have clean links so membership lives only in the queue's head/tail fields), the unblock readied it **without unlinking** → its next block re-pushed it onto a queue that still named it → self-loop → stale-head pops → cross-endpoint desync → the wedge. Fix: delete the unconditional sender unblock (a queued sender is always woken by the pop path; there is no waiter to wake here) — **all three pending-consume arms** (SYS_RECV + both SYS_REPLY_RECV sites share the identical wrong assumption). Bisect: reply-binding/`reply_owed`/`wait_seq`/timer re-arm ruled out first (still reproduced); provisioning delta enumerated (agent = self-TCB+registry-EP+self-EP+scratch+tcb_configure vs domain = CNode+Untyped+96..102 band+tcb_configure_rdi+DDENV) — the tripping parties were the manual service spawns + init-tx reply EP, not spawn shape. Two latent defects unmasked post-fix, documented not fixed: (a) stale send-queue entries survive `SYS_TCB_DELETE` (needs TCB→queues back-reference — structural deferral; racy pager-test recv error, 1/4 runs); (b) ai_daemon imbalance migrates TID 5 to offline core under `-smp 1` → racy `smp.rs` frozen-topology panic or refused-migrate depending on target state (28.5 lane's init territory). Verified: 4/4 fixed runs 0 wedge, choreography + `multi-process echo test OK` + service continuity complete (incl. post-28.5-rebase run). Host pin `ipc_stale_link_repush_corrupts_both_endpoint_queues` (real `IpcEndpoint` code; seed named). Host **1705/0/19**; `cargo check` green (default + milestone triple). Diagnosis `kernel/logs/r28-6/DIAGNOSIS.md`; evidence `kernel/logs/r28-6/{decay-seed-instrumented,fix-verify,fix-verify-siblings}/`; sidecar `r28-6-decay-diag`. | done (TCG) | `phase28 28.6:` |
| 28-rev | **Internal adversarial + fidelity review — REVISE (0 critical / 1 major / 6 minor / 3 notes).** Fidelity: every merged claim verified against the tree — 28.1 bands + zero-request/zero-entry DDENV, 28.2 domain arm + busy contract, 28.3 sole-push re-arm + r15 decline, 28.4 split/pairing/wait_seq + 5/5×2 evidence, 28.5 retirements complete, 28.6 three-site fix + mechanism pin, 28.7 teardown + minors. **F-1 (major):** all three pending-consume arms key `is_syscall` off the producer's *live* `syscall_frame.rax`, not the deposit-time class — a SYS_SEND producer re-blocked inside a foreign SYS_CALL before consume gets `state=BlockedOnReceive` + a fabricated `reply_thread` (queued send dropped at revalidation; cross-endpoint reply theft). Minors: 28.5 ledger overclaims the P28-R7 gate (pacerless ran intremap-0 only — the ir1 invocation died on a mid-edit script parse error; post-deletion covers both postures); `arm_ipc_timeout` silent no-arm on a full timer queue; post-commit `sender_tid` slot-reuse TOCTOU; push_send/push_recv dying-guard check-then-link TOCTOU (the real mechanism under deferral (a) — a back-reference fix sketch is incomplete); blk door binds HELLO only (foreign-tid ops serviced on global stream state); vfs stream sentinel aliasing (0x35/0x37/MAX/MAX-1 data words abort reads). Both 28.6 deferrals re-verified real. Dead axes: wait_seq cross-core/wrap, timer re-arm races/bypass, wrong-field reply reads, recycled-tid steal, claims-bearing zero-DDENV, refuse-path lost wakeup, pacer cadence. Report `REVIEW-INTERNAL-PHASE28-2026-09-20.md`; sidecar `solo-integration/r28-rev.cmd.txt`; host **1705/0/19** + 19 doctests. | done | `phase28 28-rev:` |
| 28.8 | **28-rev findings closeout (corrective lane).** **F-1 (major):** `PendingIpc` gains deposit-time `is_call`/`sender_tid`/`sender_gen`, stamped by the producer that knows the intent (SYS_SEND `is_call=false`, SYS_CALL `is_call=true`, fault-forward `is_call=false`); all three pending-consume arms re-pair through the shared `pair_pending_call` — iff `pending.is_call` AND the producer passes the state sanity gate (generation match AND already-`BlockedOnReceive`-bound-to-this-receiver OR free of queue links in Running/Ready); gate failure skips the binding with a `pending-consume: CALL producer {} failed the pair gate` marker — a re-blocked SYS_SEND producer in a foreign CALL can no longer fabricate a reply binding off its live frame. **F-3:** `arm_ipc_timeout` → `bool`; on genuine saturation emits `IPC_TIMEOUT_REFUSED` + pre-marks `ipc_timed_out` so all 14 arm+block sites take the `SYS_ERR_IPC_TIMEOUT` path (identical leftover-clear as a real lapse via `take_ipc_timeout`) instead of an unbounded unobservable wait. TCG showed the queue saturates *routinely* on delivery-resolved leftovers, so `push_timer_event` now evicts stale occupants (`timer_event_live` = IPC-blocked AND stamped deadline+`wait_seq`) and retries once before reporting full — REFUSED means >MAX_TIMERS *live* armed waits. **F-4:** all three arms report `pending.sender_tid` (deposit-time identity); `u64::MAX` failure convention unified. **F-5:** r28-6 DIAGNOSIS deferral-(a) corrected to the push_send/push_recv check-then-link TOCTOU with a guard→link-window-closing sketch. **F-6:** blk door documented single-*opener* with ride-along ops (door_probe by design; no per-op tid checks). **F-7:** vfs sentinel aliasing documented as a wire-protocol restriction at `domain_read_range`. **F-8:** SYS_TCB_DELETE hook comment names the non-atomic scan→destroy residual. Pins `r28_8` (9 tests); `r28_3` sole-enqueue pin re-expressed (all pushes inside the helper, retry allowed); `r28_4` counts re-aligned to the shared helper; host **1714/0/19** + 19 doctests; `cargo check` green (kernel default + milestone triple; vfs/blk crates). TCG `run-r28-svc-tcg.sh` ×1 each posture: `chains=ARBVCP`, `all_present_in_order`, 0×`IPC_TIMEOUT_REFUSED` both postures; tail panic = pre-existing F-10, identical to baseline. Closeout notes `kernel/logs/r28-8/DIAGNOSIS.md`; evidence `kernel/logs/r28-8/tcg/intremap-{0,1}/`; sidecar `r28-8-28rev-closeout`. | done (TCG) | `phase28 28.8:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase28: PLAN-PHASE28 draft` |
| ARCHITECT (rulings + step acceptance) | **RATIFIED** — P28-R1..R8 confirmed; steps as drafted. DQ dispositions: DQ-28-1→zero-entry DDENV (uniform door); DQ-28-2→(a) main thread serves, provider minted-unused; DQ-28-3→(a) bridge retained for agent profile only; DQ-28-4→(b) kernel-side teardown bound to lifecycle if tractable, else (c) documented bound — NO new verb this phase (ABI-freeze-relevant: ruled deliberate); DQ-28-5→bounded diagnosis as drafted; DQ-28-6→evidence gate as drafted (pacer deleted only after green pacerless runs); DQ-28-7→e1000 deferred to Phase-29 headline; the two rulings (BAR authoring point, G3 scope extension) stay OPEN — decide at P29 planning, not prematurely; DQ-28-8→registry stays agent; DQ-28-9→(a) pinned single-requester + typed busy ERR |
| RE-REVIEWER | — |
