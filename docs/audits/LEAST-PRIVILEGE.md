# LEAST-PRIVILEGE — tree-wide `CapRights::ALL` census + narrowing sweep

**Lane:** audit-least-privilege · **Branch:** `audit/least-privilege` (off `hoplite/parion-f1e092d0` = `daf6a2cf`) · **Pins:** `kernel/tests/r01a-host/src/r_least_privilege.rs`

## Method

Every `CapRights::ALL` literal and equivalent all-rights mint (`0xFFFF_FFFF` rights masks) across `init/src`, `pm/src`, `bootcheck/src`, `registry`, `shell`, `userland_rt`, `vfs_server`, `vision_agent`, `llm_agent`, `crates/virtio-blk-driver`, `conformance/blk-tcg-client`, and `kernel/src/cap` was enumerated and classified by:

1. **Minter** — who executes the `cnode_mint`/`Capability::new`/`Capability::for_object`.
2. **Recipient** — which CSpace/root receives the delivered edge.
3. **Provable need** — the exact rights each recipient's syscall set is gated on, per the ABI-freeze manifest (`SYS_RECV`/`SYS_REPLY_RECV` need Endpoint `READ`; `SYS_SEND`/`SYS_CALL` need Endpoint `WRITE`; `SYS_SIGNAL` needs Notification `WRITE`; `SYS_WAIT` needs Notification `READ`; `SYS_INTERRUPT_BIND` needs Interrupt `READ` + Notification `WRITE`; `SYS_IRQ_ACK` needs Interrupt `READ`; `SYS_RETYPE` needs Untyped `WRITE`; `SYS_CNODE_MINT`/`SYS_CNODE_COPY` need source `GRANT` (`resolve_source_grantable`) + destination CNode `WRITE` (`destination_cnode_allows_insert`); `SYS_CNODE_MOVE` consults no right on the source — the source is a bare slot index in the caller's own root, gated on liveness/type only (`Authority` non-delegable, stale-cap refusal), and gates destination CNode `WRITE` (`move_cap_between_slots`, space.rs: "MOVE does not consult GRANT"); `SYS_CNODE_REVOKE` is rightless; `SYS_FRAME_UNMAP` needs Frame `WRITE` on the own-cnode path and `REVOKE` on the non-owner path; `SYS_VSPACE_MAP_FRAME` needs Frame/IoMem `WRITE` (+ `REVOKE` on cross-root maps); `SYS_FRAME_MAP`/`SYS_FRAME_PROTECT` decode through `decode_frame_page_flags` — cap `READ` unconditionally, `WRITE` for writable maps, `EXECUTE` for exec maps; IPC cap deposit gates `GRANT` on the resident cap; cross-CSpace Frame deposit additionally gates `REVOKE`).
4. **Export path** — whether `GRANT` on the delivered edge would let the recipient mint it onward or deposit it over IPC (`cap_transfer` / `msg.cap_slots`).

**Wire-model note:** userland `cap_transfer[i].rights` literals are **dead metadata** — only `cap.object_ref` (a cptr) marshals across the ABI. The kernel resolves the resident cap at deposit time (`deposit_ipc_caps_leg`): the SEND leg delivers the resident cap verbatim; the REPLY leg narrows Endpoint/Notification to `∩{WRITE}`. Those literals are catalogued as metadata-only residuals — the authority question is decided by the resident mint, not the message literal.

## Verdict summary

13 mints narrowed in-place across `init/src/loader.rs` (10), `pm/src/pm_loader.rs` (2), `kernel/src/cap/space.rs` (1). 29 `CapRights::ALL` literals remain as documented residuals (10 kernel root-CSpace authority mints in `kernel/src/cap/space.rs`, 3 kernel `#[cfg(test)]` helpers in `space.rs`, 1 `family_mask` creation-rights default in `capability.rs`, 3 bootcheck provisioning mints in `init/src/main.rs`, 4 kernel test-fixture literals in `capability.rs`/`mod.rs`, 8 dead `cap_transfer` metadata literals — `pm/src/spawn_door.rs:976`, `userland_rt`, `vfs_server`, `vision_agent` ×2, `llm_agent`, `virtio-blk-driver`, `blk-tcg-client`).

