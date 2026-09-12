# EXTERNAL RE-REVIEW — PHASE 19 FINAL (post-C2 delta + phase closure)

- Reviewer: external (GLM-5.3), read-only conformance. Not the implementer.
- Branch: `hoplite/parion-f1e092d0`
- Required HEAD: `427c7405` — **confirmed** (`git rev-parse HEAD` =
  `427c7405ae57d591b3e11e6edddd9274bf8bc2d3`; working tree clean before this
  report).
- Delta under review: `6c34c2e7..427c7405` (the post-C2 range), nine commits:
  `6cf7aa2` (C2-H1), `86347b2` (C2-N2), `5b1c63a` (ledger), `2591d49`
  (19.17), `8bb601e` (19.18a), `5a41327` (19.18b), `92edd26` (19.18c),
  `78d4c60` (19.18d), `427c740` (19.18e).
- Prior verdicts in force: HOLD/second-cycle (`7785f0e6` report), then
  **CONFORMANT WITH REQUIRED FOLLOW-UPS** at `6c34c2e7` (C2 report,
  `b029a611`) — C2-H1 and C2-N2 required, C2-N1 accepted as a deferral.

## 1. Executive verdict

# CONFORMANT — PHASE 19 MAY CLOSE

Both required C2 follow-ups landed correctly (C2-H1, C2-N2 — §2). Every
19.17/19.18 item is closed in source, not merely in commit message (§3),
including the three explicitly requested analyses: the token-equality
scheme's two anti-replay claims hold simultaneously (§3.1), the detach
polarity inversion preserves the 19.17 scope (§3.2), and the pi unlink is
atomic against second-lock contention (§3.3). No new blocking defect was
found in the delta (§4 — four non-blocking observations, two of which fold
into the already-accepted C2-N1 deferral class). All gates re-ran green at
`427c7405` (§5).

**Final accepted range: `8713271d..427c7405`.** F-1 through F-12 and
F-14 through F-17 are closed (F-13 was refuted by the audit itself); the
A-19-1..A-19-5 amendments are discharged, with their hardware halves and
recorded deferrals carried as explicit open items (§6). Phase 19 may
close.

## 2. C2 follow-ups

### C2-H1 — vmm.rs LF renormalization — CLOSED

`git ls-files --eol kernel/src/mm/vmm.rs` → `i/lf` (index), and a
byte-level scan of the HEAD blob counts 1190 LF, 0 CRLF. The blob is pure
LF; the `w/crlf` worktree copy is a local `autocrlf` checkout artifact and
does not enter history. The 19.16b diff noise is gone: no other file
touched by the delta carries a CRLF blob (`ls-files --eol` over all 13
delta-touched source files: all `i/lf`).

### C2-N2 — translate before unmap — CLOSED

`unmap_frame_translations` (`kernel/src/cap/space.rs:4980-5069`) now
gates every record on `PageTableManager::translate`:

- `Some(p) if p == phys_base` → the PTE currently maps THIS frame's page —
  the only case in which `unmap_page` runs; `Ok | NotMapped` drops the
  record, `ShootdownFailed` retains the frame (unchanged fail-closed).
- `None` or `Some(other)` → the record no longer describes reality; it is
  dropped **without touching the tables**.

The C2-N2 collateral-unmap sequence (stale record → recycled PML4 phys →
`unmap_page` removing the NEW owner's live translation before the
phys-mismatch check could retain) is closed: the recycled owner's PTE
either maps a different page (record dropped, tables untouched) or maps
this exact frame's page — in which case the translation removed is this
frame's own. The phys-match gate is evaluated before any mutation.

## 3. Per-item closure — 19.17 / 19.18

