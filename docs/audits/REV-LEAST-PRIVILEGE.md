# REV-LEAST-PRIVILEGE — hostile review of audit/least-privilege

Date: 2026-09-28. Branch `rev/least-privilege-1` off
`hoplite/parion-f1e092d0` tip `8774500a` (the reviewed work is merged:
`least-privilege` commit `c70e0229`; report of record
`docs/audits/LEAST-PRIVILEGE.md`). Review lane — read-only on
production files: findings filed, no code fixed (pin module + this
report + ledger row + sidecar only). Commit style
`rev/least-privilege-1: ×N`; pins module `r_rev_least_privilege`
(`kernel/tests/r01a-host/src/r_rev_least_privilege.rs`).

Under review: 13 `CapRights::ALL` mints narrowed in place —
`init/src/loader.rs` ×10 (spawn_agent scratch frame
`0xFFFF_FFFF`→`W|G|V`; vfs ready/req notifs `ALL→WRITE`, rsp notif
`ALL→READ`, mailbox frame `ALL→RW`; spawn_domain self-CNode slot-0 and
bootstrap Untyped slot-1 `ALL→WRITE`; domain-service req/rsp/irq
doorbells `ALL→RW`), `pm/src/pm_loader.rs` ×2 (same minimal-root
pair), `kernel/src/cap/space.rs` ×1 (`interrupt_msi_bind`'s minted
Interrupt `ALL→READ` — the one cap-graph-machinery touch).

Verdict: **SOUND — `0c/0M/2m/2n`**. Every narrowed mint's asserted
minimum was re-derived against the kernel's actual gates and every
in-tree consumer was walked — including cross-domain IPC deposits,
dest-position cnode ops, lifecycle revokes, and the pm/program
spawn path. No consumer needs a dropped right; no behavioral break is
reachable on any in-tree path. Two doc-truth minors and two nits,
none affecting the shipped masks.

## Method

The gate map was rebuilt from `kernel/src/syscall/mod.rs` +
`kernel/src/cap/{space,transfer_policy}.rs` rather than trusting the
doc's §3 summary, then each narrowed cap's consumers were enumerated
by grep + callsite read across every userland crate:

- `SYS_RETYPE` = source Untyped `WRITE` (`syscall/mod.rs:751`).
- `SYS_SIGNAL`/`SYS_WAIT` on Notification = `WRITE`/`READ`;
  `SYS_SEND`/`SYS_CALL` on Endpoint = `WRITE`; `SYS_RECV`/`REPLY_RECV`
  = `READ`.
- `SYS_INTERRUPT_BIND` = Interrupt `READ` + Notification `WRITE`;
  `SYS_IRQ_ACK` = Interrupt `READ` + `irq_ack_allowed` (bound +
  singleton line).
- `SYS_INTERRUPT_MSI_BIND` = VirtioDevice `WRITE` + Notification
  `WRITE`; the minted cap installs via `insert_derived_cap` (no rights
  admissibility gate — any mask inserts).
- `SYS_CNODE_MINT`/`SYS_CNODE_COPY` = source cap `GRANT`
  (`resolve_source_grantable`, space.rs:2437-2462) + dest CNode `WRITE`
  (`destination_cnode_allows_insert`, transfer_policy.rs:7-10).
  `SYS_CNODE_MOVE` = dest CNode `WRITE` only — the source is a bare
  slot index in the caller's own root and consults liveness/type, not
  rights (`move_cap_between_slots`, space.rs:6810-6881; kernel comment
  :6832 "MOVE does not consult GRANT, so the type check is explicit").
- `SYS_CNODE_REVOKE` = rightless.
- `SYS_FRAME_UNMAP` = Frame `WRITE` for the caller's own mappings,
  `REVOKE` for mappings owned by another root.
