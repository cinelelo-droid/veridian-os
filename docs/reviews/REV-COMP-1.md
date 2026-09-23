# REV-COMP-1 — review of a-comp-corr (audit-comp-1 corrective)

Lane: **comp-rev-1** — adversarial + fidelity review of merged
**a-comp-corr** (`corr/comp-1`, corrective `9989ae52`, merge
`b5c7f24e`, reviewed at merge HEAD `de89c91e`) against
`docs/audits/AUDIT-REPORT-COMP-1.md`. Review lane: findings are
reported, never fixed — the only edits are this lane's own
`r_comp_rev1` pins, this report, one `## U-ledger` row, and the
sidecar. Branch `review/comp-1`; base `hoplite/parion-f1e092d0` @
`de89c91e`.

Verdict: **REVISE** — 0 critical / 0 major / 1 minor / 2 notes
(compact `0c/0M/1m/2n`).

## Census: the `spawn_component` failure legs (the F-COMP-1-1 discharge)

Every post-first-commit failure leg in `spawn_component`
(`consumer.rs:498-642`), in program order, and what each unwinds:

| leg | site | unwind call | residue check |
|-----|------|-------------|----------------|
| `create_minimal_root_cspace` Err | `:528-535` | `unwind_spawn(vspace, 0, None, &[])` — untracked vspace → phys-only destroy | vspace PML4 + tables freed; cspace never existed; no record armed ✓ |
| `register_vspace_record` None | `:550-560` | `unwind_spawn(vspace, 0, Some(root_cap.object_handle()), &[])` — still-untracked root (both None arms are refuse-BEFORE-arm) → gen-0 destroy | cspace destroyed; vspace destroyed untracked + fresh tombstone minted ✓ |
| PMM stack-alloc shortfall | `:583-593` | `unwind_spawn(vspace, vspace_generation, Some(root_cap.object_handle()), &stack_frames[..frames_allocated])` | allocated-but-unmapped prefix freed direct (unreachable by the walk — correct); record retired → walk frees PML4/tables; cspace destroyed ✓ |
| `map_page` Err | `:611-622` | `unwind_spawn(vspace, vspace_generation, Some(root_cap.object_handle()), &stack_frames[frames_mapped..])` | mapped prefix dies inside the walk (stack frames are not `cap_owns_phys` — the bootstrap untyped covers only its own PMM block); unmapped tail freed direct; no PTE survives an Err map (census of `map_page` Err legs — every one leaves the leaf unwritten) ✓ |
| `load_elf` None | `:629-634` | `unwind_spawn(vspace, vspace_generation, Some(root_cap.object_handle()), &[])` | every ELF-frame written before a None leg is a mapped leaf → dies in the walk; the three None legs (:249/:281/:301) all precede any exposure ✓ |

`unwind_spawn` itself (`:498-505`): `for frame in unmapped_stack_frames
{ PMM.lock().free(*frame, 0) }` → `destroy_vspace(vspace,
vspace_generation)` → `if let Some(root) { destroy_cspace_handle(root) }`
— strict reverse-acquisition, all three arms `let _ =` so the unwind can
never mask the in-flight Err. `create_user_thread` (`sched :1691-1740`)
is infallible except for `expect` — a kernel halt, where teardown is
moot; no `?`/`return` survives between the last arm and the
`BootedComponent` commit.

Census count: `unwind_spawn(` occurs exactly 6× in consumer.rs — one
definition + five legs. **Complete.**

## Census: every `attachment_*` write site in the broker

| site | `attachment_issued` | `attachment_domain` | `attachment_epoch` |
|------|---------------------|---------------------|--------------------|
| init `:55-57` | `[false; 512]` | `[None; 512]` | `[1; 512]` |
| `provision_device` save `:131-132` | `previous_issued` saved | `previous_domain` saved | — **not saved** |
| `provision_device` dissolve `:143-144` | `false` | `None` | — **not bumped** |
| `provision_device` rollback `:152-153` | `previous_issued` | `previous_domain` | — **not restored** |
| `issue_dma_attachment` `:306-307` | `true` | `Some(presented)` | read into token `:294` |
| `clear_dma_attachment` `:331-333` | `false` | `None` | `+1` |
| `revoke_device` `:561-565` | `false` | `None` | `+1` |
| `release_provisioned` `:606-611` | `false` | `None` | `checked_add(1)` |