| Item | Verdict | Evidence |
|---|---|---|
| **F-9** device attachment epoch | **CLOSED** | `attachment_epoch: [u64; 512]` init 1, monotone; bumped by `clear_dma_attachment` (broker.rs, checked_add → `DeviceCapacityExceeded` at MAX), `revoke_device`, and `release_provisioned`; never reset by a new provisioning cycle. A re-issued token embeds the bumped epoch, so it can never byte-equal a retired one. The b1 re-issue test asserts distinct tokens. |
| **F-10** token validation + epoch ownership | **CLOSED** | `DmaDomainObject::new(domain_epoch)` is minted from the registry-slot generation (`alloc_dma_domain` computes `next` before constructing, space.rs:777-801) — the domain epoch is owned by the domain object, not borrowed from the device cycle. `issue_dma_attachment` validates the presented token byte-for-byte against the live `domain.broker_token()` (`presented != domain.broker_token()` → `ResourceGrantMismatch`); the §6.6 elsewhere-guard now lives in the broker (`attachment_issued \|\| attachment_domain.is_some()` → refuse). Detach is `(device, domain, generation)`-scoped: the domain record match is `t.attachment_id() == id && t.domain() == domain_token` (space.rs:2773-2781), and `clear_dma_attachment(device_id, domain_token)` re-checks the recorded binding. Three `unwrap`→`map_err` conversions landed as claimed. |
| **F-11** `Failed` terminal + lifecycle exits | **CLOSED** | `revoke_device` is Bound/Active-only (refused states defuse the bomb and retire the session without a state write); `release_provisioned` is the Provisioned→Unprovisioned exit (used by `bootstrap_devices` on instantiate/bind failure); `retire_session` consumes a Bound session after `activate_*` already set terminal `Failed` — no laundering back to Revoked; `Revoked → Provisioned` is the documented re-provisioning transition (lifecycle.rs + provision_device admit list). `may_be_assigned` still refuses `Failed`. |
| **F-6** SYS_DMA_MAP arg order | **CLOSED** | Dispatcher now decodes RSI=iova, RDX=frame_cptr (syscall/mod.rs:4440-4462), matching the ratified R0.6 §2.6 order `map(domain, iova, frame_cptr, len, perms)`; kernel `abi.rs` and `shared/src/syscall_abi.rs` both document the register map (the shared twin now documents the whole 60–66 block, which also discharges advisory A-18-b). `abi_gates::sys_dma_map_argument_order_is_pinned` is a source gate over the dispatcher text + both twins; abi_gates 5/5. |
| **F-16** detach cfg polarity | **CLOSED** | `dma_domain_detach_device`: the `#[cfg(not(feature = "iommu-program"))]` arm is now the refusal (`UnsupportedBackend`, zero mutation); the bookkeeping mutation (record removal + scoped `clear_dma_attachment`) lives exclusively in the `iommu-program` arm behind the new `dma_detach_repoint_proven` fail-closed stub (`space.rs:526-539`). See §3.2 for the 19.17-scope check. |
| **F-17** IOMMU window validation + graph bound | **CLOSED** | `VtdRegs::map`/`AmdRegs::map`: unaligned firmware base → `IommuError::InvalidAcpiTable` in ALL profiles; the stored base is the masked `page_phys` so `ptr()` can never address outside the mapped window; the VT-d `.expect` OOM → propagated `OutOfMemory`. `graph.rs::representable_slot`: debug_assert → release `assert!` — a u16 truncation can no longer silently alias two NodeIds. |
| **F-12** test honesty (properties 4/5/7/8/9/10) | **CLOSED** | #4 `dma_domain_unmap_requires_exact_range` (four refused shapes + exact-range positive control); #5 overflow rewritten page-aligned so the `checked_add` arm is reached and mutation-sensitive; #7 `dma_pinned_frame_retained_when_domain_survives_destroy` (the F-2 variant B shape into the `has_dma_ref` retain); #8 zero-mutation refusal strengthened (cap snapshots, CDT edge still resolving, PMM free log empty, repeatable refusal); #9 `destroy_cspace_observes_vcpu_vm_dma_gmem_rank_order` (all four types, event-log positions); #10 `dma_domain_map_and_unmap_reject_revoked_domain_cap` through the REAL revoke path. All ran green (§5). |
| **F-14** pi fastpath lock cycle | **CLOSED** | `select_max_effective`'s walk is `try_lock`-only (`THREADS[idx].try_lock()?`): the queue-order walk can no longer block against `do_switch_inner`'s index-ordered pair while the caller holds THREADS[current]+CAP_SPACE. Contention fails the selection; the caller falls back, matching the six neighbouring fastpath sites. Compile+review evidence (feature off by default; the host crate never compiles it — documented honestly in the sidecar). |
| **F-15** unlink atomicity | **CLOSED** | See §3.3. |

### 3.1 The token-equality scheme — do both anti-replay claims hold simultaneously?

**Yes.** The two epochs live on different axes and neither can regress the
other:

- **Domain axis.** `DmaDomainToken = (DmaDomainId, generation)` where the
  id comes from the global monotone `MemoryDomainId` allocator and the
  generation is the domain object's registry-slot generation (bumped on
  every slot reuse, `GEN_RETIRED` at MAX — never reused). `broker_token()`
  is immutable for the object's life. `issue_dma_attachment` accepts a
  token only on byte-equality with the LIVE object's token, so a token
  minted by a dead or recycled domain instance is refused — regardless of
  device state.