- `SYS_VSPACE_MAP_FRAME` = Frame/IoMem `WRITE` (+ cross-root REVOKE);
  `SYS_FRAME_MAP`/`SYS_FRAME_PROTECT` = `decode_frame_page_flags`:
  cap `READ` always, `WRITE` for writable maps, `EXECUTE` for exec
  maps (helpers.rs:95-127).
- `SYS_TCB_CONFIGURE` = TCB `WRITE` + CNode `READ` at the cspace arg
  iff nonzero.
- `SYS_DMA_DOMAIN_CREATE` = authority + dest CNode `WRITE`
  (`resolve_dest_cnode`).
- IPC cap deposit (`deposit_ipc_caps_leg`, space.rs:7325+): resident
  `GRANT` gate at :7406, cross-CSpace Frame `REVOKE` gate at :7416;
  SEND leg delivers the resident cap verbatim; REPLY leg narrows
  Endpoint/Notification to `∩{WRITE}` (`reply_leg_delivered_cap`,
  :7279-7286). Send-side resolution (`resolve_ipc_send_caps`,
  space.rs:1776-1801) re-gates resident `GRANT` at :1795 — the wire's
  `cap_transfer[i].rights` literal is dead metadata; only
  `object_ref` marshals (`decode_cap_transfer_window`,
  libveridian/src/syscalls.rs:86-94).

## Per-mint verification