Pair split healed — six `attachment_issued[index] =` writes pair with
six `attachment_domain[index] =` writes one-for-one (issue sets both,
every exit clears both, rollback restores both). The residual is the
fourth retirement door: `provision_device` dissolves the binding without
retiring the epoch — **F-COMP-REV-1-1**.

## Generation re-derivation (the bonus fix)

Caller rollback `:818-822`: `delete_thread(thread_idx)` →
`destroy_cspace_handle(cspace_root)` → `destroy_vspace(vspace_phys,
vspace_generation_of(vspace_phys))`. `vspace_generation_of` (`vmm.rs
:1378`) reads the live record's generation under the registry lock;
returns 0 only when no record exists — the untracked posture, where a
gen-0 phys-only destroy is correct. Mis-derivation on a re-issued phys
(the mem-r1-corr class) is unreachable: a phys can carry a live record
only while it is a registered PML4, and PMM cannot re-issue an allocated
frame — between the record's arm and this destroy the phys cannot pass
through free→alloc→register. The tombstone gate (`note_vspace_destroyed`
minted strictly before the walk, `:1628-1638` vs `for pml4_i in 0..256`
`:1653`) additionally pins birth≥tombstone on any later registration.
`register_vspace_record`'s early `Some(existing_gen)` arm (`vmm.rs:1446`)
is ambiguous — "armed now" vs "already armed" — and would tear down a
foreign live vspace if it ever fired on a fresh phys; unreachable for
the same allocation argument. Named, not filed.

## Unwind-primitive refusals (can `let _ =` swallow a live leg?)

| door | refusal modes | reachable from spawn legs? |
|------|---------------|-----------------------------|
| `PMM.lock().free` | double-free / out-of-range — refuses internally | no: frames are allocated to this spawn and never freed twice (mapped prefix excluded from the slice) |
| `destroy_vspace` | incarnation gate (gen-0 on live record), tombstone gate, mid-walk Err on a huge leaf | gen-0 legs (1-2) are only taken while no record exists — the gate is satisfied; armed legs pass the armed generation; huge leaves: `map_page`/`load_elf` never create a 2 MiB leaf in-tree |
| `destroy_cspace_handle` | invalid handle | no: handle is the just-created `root_cap` |
| `delete_thread` (caller loop) | not-found / mid-switch-out / inside-vCPU | no: the thread was created moments ago in the synchronous boot loop and has never been scheduled |

The `let _ =` arms are dead-defensive for every reachable caller profile
— the refusal modes are all structural impossibilities here. Acceptable,
with the caveat that a `destroy_vspace` mid-walk Err leaks the un-walked
tail by design (deferred-recovery bookkeeping `:1621-1624` records the
incompleteness — the A1/A2 posture).

## Evasion hunt (the corrective's own diff, grep census)

| class | result |
|-------|--------|
| `let _ =` on unwind results | 3 sites — all sanctioned doors (table above), none silently droppable today |
| error legs returning `Ok` | none — every arm returns `Err(ManifestError)` |
| `#[allow]` | only the pre-existing `RIGHTS_GRANT` `dead_code` (`:67`) — unrelated to the unwind |
| unchecked generation arithmetic | none — `generations[index].checked_add` at provision `:134`, `attachment_epoch.checked_add` at release `:610`; `attachment_epoch + 1` bare adds at `:333/:565` pre-exist the corrective and are bounded by `u64` cycling |
| cfg-gated legs skipping unwind | `spawn_component` is `#[cfg(all(target_os="none", feature="component-manifest"))]` — whole-module gate, no leg-level cfg inside |
| `set.components` rollback overlap | the caller loop runs only on the spawn `Err` arm — an internally-unwound component is never pushed, so no double-teardown; the hole is the push arm itself — **F-COMP-REV-1-3** |
| early-return/`?` bypassing unwind | `set.components.push(booted)` ×2 — **F-COMP-REV-1-3** |