**Flagged (cap-graph machinery touched):** the `interrupt_msi_bind` mint in `kernel/src/cap/space.rs` is the only narrowed site inside kernel cap ops; the other 12 narrowings are userland spawn-path mints (`init`/`pm` loaders).

## Narrowed mints

| # | site | old | new | provable need | export path closed |
|---|------|-----|-----|---------------|--------------------|
| 1 | `init/src/loader.rs` spawn_agent scratch frame (`CHILD_CSPACE_SCRATCH_FRAME_SLOT`) | `0xFFFF_FFFF` | `W\|G\|V` | vision `vspace_map_frame` (W), IPC deposit to llm (G + cross-CSpace Frame V); llm's verbatim-delivered copy maps/unmaps (W) and revokes rightless | ALL dropped EXECUTE + READ — dropping READ also closes `SYS_FRAME_MAP`/`SYS_FRAME_PROTECT` outright (`decode_frame_page_flags` requires cap `READ` unconditionally), not merely disuse; no in-tree consumer calls either door |
| 2 | `init/src/loader.rs` VfsServer ready notif | `ALL` | `WRITE` | vfs `signal(CHILD_CSPACE_READY_NOTIF_SLOT)` — SYS_SIGNAL gates WRITE | G/V/E removed — cap can no longer be minted onward or deposited |
| 3 | `init/src/loader.rs` VfsServer mailbox frame | `ALL` | `RW` | vfs never invokes a frame gate on it (init pre-maps the page at `VFS_MBX_CHILD_VADDR`); RW is the door-8-r1 floor for inert-cap delivery | G/V/E removed — no onward mint or IPC deposit |
| 4 | `init/src/loader.rs` VfsServer req notif | `ALL` | `WRITE` | vfs `signal(CHILD_CSPACE_MBX_REQ_NOTIF_SLOT)` | as #2 |
| 5 | `init/src/loader.rs` VfsServer rsp notif | `ALL` | `READ` | vfs `wait(CHILD_CSPACE_MBX_RSP_NOTIF_SLOT)` — SYS_WAIT gates READ | W/G/V/E removed — can't even signal the doorbell it only reads |
| 6 | `init/src/loader.rs` `spawn_domain` self CNode at child slot 0 | `ALL` | `WRITE` | every in-tree slot-0 use is as a `cnode_mint`/`cnode_copy`/`cnode_move` **destination** (pm pack probe, vmm_smoke copy, bootcheck mints) — all gate CNode `WRITE`; no domain passes slot 0 as a `TCB_CONFIGURE` cspace arg (needs `READ`) or as a GRANT source | G/R/V/E removed — domain can't mint its own cnode cap onward or deposit it |
| 7 | `init/src/loader.rs` `spawn_domain` bootstrap Untyped at slot 1 | `ALL` | `WRITE` | `SYS_RETYPE` (and the `retype_*_into` wrappers) is the only verb on it — gates Untyped `WRITE` | G/R/V/E removed — untyped can't be minted/copied onward |
| 8 | `init/src/loader.rs` domain-service req doorbell (`DOMAIN_SERVICE_REQ_NOTIF_SLOT`) | `ALL` | `RW` | blk/conformance clients `signal` it (WRITE) and console `wait`s on it (`wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT)`) — both directions are live today, not band-shape insurance; the vfs-domain arm leaves it inert | G/V/E removed |
| 9 | `init/src/loader.rs` domain-service rsp doorbell (`DOMAIN_SERVICE_RSP_NOTIF_SLOT`) | `ALL` | `RW` | clients `wait` on it (READ) and the conformance foreign thread also `signal`s it (`signal(DOMAIN_SERVICE_RSP_NOTIF_SLOT, 1)`) — WRITE is load-bearing today, not held for a future server-side signal | G/V/E removed |
| 10 | `init/src/loader.rs` domain-service irq doorbell (`DOMAIN_SERVICE_IRQ_NOTIF_SLOT`) | `ALL` | `RW` | `interrupt_bind` needs Notification `WRITE`, IRQ `wait` needs `READ` (console irq4 leg, vblk `irq_evidence_leg`) | G/V/E removed |
| 11 | `pm/src/pm_loader.rs` self CNode at slot 0 | `ALL` | `WRITE` | same proof as #6 — pm-spawned programs (`user-*.elf`) never invoke cnode ops beyond rightless `cnode_revoke` | G/R/V/E removed |
| 12 | `pm/src/pm_loader.rs` bootstrap Untyped at slot 1 | `ALL` | `WRITE` | same proof as #7; additionally never fires today (`grant_untyped: false` on all pm-spawned programs) — narrowed for truth at the cell | G/R/V/E removed |
| 13 | **`kernel/src/cap/space.rs` `interrupt_msi_bind` MSI Interrupt mint (CAP-GRAPH MACHINERY)** | `ALL` | `READ` | the cap arrives already bound to the notification inside the same call; the holder's only subsequent verb is `SYS_IRQ_ACK` which `lookup_typed_cptr`s at Interrupt+READ (the claim-slot sibling mint's wider `RWG\|REVOKE` mask is a curated policy, not a gate need) | G/V/W/E removed — a bound MSI cap can no longer be minted onward or IPC-deposited at all |

