# REV-DOOR-8-R1 — hostile review of corr/door-8-r1

Date: 2026-09-27. Branch `rev/door-8-r1-1` off
`hoplite/parion-f1e092d0` tip `1580fe7c` (the reviewed work is merged:
`door-8-r1` commit `8ace55d8`, merge `1580fe7c`; under-review delta is
the corrective commit itself — `init/src/loader.rs` step-7.5 sync
mints `CapRights::ALL`→`CapRights::RW` plus the DOOR-8.md /
REV-DOOR-8.md dispositions, the r_slot_498 census amendment, the
r_rev_door_8 re-aim, and the grant-store free-run comment fix).
Review lane — read-only on production files: findings filed, no code
fixed (pin module + this report + ledger row + sidecar only). Commit
style `door-8-r1-rev-1: ×N`; pins module `r_rev_door_8_r1`
(`kernel/tests/r01a-host/src/r_rev_door_8_r1.rs`).

Under review: the corrective's claim that (a) `R|W` is sufficient for
every consumer of every sync cap on all three holders (init, domain,
bootcheck — six i2d+d2i pairs plus the choreo doorbell), (b) dropping
GRANT actually closes the export door (IPC deposit AND intra-cspace
re-mint, plus every other ferry surface), (c) no legitimate
lifecycle path (svc revoke, pt re-claim, spawn_unwind, teardown)
needed a right that was dropped, and (d) the doc rewrites (per-profile
census, dormancy folds, dispositions) match the code.

Verdict: **SOUND — `0c/0M/0m/2n`**. Every load-bearing claim
reproduces at mechanism level from kernel source, not from the pins:
the domain's complete verb set on its sync mints is
wait(READ)/signal(WRITE)/IRQ-bind(WRITE)/self-revoke(ungated) — all
reachable under `R|W`; both delegation doors (CNode mint/copy source
resolution, both legs of IPC cap deposit) gate GRANT on the *resident*
cap, so an `R|W` sync cap cannot leave the domain's cspace by any
kernel verb; and every teardown/re-claim path operates on init-side or
bootcheck-side caps that retain full rights. Two note-level findings —
both doc-precision, neither corrective-caused, neither blocking.

## Verified claims

