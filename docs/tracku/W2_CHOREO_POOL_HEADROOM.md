# W2-CHOREO-POOL-HEADROOM — the must-succeed choreo gets its own untyped pool

Lane: `feat/w2-choreo-pool-headroom`, wave 2, base `wave1/integration` @ a6ddd2b5.

## The problem (verbatim from the wave-1 evidence)

Lane `feat/w1-dma-unmap-tcg` (PR #23) ran the ptvblk TCG fixture
(`tools/run-r38-2-tcg.sh --init-features ptvblk --intremap 1 --smp 1 --repeat 3`)
and recorded, in all three committed iterations
(`kernel/logs/tcg-dma-unmap/r38-2-pttcg.r{1,2,3}.log`):

```
[CAP] retype_into_slot: untyped failure source=1 dest_slot=499 requested_type=Notification size_bits=6 count=1 base=0xc800000 watermark=4194304 size=4194304 free=0 error=insufficient memory in Untyped region
[init-choreo] FATAL: doorbell retype failed - pending choreo program undelivered; sync-parked drivers wedge
```

plus the earlier spawn-side casualty on the same pool (the bootcheck
domain's own TCB — dest_slot=945):

```
[CAP] retype_into_slot: untyped failure source=1 dest_slot=945 requested_type=Tcb size_bits=11 count=1 base=0xc800000 watermark=4194304 size=4194304 free=0 error=insufficient memory in Untyped region
```

and the runner sidecar's missing-marker enumeration —
`iter{1,2,3}_marker_chains=broken` with every post-leg choreo marker
(`[init-pt] choreo thread started`, `[init-pt] choreo up`,
`[init-pt] anchor revoked`, `[init-pt] re-claim gen=`,
`[init-pt] choreography complete`, `[vmm_smoke] pt leg complete`,
`[vmm_smoke] pt gen2 caps live gen=`, `[vmm_smoke] pt vblk attach`,
`[vmm_smoke] pt fault domain`, `[vmm_smoke] pt fault attach`,
`[vmm_smoke] pt vblk gen1 handle dead`) absent.

`CHOREO_DOORBELL_SLOT` was introduced at slot 498 by `ce06c7ec` and
moved 498→499 by `d85ef415` (M-498-1, the dual-claim repair — the
docstring names BOTH commits per the w1 review pin
F-W1-DMA_UNMAP_TCG-1).

## Root cause

- `BOOTSTRAP_UNTYPED_ORDER == 10` (`kernel/src/cap/space.rs`) — the
  one bootstrap untyped pool is 4 MiB, and `PMM MAX_ORDER == 11` makes
  order-10 the largest single buddy allocation the model hands out at
  boot. The pool signature in the wedge (`base=0xc800000
  watermark=4194304 size=4194304 free=0`, `source=1`) is exactly this
  pool fully carved.
- Every driver domain's `grant_untyped` mint is a **shared-watermark**
  mint of that one pool at the child's cnode slot 1 — in-domain
  `SYS_RETYPE`s of child slot 1 draw the same 4 MiB watermark as init's
  own spawn-machinery retypes.
- The ptvblk fixture's `vmm_smoke` domain performs ~916 in-domain
  4 KiB frame retypes (~3.7 MiB) for its claim windows before
  bootcheck is spawned. That drains the shared pool to `free=0`.
- Wave-a-c4 then added two **must-succeed** consumers of the same
  pool — the bootcheck domain spawn itself (TCB@945, radix-12
  CNode@944, stage frames, sync pair) and the post-leg choreo doorbell
  (`Notification` @ slot 499) — with no headroom. Both die on
  `free=0`; the choreo program is never delivered.

### Three more defects the same wedge hid

The bootcheck-doorbell choreo path (`ce06c7ec`) had never once run to
completion in-tree — each defect below sat unreachable behind the one
before it, and all four needed repair for the leg to complete:

2. **`cap_present` is one-shot** (`bootcheck/src/main.rs`): the probe
   copies the probed cap into `BOOTCHECK_PROBE_SCRATCH_SLOT` and never
   revoked the scratch. The READY gate's successful probe bricks slot
   47, so the doorbell probe (`cap_present(50)`) dies on the occupied
   destination (`SYS_CNODE_COPY: destination slot already occupied`)
   and bootcheck reads `no doorbell cap - no program pending` even
   though the copy landed. Unreachable while bootcheck never spawned.
3. **Authority anchors are non-delegable** (`kernel/src/cap/space.rs`,
   R0.8 §6 — COPY/MINT/MOVE all refused since `8d6e1b68`
   audit/cnode-gates): the sweep's `cnode_move` of each spec's claim
   anchors — `init → bootcheck`, so the choreo's revoke kills the
   claim inside bootcheck's tree — can never execute for `Authority`
   caps. No custody move can ever carry a claim anchor across the
   boundary.
4. **SYS_DEVICE_CLAIM is the SystemManager verb** (`kernel/src/cap/space.rs`,
   R0.8 §2.4 — the gate text is ABI-FREEZE row 70): the door's caller
   gate refuses every root profile but SystemManager, and bootcheck's
   root is bound `Minimal` (`register_root_profile` is kernel-internal
   — no syscall door exists to elevate it). With the legs moved
   bootcheck-side by `ce06c7ec`, every choreo `device_claim` returns
   `SYS_ERR_CLAIM_INVALID` (`u64::MAX-15`) — re-claim is
   architecturally impossible inside a domain root. The ratified
   contract says the claim is init's provisioning verb *by* System
   Manager *for* a domain: the bootcheck-side move placed all three
   legs where the contract can never admit them.

### Why the rejected shapes are rejected

- **Grow the pool to order-11 (8 MiB):** `MAX_ORDER = 11` is the buddy
  ceiling only because the model refuses to rely on a larger
  contiguous carve; growing the bootstrap pool contradicts the
  recorded design note ("without requiring a PMM block larger than
  the current 4 MiB buddy maximum") and stays flood-fragile — a bigger
  shared pool is still a shared pool, the next fixture's flood just
  gets a bigger budget to drain.
- **A second bootstrap untyped slot:** new root-slot ABI — a §8
  amendment + manifest rebake for what is purely an internal budget
  question. Unnecessary (see fix).
- **Divert an AGENT_MEM untyped slot:** `AGENT_MEM_POOL_BYTES = 96 MiB`
  is the assistant's declared grant budget; `mem_grant_in_band`
  validates declared ≤ pool — diverting a slot breaks the declared
  grant accounting.

## The fix — split the choreo domain's retype budget onto the reserved pool

`slot_layout.rs` already reserves `BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT =
23` as a dedicated RAM untyped for exactly this class of split — its
contract comment says the reserve keeps the bootstrap pool available
for must-succeed paths **without requiring a PMM block larger than the
current 4 MiB buddy maximum**. The choreo domain is precisely the
must-succeed consumer.

- `init/src/loader.rs`: `DriverDomainSpec` gains
  `pub untyped_source: u64` — the init-root untyped cap every
  untyped-backed retype of that domain's spawn draws from. The
  bootcheck spec declares `untyped_source: CPTR_FRAME_UNTYPED`; the
  other nine `DRIVER_DOMAINS` specs keep `CPTR_BOOTSTRAP_UNTYPED`
  (identical posture — the field documents a routing, it changes
  nothing for them).
- `init/src/runtime.rs`: `retype_{tcb,cnode,endpoint,notification}_from`
  and `retype_frame_4k_from_into` gain a `source_cptr` parameter; the
  existing names become `CPTR_BOOTSTRAP_UNTYPED` wrappers so every
  legacy call site is byte-identical.
- `spawn_driver_domain` routes its whole untyped-backed budget through
  `spec.untyped_source`: domain TCB, radix-12 root CNode, all staged
  ELF/stack/DDENV frames, the sync notification pair, the aux TCB, the
  service endpoint/TCB/notifications, and — critically — the slot-1
  `grant_untyped` mint, so the domain's *in-domain* retypes draw the
  same declared pool as its spawn.
- `init/src/pm_delegation.rs`: `PM_DOMAIN_SPEC` declares
  `CPTR_BOOTSTRAP_UNTYPED` (unchanged posture).
- `init/src/main.rs`: `provision_bootcheck_authority` passes
  `spec.untyped_source` into `deliver_bootcheck_choreo`, whose doorbell
  retype is now `retype_notification_from(untyped_source,
  CHOREO_DOORBELL_SLOT)` — the doorbell joins the choreo domain's own
  budget.

Result: the bootcheck domain's complete untyped-backed budget (~110 KiB
of spawn machinery + its in-domain legs + the 64-byte doorbell) rides
the reserved 4 MiB pool whose only other consumer is nothing. The
shared bootstrap pool's watermark can drain to `free=0` under any
fixture flood and the choreo still runs — `free > 0` at the doorbell
retype site is now structurally guaranteed, not budgeted. The FATAL
arms stay armed: a genuinely exhausted reserve would still read loud.

The three downstream repairs keep the ratified contract intact —
nothing gate-facing moves:

- `cap_present` revokes the scratch after a landed probe — the slot is
  a probe scratch again, not a one-shot latch.
- Anchor custody stays init-side (the §6 non-delegable move is
  removed from the sweep — it could only fail).
- **The custody door — a SystemManager proxy with scoped verbs**:
  `deliver_bootcheck_choreo` mints a WRITE-only endpoint into
  bootcheck at slot 52 (the registry pair's same-in-both-roots
  literal convention) and spawns `choreo_rpc_thread` init-side, which
  RECVs on the same literal. Bootcheck's legs keep their verbatim
  call sites through same-named shims — `device_claim(...)` becomes a
  SYS_CALL carrying `CHOREO_RPC_OP_CLAIM` plus the five door args in
  extra words, and `cnode_revoke` routes anchor slots through
  `CHOREO_RPC_OP_REVOKE` while the drain band (SVC/PT drain slots,
  pending_reclaim trips on any revoke door) stays a plain local
  `SYS_CNODE_REVOKE`. Init executes both verbs under its
  SystemManager root, where the same literal slots resolve to the
  same caps, and replies the raw door result so the caller's Ok/Err
  mapping is unchanged. The door delegates a gated §2.4 authority to
  a Minimal-profile caller, so the server scopes each verb to
  declared DRIVER_DOMAINS territory before dispatch (corr fix F-1):
  `OP_REVOKE` admits only anchor-band slots
  (`spec.anchor_base..+2*requests.len()`, the machinery set refused
  first — cptr 1, the door's own endpoint/TCB, the doorbell, and
  each spec's cnode/tcb) and `OP_CLAIM` admits only declared
  `(namespace, record_id, base_slot, access)` request tuples into
  the declaring spec's own `cnode_slot`; both verbs are length-gated
  (F-2) and refused verbs reply `u64::MAX`. R0_14 §7 records the
  door's delegation semantics — §2.4 is preserved in scope, not just
  in letter.

No ABI drift: `shared/src/slot_layout.rs` and
`shared/src/syscall_abi.rs` untouched; slot 23's reservation predates
the fix, slot 52 is a per-root literal (not ABI), and SYS_CALL /
SYS_REPLY_RECV are existing doors. No §8 amendment needed.

## Evidence — same fixture, before / after

Runner: `tools/run-r38-2-tcg.sh --run-root kernel/logs/tcg-dma-unmap-w2
--init-features ptvblk --intremap 1 --smp 1 --repeat 3 --timeout 300`
(QEMU-TCG, q35, intel-iommu intremap=on, OVMF) — the identical shape
the wedge was recorded on.

### Before (committed, `kernel/logs/tcg-dma-unmap/`)

```
[CAP] retype_into_slot: untyped failure source=1 dest_slot=945 requested_type=Tcb size_bits=11 count=1 base=0xc800000 watermark=4194304 size=4194304 free=0 error=insufficient memory in Untyped region
[CAP] retype_into_slot: untyped failure source=1 dest_slot=499 requested_type=Notification size_bits=6 count=1 base=0xc800000 watermark=4194304 size=4194304 free=0 error=insufficient memory in Untyped region
[init-choreo] FATAL: doorbell retype failed - pending choreo program undelivered; sync-parked drivers wedge
iter1_marker_chains=broken
iter1_INITPT_marker_missing=[init-pt] choreo up
iter1_INITPT_marker_missing=[init-pt] anchor revoked
iter1_INITPT_marker_missing=[init-pt] re-claim gen=
```

### After (committed, `kernel/logs/tcg-dma-unmap-w2/`)

`r38-2-pttcg.r1.log` (iterations 2 and 3 carry the identical chain —
marker drift is the serial interleave's only permitted variance):

```
[init-pt] choreo thread started
[init-pt] choreo up
[init-pt] anchor revoked
[init-pt] vblk anchor revoked
[init-pt] re-claim gen=4
[init-pt] vblk re-claim gen=5
[vmm_smoke] pt gen2 caps live gen=4 STATUS=0x80283
[vmm_smoke] pt vblk attach=Ok
[vmm_smoke] pt fault domain cptr=127
[vmm_smoke] pt leg complete
[init-pt] choreography complete
```

Runner verdicts, all three iterations (the first `present_in_order`
serial this fixture has produced in-tree — the wedge's `broken` rows
are gone, and the runner's own latent VBLK construction bug is
repaired, see below):

```
iter1_marker_chains=present_in_order
iter2_marker_chains=present_in_order
iter3_marker_chains=present_in_order
```

And the verbatim sidecar rows the same chain produced:

```
iter1_attach_verbatim=[vmm_smoke] pt vblk attach=Ok
iter1_attach_verbatim=[vmm_smoke] pt vblk detach=Ok
iter1_claim_denied_verbatim=500:[loader] device claim failed reason=DEVICE_CLAIMED; spawn denied
```

The mid-flight diagnostic that found defect 4, for the record (the
pin's err-band check confirms it can never print again once the RPC
door serves the verbs):

```
[init-pt] re-claim FAILED
[init-pt] re-claim err=18446744073709551600   # SYS_ERR_CLAIM_INVALID = the §2.4 SystemManager gate
```

## Files

- `init/src/loader.rs` — `DriverDomainSpec.untyped_source` + routed
  retypes + `deliver_bootcheck_choreo(child_root_slot, untyped_source)`
- `init/src/runtime.rs` — `retype_*_from` source-parameterized variants
- `init/src/main.rs` — provision leg passes `spec.untyped_source`
- `init/src/pm_delegation.rs` — `PM_DOMAIN_SPEC.untyped_source` decl
- `kernel/tests/r01a-host/src/r_w2_choreo_pool_headroom.rs` — pins
  (wedge verbatim, reserve-pool invariant, FATAL survival, ordered
  post-fix markers, bookkeeping)
- `kernel/logs/tcg-dma-unmap-w2/` — post-fix serial + runner sidecar
- `kernel/logs/solo-integration/w2-choreo-pool-headroom.cmd.txt` — lane
  sidecar