## Recount

Mechanical recount of `kernel/src` on this tree (files / LoC-newlines /
`unsafe fn|{|impl` / `asm!` lines): **248 / 144,096 / 560 / 133** —
exactly the merge-published truth, reproduced in-pin by
`rev1_recount_mechanical` and consistent with `r42_2`/`r42_6`/
`r_mem_rev1`. Hop (xix) arithmetic: `+126` net = consumer `+109` + broker
`+11` + ownership `+6` (`numstat` of `9989ae52`: 132+12+6 insertions,
23+1 deletions); `+0 unsafe`, `+0 asm!` — the touched files are
`forbid(unsafe_code)`. Chain check: baseline 556 → (x)+1 → (xiv)+1 →
(xvi)+2 → (xvii)−1 → (xviii)+1 → (xix)±0 = 560 ✓; asm 132→133 at (xiv)
✓. The three inventory docs and `R0_14_TCB_STATEMENT.md` hop (xix) all
carry the merged 144,096 row — verified.

## TCG evidence

No TCG leg exercises a mid-spawn fault or the claim-then-reprovision
interleave (the audit's named gap, carried). The unwind structure and
the five-leg census are proven at source by `rev1_unwind_*` pins; the
token-distinctness gap is proven by the token-field census (all five
`DeviceAttachmentToken` fields derive from `attachment_epoch` + device
constants, none from `generations[]`). TCG-only evidence, never
hardware.

## Findings

| id | severity | anchors | finding | fix direction |
|----|----------|---------|---------|----------------|
| F-COMP-REV-1-1 | minor | `kernel/src/platform/broker/broker.rs:143-144` (pair dissolved), `:152-153` (rollback restores issued+domain only), `:131-133` (no epoch save), `:333`/`:565`/`:611` (the three bumping doors); contract `kernel/src/platform/broker/authority.rs:239-243` ("a retired token can never compare equal to a re-issued one"); sidecar claim contradicted | **`provision_device` dissolves the attachment without retiring `attachment_epoch` — the one counter that makes retired ≠ re-issued tokens.** `DeviceAttachmentToken`'s five Eq fields are `attachment_id` (pure fn of device), `attachment_gen` (the *domain's* generation), `epoch` (= `attachment_epoch`), `domain` (the presented token), `device_identity` (pure fn). On the ratified `Unprovisioned\|Revoked→Provisioned` of a claim-attached device, re-attaching to the same still-live domain object mints a token byte-identical to the dissolved one — every field equal. The sidecar's stated mechanism — "the re-provision stamp is the `generations[index]` bump" — is real code but never reaches any token field: `generations[]` stamps `DriverSession` provisioning, not the attachment token. The broker field doc (`:26-29`) also undercounts the doors (names two of the now-four clearing doors, and none of the epoch semantics of re-provision). Latent today (no in-tree claim-attached re-provision interleave) — same reachability class as the audit's own note — but it violates a stated per-token invariant on a ratified transition, and the corrective's published record claims the missing mechanism exists. | corrective owner — bump `attachment_epoch[index]` via `checked_add` inside `provision_device` beside the pair clear (and save/restore `previous_epoch` in the rollback), OR refuse `attachment_domain.is_some()`/`attachment_issued[index]` per the audit's alternative; update the two-door field doc to name all clearing doors and the epoch semantics. The ledger claim then becomes true (F-COMP-REV-1-2 lands for free). |
| F-COMP-REV-1-2 | note | `TRACK-U-NATIVE-USERLAND.md` `| a-comp-corr |` row — "advances `attachment_epoch` like the other attachment-clearing doors", "the rollback restores issued + domain + epoch alongside states/generations", "(epoch arithmetic computed before any field commits, so a refusal leaves everything untouched)"; contradicted by `kernel/logs/solo-integration/a-comp-corr.cmd.txt` METHOD ("`attachment_epoch` deliberately NOT bumped on provision … the re-provision stamp is the `generations[index]` bump") | **The published ledger row claims an epoch mechanism the code does not contain** — no `attachment_epoch` arithmetic exists anywhere in `provision_device`, and the lane's own sidecar documents the deliberate omission with a mechanism (`generations[]`) that does not feed the token fields. Same published-prose-drift class as F-BOOT-REV-1-2: the pinned cells verify, the narrative claims an unbuilt machine. | architect/corrective owner — land F-COMP-REV-1-1's bump (the row becomes true) or correct the three clauses to the sidecar's semantics (and then the sidecar's mechanism claim needs correction too — `generations[]` does not stamp attachment tokens). |
| F-COMP-REV-1-3 | note | `kernel/src/component/consumer.rs:704-705` (`consume_and_spawn`: `set.components.push(booted).map_err(..)?` — dead function, no callers), `:796-802` (`consume_collection_and_spawn`: the `if … .is_err() { return Err(ArrayOverflow) }` arm) | **`set.components.push(booted)` failure arms are early-return/`?` legs with zero teardown.** The just-spawned `booted` — live enqueued thread + armed vspace record + cspace + mapped frames — leaks outright, and the collection arm additionally bypasses the `for booted in set.components` rollback loop (which lives only in the spawn `Err` match arm, `:803-824`). Dead code today: `resolved.len() <= MAX_COMPONENTS` is preflighted (`validate_component_count` + the `resolved` HVec's own cap) and `set` starts empty, so push cannot fail; `consume_and_spawn` has no callers at all. But it is precisely the commissioned class — an early-return that bypasses the unwind — and the preflight is the only thing between this arm and a live armed-component leak. | corrective owner — on push failure, teardown `booted` (`delete_thread` → `destroy_cspace_handle` → `destroy_vspace(phys, vspace_generation_of(phys))`) then run the already-spawned rollback; or extract the per-component teardown + rollback into shared helpers so the push legs cannot drift from them. |

## Per-fix verdicts

| audit fix | verdict | evidence |
|-----------|---------|----------|
| F-COMP-1-1 (minor — `spawn_component` had no internal rollback; record armed before the frames it would point at) | **VERIFIED** | `unwind_spawn` (`consumer.rs:498-505`) unwinds in strict reverse-acquisition order — unmapped stack frames → `destroy_vspace` at the armed generation → `destroy_cspace_handle` — all `let _ =`, no `?`/unwrap/expect inside the body (pinned). Five post-commit legs route through it; the census is exhaustive — every `Err` after `create_new_vspace` (`:526`) is one of the five, and `create_user_thread` is infallible-or-panic (kernel halt, unwind moot). Zero-residue: allocated-not-mapped frames freed direct, mapped frames + tables + PML4 die in the destroy walk (stack/ELF frames are not `cap_owns_phys`), the record retires tombstone-first, cspace destroyed. The record-before-frames window is closed the other direction — the record names the PML4 (created at `:526`), not the stack frames. |
| F-COMP-1-1 caller side (audit: rollback covered only already-spawned) | **VERIFIED with F-COMP-REV-1-3** | The `Err(err)` arm (`:803-824`) runs `delete_thread` → `destroy_cspace_handle` → `destroy_vspace(phys, vspace_generation_of(phys))` over `set.components` — the SYS_PROCESS_EXIT ordering for fully-armed components (the internal unwind's order differs correctly: no thread exists yet). The push-failure arms are the residue — F-COMP-REV-1-3. |
| Bonus fix (gen-0 destroy silently refused → `vspace_generation_of`) | **VERIFIED** | `consumer.rs:818-822` re-derives via `vspace_generation_of` (`vmm.rs:1378`); no `destroy_vspace(vspace_phys, 0)` survives. Cannot mis-derive on a re-issued phys — PMM cannot re-issue an allocated frame, and the tombstone gate pins birth≥tombstone at registration. |
| F-COMP-1-2 (note — asymmetric attachment pair) | **VERIFIED with F-COMP-REV-1-1** | Write census: 6 `attachment_issued[index] =` ↔ 6 `attachment_domain[index] =` — provision clears/restores both, issue sets both, the three clear-doors clear both. Residue: the epoch is not retired by provision — F-COMP-REV-1-1; and the ledger overclaims — F-COMP-REV-1-2. |
| F-COMP-1-3 (note — `RIGHTS_ALL` vacuous at sole call site) | **VERIFIED (documented)** | `consumer.rs:292-302` documents the vacuity BY DESIGN (kernel IS the parent at boot; `child & !parent` structurally zero) and names the future DeriveFrom/delegation call site that must thread real parent rights. |
| F-COMP-1-4 (note — undocumented CLAIM_TABLES edge) | **VERIFIED** | `ownership.rs:646-657` names `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` from `Broker::issue_dma_attachment` on the `ClaimTables` leaf. |
| Re-aimed `r_comp_audit1` pins | **VERIFIED equal-or-greater** | 4 defect pins re-aimed in-lane (`Re-aim (a-comp-corr)` markers ×4+); the audit's per-finding test names all present; the re-aimed assertions assert the post-fix anchors (negative→positive re-points), not weakened `any()` checks. |
| Recount cells | **VERIFIED** | 248 / 144,096 / 560 / 133 re-derived in-pin; hop (xix) `+126` = consumer +109 / broker +11 / ownership +6; unsafe chain ends 560, asm 133; doc rows consistent. |
| TCG gap | **VERIFIED (source-provable)** | No spawn-failure TCG leg exists (named by the audit); the five-leg census + unwind order are pinned at source — a 6th arm would trip the `==6` census assert. |

## Residuals carried forward (pre-existing or corrective-adjacent, named)

- `register_vspace_record`'s `Some(existing_gen)` early arm (`vmm.rs:1446`)
  is ambiguous — "armed now" vs "already armed" would tear down a foreign
  live vspace if a fresh phys ever carried a live record. Unreachable by
  PMM allocation semantics. Not filed.
- `destroy_vspace` mid-walk `Err` leaks the un-walked tail by design
  (deferred-recovery comment `:1621-1624`); reachable only via a huge
  leaf, which no in-tree map path creates. Not filed.
- The sidecar's line cites for the first unwind leg drift (`:523` vs
  actual `:534` at the corrective commit's own tree) — cite drift
  inside the sidecar, the other four cites exact. Not filed.
- `consume_and_spawn` (`:685-707`) has no callers — the whole
  single-component path is dead code; its push arm is doubly dead.
  F-COMP-REV-1-3 records the shape.
- `attachment_epoch` doc (`broker.rs:26-29`) names two clearing doors —
  `release_provisioned` also bumps (`:611`); fold into F-COMP-REV-1-1's
  doc fix direction.
- `attachment_epoch` bare `+ 1` adds at `:333/:565` pre-exist the
  corrective (release uses `checked_add`); a `u64` epoch cannot wrap in
  any reachable lifetime. Not filed.

## Evidence record

- Host suite on `review/comp-1` @ `de89c91e` (this commit's full
  content staged):
  `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml` → **3584 passed / 23 failed /
  19 ignored** — the 23 failures are exactly the expected review-lane
  fallout: every predecessor `ledger_row_at_end`/`position_ledger`
  pin whose successor whitelist lacks `| comp-` (23 across
  r_arch_audit1/r_arch_corr/r_arch_r1_corr/r_arch_rev1/r_boot_audit1/
  r_boot_corr/r_boot_rev1/r_cap_r1_corr/r_cap_rev1/r_comp_audit1/
  r_comp_corr/r_mem_corr/r_mem_r1_corr/r_mem_rev1/r_sch_corr/
  r_sch_r1_corr/r_sch_rev1/r_ulib_audit1/r_ulib_corr/r_virt_audit1/
  r_virt_corr/r_virt_r1_corr/r_virt_rev1) — recorded verbatim in the
  sidecar, predecessor files untouched; all 13 `r_comp_rev1` pins
  pass.
- `tools/check-abi-freeze.sh` → PASS.
- Mechanical recount: 248 / 144,096 / 560 / 133 (in-pin re-derive).
- Merge `9989ae52` diff-numstat for hop (xix): consumer +132/−23,
  broker +12/−1, ownership +6/−0 → +126 net.