- **R|W sufficiency — VERIFIED, exhaustive consumer census.**
  Kernel-side, the complete set of right-gates on `Notification` caps
  is three typed lookups in `kernel/src/syscall/mod.rs` —
  `SYS_SIGNAL` (WRITE, :2432), `SYS_WAIT` (READ, :2480),
  `SYS_INTERRUPT_BIND` (WRITE on RSI, :3265) — plus the
  `interrupt_msi_bind` arm's WRITE check on the notification
  (`kernel/src/cap/space.rs`, "MSI bind notification is not a writable
  Notification cap"). No `has_right` on a Notification ever consults
  GRANT/REVOKE/EXECUTE: the REVOKE gates live on Frame cross-CSpace
  mapping and Frame IPC transfer (:6285, :6482, :7416), EXECUTE on
  the TCB/ELF launch path, GRANT on delegation and Vm derive. Every
  domain-side use of the minted pair was enumerated from source:
  tcg waits `I2D_NOTIF_SLOT` 41 / signals `D2I_NOTIF_SLOT` 42 (its IRQ
  leg binds `IRQ_NOTIF_SLOT` 40 — the driver's *own retype*, not the
  sync pair); vblk waits `SVC_I2D_SLOT` 71 / signals `SVC_D2I_SLOT`
  72 (IRQ leg on `DOMAIN_SERVICE_IRQ_NOTIF_SLOT` — a service-band
  mint); vmm waits `PT_I2D_SLOT` 112 / signals `PT_D2I_SLOT` 113 and
  binds MSI (`PT_MSI_BADGE_E1000/VBLK/GPU/KBD/TBL`) and IOAPIC
  (`PT_IRQ_BADGE`) onto 112 — WRITE suffices. `SYS_CNODE_REVOKE` on a
  slot in the caller's own root gates nothing on the target cap's
  rights (`revoke_cap_in_slot` checks slot-occupied + live CDT edge
  only), so even a domain tearing down its own pair is unimpeded. No
  call site in tcg/vblk/vmm copies, mints, moves, or IPC-deposits a
  sync cap (grep-complete; the only `cnode_copy` in `pt_leg.rs`
  carries Frame caps).

- **Deposit-blocking — VERIFIED, every ferry surface enumerated.**
  The mint door: `resolve_source_grantable` requires GRANT on the
  *source* (`kernel/src/cap/space.rs:2455`, "source capability missing
  GRANT right"), and `Capability::mint` has its own GRANT precondition
  plus `rights.mask(new_rights)` — mints cannot widen rights. The IPC
  door is double-gated on the resident cap: `resolve_ipc_send_caps`
  (:1795, "capability missing GRANT right for IPC transfer") at send
  resolution and `deposit_ipc_caps_leg` (:7406, "IPC capability
  missing GRANT right") inside the pre-commit validation loop — both
  legs (Send and Reply) funnel through it. The remaining surfaces were
  each checked: `SYS_CNODE_MOVE` does *not* consult GRANT on the
  source, but its destination cnode is resolved only within the
  caller's own root (`resolve_dest_cnode(root_cnode_id, …)`) and
  `delegation_binding_gate` pins bound caps to their OwningRoot —
  moving an `R|W` sync cap inside the domain's own cspace changes no
  holder, and no driver domain holds a WRITE-bearing cap naming a
  foreign cnode (the sweep copies go init→bootcheck only; depositing
  the domain's own root-cnode cap hands the receiver an *insert-only*
  handle — sources always resolve in the caller's root, so nothing can
  be pulled out). Registry `OP_REGISTER` deposits ride the same
  send-caps path (GRANT-gated before the registry sees them). pm's
  spawn packs are pm-authored — no caller-supplied cptrs — and
  `pm/src/pm_loader.rs:288` refuses `spec.sync.is_some()` outright.
  `send_words_with_caps` carries test endpoints only (the shmem
  gauntlet uses `CPTR_SHMEM_NOTIF_*`, not sync slots). Step-7.5's own
  mint is unaffected: its sources are init's retype originals, which
  carry full rights (`created_cap_rights` inherits R|W|GRANT from the
  untyped authority and always adds family REVOKE), and the
  destination is the child cnode cap (ALL).

- **Lifecycle/teardown — VERIFIED unbroken.** `spawn_unwind` revokes
  the *init-side* originals (`init_i2d_slot`/`init_d2i_slot`) — own-root
  slots, no right gate — and revoking the child root cnode cap
  CDT-cascades the whole child cspace (sync mints die with it,
  irrespective of their rights stamp). The bootcheck sweep
  (`deliver_bootcheck_choreo`) `cnode_copy`s init's originals —
  GRANT present, copies carry the source rights verbatim (full) — and
  `cnode_move`s the claim anchors; bootcheck's choreo threads then
  wait d2i / signal i2d / revoke anchors and drain cells on
  bootcheck-root caps only. The vblk svc revoke + re-claim and the pt
  re-claim arms mint *new* claim anchors via `device_claim` (caller =
  bootcheck) — they never touch the domain's sync mints. Domain-exit
  teardown is kernel-side (cspace destruction), not rights-gated.

- **Doc rewrites — VERIFIED.** The per-profile census is exact:
  `start_domain_choreo` under `blk-conf-profile` prints the
  suppression and returns *before* `CHOREO_PENDING.fetch_or`, so the
  svc pair is minted-but-unswept at 2 caps while an armed pair is 3;
  the doorbell retype sits behind the `mask == 0` early return, so 2
  when pending / 0 when not. `CHOREO_DOORBELL_SLOT` is 499, copied
  499→50, rung once. The n-DOOR-8-2 dormancy claim reproduces: the
  store index is `parked >> 12` (minted *objects*), hugepage minting
  keeps the 96 MiB grant at ~48 objects, and `GRANT_MAX_PAGES`'s
  honest all-4 KiB worst case is the only reach — at which point
  `retype_cnode_into(892..896)` hits console's occupied service tail
  (892..897 + aux 898 + anchor 899) and fails closed. The `vgen2`
  dormancy claim matches `choreo.rs` (printed, deliberately not packed
  — the field map leaves no free band below the badges). The
  Re-aims are exact: `init/src/loader.rs` = 4,043 lines, `init/src`
  total = 5,742 (both re-measured), the r_slot_498 pt-row claim that
  496/497 are bootcheck-root-only is right (`BOOTCHECK_PT_CHOREO_TCB_SLOT`/
  `BOOTCHECK_PT_DRAIN_SLOT`), and no `||`-admission disjuncts were
  added (census held at 17).

## Findings

- **n-RDR1-1 (n) — census row conflates roots for the vblk re-claim
  anchor.** The corrective amended `r_slot_498.rs`'s init-root census
  to `(416, 418, "vblk anchor 416 + re-claim 417")`, but the re-claim
  anchor is minted into **bootcheck's** root, never init's:
  `device_claim` installs the anchor at `caller_root`
  (`insert_cap_slot(caller_root.object_ref, anchor_slot, …)`), and the
  re-claim is issued by bootcheck's choreo thread. This is the same
  imprecision class the lane itself fixed for the pt row (496 marked
  "bootcheck-root-only, init-root free") — applied in the opposite
  direction here. Harmless: over-inclusion in an occupied-band census
  can only false-fail the 499-collision check, never admit one, and
  N-498R-2 explicitly asked for 417 to be recorded. Label should name
  the root (like its pt twin), or the row should carry a
  bootcheck-root footnote.

- **n-RDR1-2 (n) — "armed ⟹ swept" glosses the copy-failure middle
  state.** DOOR-8.md defines an armed pair as "one whose `choreo_arm`
  bit reached `CHOREO_PENDING` and so was swept into bootcheck's root —
  has exactly three capabilities". A recorded arm whose
  `cnode_copy` arm fails takes the loud "bundle copy failed" `continue`
  path and leaves the pair armed-but-unswept at 2 caps. The census is
  correct for every non-degenerate run (the failure path is loud), but
  "and so was swept" reads sweep success into the definition. Worth a
  half-sentence qualifier; not a mechanism gap.

## Residual notes (not findings)

- The narrowing is scoped exactly to the door-8 census: each domain's
  service-band notification triple (`req/rsp/irq_notif`, minted ALL)
  and tcg's self-retyped IRQ notification (slot 40) remain exportable
  by their holder domain. Those objects were never in the sync census
  (no third holder, no choreography contract), so the asymmetry is
  consistent — but "the domain arm can no longer change the holder
  set" holds for the sync pair specifically, not for domain
  notifications generally.
- The documented residual stands verified: init's retype originals and
  bootcheck's sweep copies retain full rights (`copy_cap_to_cnode_slot`
  mints `source_cap.rights` verbatim), and no code in either delegates
  them onward — the export surface that was real (the untrusted domain
  arm) is the one closed.
- Intra-census misuse remains out of scope by construction: the domain
  could still `SYS_SIGNAL` its own i2d (WRITE covers it) and latch
  protocol bits early — the doc already scopes the bound as
  cap-graph-only (`seen |= got` OR-accumulate).

## Pins

`kernel/tests/r01a-host/src/r_rev_door_8_r1.rs` — binds: the step-7.5
RW mints and the zero-ALL window; the complete Notification right-gate
census (three syscall lookups + the MSI arm); the GRANT gates on both
delegation doors; the domain-side consumer census (no copy/mint/move/
deposit of sync slots in any domain source); the sweep/anchor-move
shape (init-side sources only); the pm sync refusal; both nit truths
(re-claim anchor lands at caller_root; bundle-copy failure leaves the
armed pair at 2); and the deliverables/successor_admits bookkeeping.