- **Device axis.** `attachment_epoch` is per-device, monotone, bumped by
  every retire path (clear / revoke / release_provisioned). The minted
  `DeviceAttachmentToken` embeds `(attachment_id, domain generation,
  attachment_epoch, domain_token, device_identity)` — five fields.
- **Simultaneity.** For a stale DEVICE token to be replayed, the binding
  must be re-armed — which only happens after a retire, which bumped the
  epoch, so the re-issued token differs in `attachment_epoch`. For a
  stale DOMAIN token to be replayed, it must byte-equal the live
  `broker_token()` — a recycled domain's slot generation is strictly
  greater, and a different domain differs in `DmaDomainId` (global
  allocator) even if slot generations coincide. No single field collision
  suffices: equality requires all five, and every recycle channel moves at
  least one of {domain id, domain generation, attachment epoch}.
- **Edge cases checked.** Epoch exhaustion is fail-closed everywhere it
  can be observed (`clear_dma_attachment`/`revoke_device` return
  `DeviceCapacityExceeded`; `release_provisioned` silently no-ops the bump
  — see OBS-1). `provision_device` re-arms `attachment_issued` without
  bumping, but both admitted prior states (`Unprovisioned`, `Revoked`)
  guarantee `attachment_domain == None` (both exits clear it and bump), so
  no stale binding survives a provisioning cycle. The `deliver_dma_domain`
  session token still uses the attachment epoch by design — it is the
  provisioning-cycle grant, a different family from the domain's
  `broker_token`, and cannot satisfy `issue_dma_attachment`'s
  validation.

### 3.2 Detach polarity — 19.17 scope preserved

The inversion preserves the 19.17 semantics exactly, and strengthens them:

- The `(device, domain, generation)` record lookup still runs FIRST (it
  feeds the position `pos` and revalidates the domain's live
  `broker_token`), so the refusal path itself enforces the scope — a
  wrong-domain or stale-epoch detach still cannot get past the lookup.
- The default profile (`not(iommu-program)`) refuses with
  `UnsupportedBackend` and mutates nothing: the record, the frame
  `dma_ref_count`, and the broker's `attachment_issued`/`attachment_domain`
  all survive. This is the fail-closed direction the F-16 audit asked for
  (the old default arm performed the bookkeeping removal with no
  re-point/flush proof).
- The `iommu-program` arm keeps the mutation strictly behind
  `dma_detach_repoint_proven?` (a fail-closed stub), and its
  `clear_dma_attachment(device_id, domain_token)` call is the 19.17-scoped
  clear (binding equality + epoch bump). No path re-arms issuance without
  either the re-point proof or a broker-record mismatch refusal.
- Consistency with reality: `attached_devices` has no production writer
  (A-18-c), so on default builds the refusal is also the only reachable
  behavior — the polarity is closed NOW so that wiring the production
  attach path later cannot reintroduce the fail-open default. That
  sequencing is the right call.

### 3.3 pi unlink atomicity

`unlink_ordered_already_locked` now acquires BOTH neighbour guards
(`prev_guard`, `next_guard`) before the first link write; a failed second
`try_lock` returns `None` with the first guard dropping and zero mutation.
The old corruption sequence (write `prev.next_blocked`, then fail on
`next`'s try_lock → forward chain skips `idx` while `idx` still points
into the queue and head/tail still reference it) is structurally
impossible: every mutation happens only while both guards are held. The
F-14 walk fix and the F-15 unlink fix together close the audit's two
`pi-inheritance-order` findings; both are compile+review-verified (the
feature is off by default and not host-compilable — recorded honestly in
the sidecar).

## 4. New findings in the delta — none blocking

1. **OBS-1 (nit):** `release_provisioned`'s attachment-epoch bump
   (`let _ = checked_add(1)...`) silently no-ops at `u64::MAX`, while
   `clear_dma_attachment`/`revoke_device` return `DeviceCapacityExceeded`
   for the same condition. Harmless direction (epoch stays distinct from
   all earlier tokens), but the three retire paths should agree. Fix in a
   later hygiene pass; not a conformance item.