Narrowing notes:

- **#6/#11 are the highest-value closures.** A GRANT-bearing self-CNode cap is the one mint whose rights let a domain launder *other* caps through its own cspace as `cnode_mint` destinations — dropping GRANT removes a cross-cap laundering primitive, not just this cap's own export. All in-tree consumers were enumerated (pm pack probe `cnode_copy(PM_PACK_FRAME_BASE, 0, PROBE_SLOT)`, vmm_smoke `cnode_copy(src, ROOT_CN_SLOT, slot)`, bootcheck `cnode_mint(src, CSPACE_SELF_SLOT, …)`); every one is a WRITE-gated destination use.
- **#13 diverges deliberately from the claim-slot sibling** (`ClaimSlot::Interrupt` → `RWG|REVOKE`, "same curated mask as the DeviceHandle sibling"). The sibling's mask serves *unbound* claim caps that the holder passes to `SYS_INTERRUPT_BIND` and may legitimately delegate; the MSI mint produces an already-bound cap whose only verb is ack. Flagged because it is the one narrowed mint inside kernel cap-graph machinery — the proof rests on `irq_ack_allowed` liveness-checking rather than right-gating, plus `lookup_typed_cptr(…, Interrupt, READ)` at both the bind and ack doors.
- door-8-r1 established the pattern: the step-7.5 sync mints went `ALL→RW` to close an IPC-deposit export path. Rows 1–12 apply the same reasoning tree-wide; row 13 applies it inside the kernel.

## Residuals (ALL retained — documented)