| # | mint | verdict | consumer walk |
|---|------|---------|---------------|
| 1 | scratch frame `W\|G\|V` | SOUND | vision `vspace_map_frame(…, FRAME_MAP_WRITE)` → Frame `WRITE` ✓ (vision_agent/main.rs:119); IPC deposit → resident `GRANT` ✓ + cross-CSpace Frame `REVOKE` ✓; llm's verbatim copy `vspace_map_frame` (W ✓, llm_agent:891), `frame_unmap` own mapping (W ✓, :926), `cnode_revoke` (rightless). No in-tree consumer calls `SYS_FRAME_MAP`/`FRAME_PROTECT` (the `READ` gates) or exec-maps the frame — the dropped `READ`/`EXECUTE` have zero reachable use. Registry holds an identical mint it never invokes. |
| 2 | vfs ready notif `WRITE` | SOUND | vfs's only verb is `signal(CHILD_CSPACE_READY_NOTIF_SLOT)` (vfs_server/main.rs:253). GRANT/REVOKE/EXECUTE/READ unused. |
| 3 | vfs mbx frame `RW` | SOUND | init pre-maps the page at `VFS_MBX_CHILD_VADDR` itself (loader.rs:1205-1210); vfs never invokes a frame verb on the cap — `RW` exceeds its real need while keeping the inert cap un-depositable (no G) and non-revocable-token-free. |
| 4 | vfs mbx req notif `WRITE` | SOUND | `signal` only (:1146). |
| 5 | vfs mbx rsp notif `READ` | SOUND | `wait` only (:1151). |
| 6 | domain self-CNode slot-0 `WRITE` | SOUND | every in-tree slot-0 reference is **destination position**: pm pack probe `cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, 0, PROBE_SLOT)` + `cnode_copy(PM_PACK_FRAME_BASE, 0, PROBE_SLOT)` (pm/src/pack.rs:38,50), vmm_smoke `cnode_copy(src, ROOT_CN_SLOT=0, slot)` (pt_leg.rs:421), `cnode_move(TMP_FRAME_SLOT, WIN_CN_SLOT=7, n)` (main.rs:344), `dma_domain_create(dma_auth, 0, slot)` (pt_leg.rs:1338,1633), bootcheck `cnode_copy(slot, CSPACE_SELF_SLOT, PROBE)` + `cnode_mint(src, CSPACE_SELF_SLOT, …)` + `cnode_move(…, 0, …)` — all gated by `destination_cnode_allows_insert` = CNode+`WRITE`. No domain passes slot 0 as a `TCB_CONFIGURE` cspace arg (all in-domain calls pass `0`; cross-domain configures in init/bootcheck pass residual-`ALL` cspace caps `CPTR_*_CSPACE_ROOT`/`CPTR_AUX_CNODE`, which still carry `READ`). No domain passes slot 0 as a mint/copy **source** (would need `GRANT`). |
| 7 | bootstrap Untyped slot-1 `WRITE` | SOUND | `SYS_RETYPE` is the only verb; gates Untyped `WRITE`. Domains that retype (vfs `DOMAIN_SERVICE_PROBE_TCB_SLOT`, tmpfs, vmm window, pm band retypes) all work under `WRITE`. No untyped cap is ever a mint/copy source or IPC payload. |
| 8 | req doorbell `RW` | SOUND — and understated | drivers `signal` it (vblk mbx_call :1256, blk-tcg-client :233); console **waits** on it (`wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT)`, console/main.rs:443) — `READ` is load-bearing today, not just "uniform band shape". |
| 9 | rsp doorbell `RW` | SOUND — and understated | conformance foreign thread **signals** it (`signal(DOMAIN_SERVICE_RSP_NOTIF_SLOT, 1)`, blk-tcg-client:202) and **waits** on it (:221); vblk waits it (:1257). `WRITE` is used today — the doc's "retained for the uniform band + any future server-side signal" is weaker than reality. |
| 10 | irq doorbell `RW` | SOUND | `interrupt_bind(irq, DOMAIN_SERVICE_IRQ_NOTIF_SLOT, badge)` needs Notification `WRITE` (console:207, vblk:1021); `wait(DOMAIN_SERVICE_IRQ_NOTIF_SLOT)` needs `READ` (console:360). |
| 11-12 | pm_loader pair `WRITE` | SOUND | pm-spawned programs (`user/*`: ask/bench/bulkread/bye/fetch/filereader/fsbind/fsprobe/hello/pmprobe) contain **zero** cnode_mint/copy/move/delete callsites; slot-0's only program-side contract is dest-position writes the kernel performs, and slot-1 never fires (`grant_untyped: false` on the spawn spec, spawn_door.rs:693). pm's own pair (minted by init's loader with `WRITE`) is used dest-position in pack.rs and as `SYS_RETYPE` authority for band retypes — both `WRITE`-gated. |
| 13 | MSI Interrupt mint `READ` | SOUND | minted inside `interrupt_msi_bind` via `insert_derived_cap` (no rights admissibility — mask is free) then `ownership::bind_cap` (bound-on-mint). The holder's only verb is `SYS_IRQ_ACK` (`lookup_typed_cptr(Interrupt, READ)` + `irq_ack_allowed` singleton check, mod.rs:5180); lifecycle close is rightless `cnode_revoke` (vmm_smoke dead-cap probes pt_leg.rs:2262,2268,2279). No `MSI_UNBIND` door exists. Divergence from the claim-slot sibling's `RWG\|REVOKE` is justified: the sibling mints *unbound* caps that ride `INTERRUPT_BIND` and may be legitimately delegated/swept; the MSI cap is bound at birth and GRANT would only open an onward-mint hole. |

## Findings

### m-LP-1 (minor, doc-truth) — the gate map overclaims `SYS_CNODE_MOVE`: it has no source-GRANT gate

LEAST-PRIVILEGE.md §3 asserts
"`SYS_CNODE_MINT/COPY/MOVE` need source `GRANT` + destination CNode
`WRITE`". False for MOVE: `move_cap_between_slots`
(space.rs:6810-6881) resolves the source as a bare slot index in the
caller's own root — the gates are source liveness/type
(`Authority` non-delegable, stale-cap refusal) and dest CNode `WRITE`.
The kernel comment at :6832 states it outright: "MOVE does not
consult GRANT, so the type check is explicit." Consequence is
conservative (the true gate is weaker than documented — every
destination-position slot-0 use still verifies), but the audit's
method table misstates the kernel. Defect pin binds both the doc text
and the kernel truth.

### m-LP-2 (minor, doc-truth) — the "20 residual `CapRights::ALL` sites" figure doesn't survive a recount

Literal census on the merged tree (excluding `kernel/tests`):
`CapRights::ALL` appears **29** times — `kernel/src/cap/space.rs` ×13
(10 production root-cspace authority literals at :1890-2028 + 3
`#[cfg(test)]` helpers at :7949/7966/7994), `capability.rs` ×3
(:285 `family_mask` default + :630/:644 test fixtures),
`cap/mod.rs` ×2 (test fixtures), `init/src/main.rs` ×3 (bootcheck
provisioning), and 8 dead `cap_transfer[].rights` metadata literals.
The doc's own category list already sums to 28 — its "3 kernel
test-fixture literals in `capability.rs`/`mod.rs`" bullet enumerates
four sites (`mod.rs:89,103` + `capability.rs:630,644`). "20" matches
no partition (literal 29, doc-category 28, production-only 22, table
rows 9). Defect pin binds the real per-file counts and the doc's
figure.

### n-LP-1 (nit) — doorbell rows 8-9 understate their own justification

RW isn't "uniform band shape" insurance: the conformance client's
foreign thread signals `DOMAIN_SERVICE_RSP_NOTIF_SLOT` and waits on
it, and console waits on `DOMAIN_SERVICE_REQ_NOTIF_SLOT`. Both
directions are exercised today; the doc's "retained for … future
server-side signal" frames a live dependency as speculative.

### n-LP-2 (nit) — scratch-frame row omits the dropped-READ door consequence

`READ` is correctly noted as dropped, but the doc doesn't record that
this kills `SYS_FRAME_MAP`/`SYS_FRAME_PROTECT` outright on the cap
(`decode_frame_page_flags` requires `READ` unconditionally). No
in-tree consumer uses them, so the narrowing stands — worth stating
explicitly since "the frame never uses" understates that the *doors*
are closed, not just unused.

## What verified clean (beyond the 13)

- Residuals hold: root-CSpace authority mints are genuine
  source-of-authority edges (every downstream `cnode_mint` intersects
  against them; init exercises RETYPE/BIND/rebind which need W/R/V);
  `family_mask`'s default arm feeds `created_cap_rights` at retype —
  the source floor, not a delivered edge; bootcheck's three
  provisioning mints carry the `GRANT` its choreo sweep needs as
  copy **sources**; claim-slot `RWG|REVOKE` siblings are curated, not
  `ALL`; the 8 `cap_transfer` literals are confirmed dead on the wire
  (only `object_ref` marshals; resident `GRANT` gate re-read at
  resolve).
- `resolve_ipc_send_caps`' resident-`GRANT` gate at :1795 means a
  narrowed (G-less) delivered edge also can't be *sent onward* over
  IPC — the export-path closure the doc claims is real twice over.
- Re-aimed cells verify at merged truth: `expected_count` loader =
  4,062 ✓, init/src total = 5,957 ✓, `r_rev_door_8`'s zero-`ALL.0`
  loader census and self-cnode-WRITE arm hold on this tree.
- No TCG-reachable behavioral break: every gate a narrowed cap could
  hit is a rights gate, and all are satisfied by the shipped masks;
  `insert_derived_cap` imposes no floor on the MSI mint.

## Pins

`r_rev_least_privilege.rs` binds: all 13 narrowed literals at their
sites (independent anchors); the kernel gate table
(`destination_cnode_allows_insert` = CNode+WRITE, retype/bind/ack
gates, deposit GRANT + cross-CSpace REVOKE + reply-leg ∩WRITE,
wire-model object_ref-only); consumer-side evidence (slot-0
dest-position callsites in pm/vmm/bootcheck, zero `cnode_*` ops in
`user/`, `grant_untyped: false`, conformance/console doorbell
bidirectionality, msi irq_ack-only consumption); defect pins binding
m-LP-1's doc overclaim against the kernel's "MOVE does not consult
GRANT" truth and m-LP-2's "20 sites" against the per-file literal
census; deliverables + `successor_admits`.