2. **OBS-2 (folds into the accepted C2-N1 deferral class):** a VSpace
   that fails `CREATED_VSPACES` registration (registry full at 128) is
   live but unregistered; `unmap_frame_translations`' liveness check
   then treats its records as dead-owner and drops them, so a frame
   mapped only into it can be freed under a live PTE. This is the same
   unregistered-but-live-VSpace deferral class the C2 review accepted
   under C2-N1 (there for `delete_thread`'s stack skip); recorded here so
   the carry-over names both concrete paths.
3. **OBS-3 (observation):** `graph.rs::representable_slot` panics in
   release where a typed refusal would be the house style. Acceptable
   fail-closed defensive depth for a by-construction-unreachable
   invariant (documented in the commit); not a conformance item.
4. **OBS-4 (observation):** `select_max_effective` contention now surfaces
   as `pop_send` returning `None` — a spurious, retryable would-block on
   the affected endpoint, identical in shape to the six neighbouring
   try_lock fastpath sites. Feature off by default; matches the ratified
   fastpath contract. No action.

## 5. Gates re-run at `427c7405`

| Gate | Result |
|---|---|
| full `r01a-host` lib (`--test-threads=1`) | **1159 passed; 0 failed; 19 ignored** |
| `r19_*` | **89/89** |
| `r06_iommu_b1` (19.17/19.18 broker surface) | **19/19** |
| `abi_gates` (incl. the new F-6 pin) | **5/5** |
| doctests | **19/19** |
| `cargo check -p veridian-kernel` (default) | clean (warnings only) |
| `--features virtio` | clean |
| `--features bringup-self-tests` | clean |
| `--target x86_64-unknown-none` | clean |
| `--target x86_64-unknown-none --features component-manifest` | clean |

All numbers match the 19.17/19.18 sidecar claims. The host suite ran with
the documented build-std workaround (manifest path from outside the repo
tree).

## 6. Final accepted range, phase closure, and carry-overs

**Accepted range: `8713271d..427c7405`** — the full Phase 19 span: the
19.2–19.9 mechanisms, the C1 corrective cycle (19.10–19.15), the C2
corrective cycle (19.16a–c), the C2 follow-ups, 19.17, and 19.18a–e.

**Phase 19 may close.** Findings state at close:

| Finding | State |
|---|---|
| F-1, F-2, F-3, F-4, F-5 | closed (19.3–19.9 + corrective cycles; verified across the three external reviews) |
| F-6, F-16, F-17, F-12 | closed (19.18a/b/c/d) |
| F-7 | closed (19.6) |
| F-8 | informational, unchanged — the §4.3/§4.5/§4.6 fault chain still has no production caller (`dma_domain_process_fault` is caller-less); stands as a dead-code observation for the future fault-path consumer |
| F-9, F-10, F-11 | closed (19.17) |
| F-13 | refuted/withdrawn (audit's own correction, 2026-09-10) |
| F-14, F-15 | closed (19.18e; compile+review evidence — the feature is off by default and not host-compilable) |
| A-19-1 | closed in software; hardware half carried (G-19-1) |
| A-19-2, A-19-3, A-19-4, A-19-5 | closed |

**Carry-over open items (binding on the next phase):**

- **G-19-1** — the IF=1 non-IRQ reclaim-thread context for the hardware
  quiesce body (DTE re-point / IOTLB flush / bounded poll); must be
  re-adjudicated before any `iommu-program` enablement. The drain shape
  (claim → release → unlocked body → reacquire → revalidate → free) is
  structurally ready for it.
- **G-19-2** — cross-CPU TLB/shootdown wiring for frame unmap (currently
  local `invlpg` + acknowledged local invalidation only).
- **C2-N1** — the unregistered-vs-destroyed VSpace deferral class:
  `delete_thread`'s stack unmap skip and `unmap_frame_translations`'
  dead-owner record drop both defer to VSpace death for a
  live-but-unregistered VSpace (registry full at 128). Accepted deferral;
  distinguish never-registered from record-cleared when a production
  consumer exists.
- **A-18-a** — `issue_dma_attachment` has no production call site (the
  post-IR attach path does not exist); when it lands it must mint through
  the broker before recording `attached_devices`.
- **A-18-b** — **discharged by 19.18a** (the shared ABI twin now pins the
  register map for the whole 60–66 block, incl. attach/detach
  R8=device_cptr); listed for traceability.
- **A-18-c** — `attached_devices` has no production writer (consistent
  with no real-device attach success path); the §6.6 guard and detach
  success path are exercised only by host fixtures.

Host-gated opens of the plan (KVM/multi-AP PI, real `vmlaunch`/`vmrun`,
AMD-Vi hardware evidence, F-15-2/F-15-12 hardware halves) carry unchanged.

Evidence class: host-model + source-gate + cross-target compile
verification. No hardware claims were made or required by this delta.