| site | verdict | reason |
|------|---------|--------|
| `kernel/src/cap/space.rs` `create_root_cspace` — root CNode, bootstrap/frame/MMIO/framebuffer Untypeds, agent-mem Untypeds, IoPort `0xFFFF0000`, Interrupt `0xFF0000`, Policy (`:1890-2028`, SystemManager + Minimal profiles) | residual | init is the source of authority for the whole tree — every downstream mint intersects against these originals, so they must carry GRANT; init also exercises every gated verb (RETYPE needs W, BIND needs R, TCB rebind needs V). Narrowing the source clamps every mint issued from it — not safe-local. |
| `kernel/src/cap/capability.rs:285` `family_mask()` default arm | residual | creation-rights default for object families; downstream `cnode_mint` intersects requested rights against it. The VM/DmaDomain/Authority arms are already curated; the default is the source-of-authority floor, not a delivered edge. |
| `kernel/src/cap/space.rs:7949,7966,7994` `test_create_{endpoint,notification,frame}` | residual | `#[cfg(test)]` helpers — fixture authority, never shipped. |
| `kernel/src/cap/{mod.rs:89,103, capability.rs:630,644}` unit-test literals | residual | `#[cfg(test)]` fixtures. |
| `init/src/main.rs:95` bootcheck authority loop (IOPORT, INTERRUPT, MMIO_RESERVED, FRAME_UNTYPED, POLICY, REGISTRY_ENDPOINT, AGENT_TCB), `:102` r01b3 mode slot, `:125` ready sentinel | residual | bootcheck is the conformance exerciser — its charter is exercising the widest legal authority surface, and `deliver_bootcheck_choreo` re-copies init's originals (GRANT intact) so bootcheck's own mints reach every domain's cnode. Weakening the exerciser's provisioning would silently shrink conformance coverage. |
| `pm/src/spawn_door.rs:976`, `userland_rt/src/lib.rs:699`, `vfs_server/src/main.rs:402`, `vision_agent/src/main.rs:63,147`, `llm_agent/src/main.rs:805`, `crates/virtio-blk-driver/src/main.rs:1302`, `conformance/blk-tcg-client/src/main.rs:263` | residual (metadata-only) | `cap_transfer[].rights` literals — dead on the wire (only `object_ref` marshals); the kernel resolves the resident cap's rights at deposit. Leaving them documents "sender requests all"; the real gate is the resident mint. Two are pinned as-is (`r_v_audit1` on urt, `r_ulib_audit1` on vision). |
| `kernel/src/cap/space.rs:2918` `ClaimSlot::Interrupt` mint `RWG\|REVOKE` | minimal-already (not ALL) | curated claim-slot mask — GRANT serves legitimate sub-delegation of unbound claim caps, REVOKE matches the claim-sweep model. Recorded for completeness; not an ALL mint. |
| `init/src/loader.rs` already-narrow mints (TCB `WRITE`, registry EP `WRITE`/`RW`, self EP `RW\|GRANT`, probe TCB `WRITE\|REVOKE`, llm notifs `RW`, service EPs `RW\|GRANT`, provider TCB `WRITE`) | minimal-already | prior lanes (door-8-r1, pm-domain, slot-498) already narrowed these; verified each against the recipient's verb set during this sweep. |
| child-cnode caps at `spec.cnode_slot` in init's root (retype default `family_mask` ALL) | residual | init-side edge — the choreo sweep's `cnode_copy(spec.cnode_slot, child_root_slot, spec.cnode_slot)` needs GRANT on it to deliver to bootcheck. Init-side caps are authority-source edges (same residual class as create_root_cspace). |

## What changed where

- `init/src/loader.rs`: 10 narrowings (rows 1–10). LoC 4,043 → 4,062 (rights literals + Re-aim comments).
- `pm/src/pm_loader.rs`: 2 narrowings (rows 11–12).
- `kernel/src/cap/space.rs`: 1 narrowing (row 13) — cap-graph machinery, flagged above.
- `kernel/tests/r01a-host/src/r_rev_door_8.rs`: re-aimed — the "domain cspace cap still minted ALL" gloss is now "minted WRITE"; the pin now asserts **zero** `CapRights::ALL.0` remain in `init/src/loader.rs`.
- `kernel/tests/r01a-host/src/r_mm_audit1.rs`, `r_wave_a_c6.rs`, `lib.rs` `expected_count("init/src/loader.rs")`: census cells re-derived at merged truth (4,043 → 4,062; init/src total 5,938 → 5,957). `kernel/src` total unchanged (net-zero comment edit at the MSI mint).
- No ABI/wire change — all edits are mint-time rights masks on delivered edges.

## Pins

`r_least_privilege.rs` binds: the 13 narrowed rights literals at their sites (loader windows keyed on the inject-failure prints + slot constants; pm_loader window; the MSI singleton mint), the zero-`CapRights::ALL.0` census for `init/src/loader.rs`, the bootcheck/`cap_transfer`/root-cspace residuals' continued presence and justification, and the doc's existence.
