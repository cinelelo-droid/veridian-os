# Lane-15 bounds audit — wave 2 (IRQ/notification, WAIT/SIGNAL, CNODE ops, usercopy)

Method: per-verb table; real violations fixed fail-closed; safe paths
documented with the invariant that makes them load-bearing.
Baseline: integration/native-alpha af3594e (contains 6c42f0e fixes).

## Per-verb results

| Verb | Checks | Result |
|------|--------|--------|
| SYS_INTERRUPT_BIND (32) | Interrupt cap type+READ; Notification type+WRITE in caller CSpace; IRQ ∈ ioapic; dup-IRQ refuse; registry cap 16 | **FIXED** — `(object_ref & 0xFFFF) as u8` → `u8::try_from` fail-closed (was safe only under mint-containment; a start >0xFF wrapped onto an unauthorized IRQ) |
| SYS_IRQ_ACK (36) | Interrupt cap type+READ; IRQ ∈ ioapic; unmask | **FIXED** — same `as u8` → `u8::try_from` narrowing |
| SYS_SIGNAL (24) | Notification type+WRITE; `cap_usable` generation-exact inside `with_notification_mut`; bits uninterpreted | safe |
| SYS_WAIT (25) | Notification type+READ; waits on caller's own thread only; eligibility gate before park (Some(0) bounded spurious on refuse) | safe |
| SYS_DMA_DOMAIN_BIND_NOTIFICATION (67) | DmaDomain WRITE; Notification type+WRITE; edge revalidation; stored binding = generation-exact ObjectHandle | safe |
| SYS_CNODE_MINT (21) | rights ⊆ `CapRights::ALL` (unknown bits → reject); `mint` intersects (no upgrade); source GRANT+liveness+edge; dest CNode type+WRITE+empty+slot<num_slots; badge = sub-range for IoPort/Interrupt (contained, ordered, ≤32 bits) | safe |
| SYS_CNODE_COPY (7) | source GRANT+liveness+edge (stricter than seL4 — fail-closed); dest gates as MINT; copy = mint(rights, badge) | safe |
| SYS_CNODE_MOVE (22) | raw root slot; dest CNode+WRITE+empty+slot bound; edge preserved (move ≠ derive) | **FIXED** — source cap bypassed `lookup_slot_cap`, never checked `cap_names_live_object`/`cap_edge_valid`; a dead cap could be relocated. Now refused fail-closed |
| SYS_CNODE_REVOKE (23) | flat root slot bound; edge gen-exact `is_valid_at`; `cdt.revoke` = iterative post-order subtree invalidation (BSS worklists); global sweep removes every invalid-edge cap; caller root excluded from reclaim; retained-count reported (`SYS_ERR_RECLAIM_RETAINED`) | safe — subtree-delete is correct |
| usercopy | `copy_from_user`→USER-only window; `copy_to_user`/`validate_optional_user_output`→USER+WRITABLE; `copy_to_user_in_vspace`→per-page `translate_user(va,true)`+`pin_vspace_walk`; GS recovery window on rep-movsb | safe — write-perm split (bac6b02) verified landed; all 14 sites route through helpers; remaining raw derefs are kernel-space only (syscall frames, direct-map phys, MMIO) |

## Documented-safe invariants

- **Mint-containment (Interrupt/IoPort)**: root Interrupt cap `object_ref=0xFF0000`
  (space.rs ~1334); `Capability::mint` badges a child only for a contained,
  ordered, ≤32-bit sub-range; Interrupt is not retypable. All Interrupt caps
  ⊆ [0,0xFF]. The `u8::try_from` additions make this invariant checked, not
  assumed (narrow_arg convention).
- **IRQ authority = cap range start**: BIND/ACK address exactly one IRQ — the
  cap's packed `start`. Co-range holders (copy/same-start mints) share IRQ
  authority by the cap model; overlapping sub-range delegation is the
  delegator's policy choice (reclaimable via REVOKE).
- **ACK on an unbound/unmasked IRQ is self-limiting**: idt dispatch masks the
  line on every fire before `trigger_hardware_interrupt`; a stray unmask
  yields at most one masked delivery per syscall.
- **Notification signal→wake**: `signal` pops a waiter under one CAP_SPACE
  hold and the word is consumed under a second hold; an interleaved consumer
  can leave a bounded spurious wake (bits=0) or a stale queue link — both
  self-heal via `pop_wait`'s state/dying gate and `wait`'s eligibility check.
- **CNODE_MOVE/REVOKE take flat slot indices** (not CPtr walks) — pinned ABI
  (sec_capiso:336 "nested-cptr-shaped value is NOT a nested walk").
- **Delegation depth**: no explicit cap; bounded by `MAX_CDT_NODES`=12288 pool
  (`derive` fails closed on exhaustion → mint/copy fail). Revoke traversal is
  iterative/capacity-bounded — depth cannot overflow the stack.
- **REVOKE removes the target too**: the global sweep takes every invalid-edge
  cap including the target's own edge; a `CDT_NODE_NONE` cap (no derivation)
  refuses with "no CDT node" — it has no subtree to revoke.
- **Rights on mint**: `r10` must ⊆ ALL else reject; `mint` = `rights.mask()` —
  intersection only, upgrades impossible. EXECUTE stays legal on non-VM/
  non-DMA types (matches retype family_mask) — meaningless bits are inert.

## Fixes

1. `cap/space.rs move_cap_between_slots` — add source liveness gate
   (`cap_names_live_object` + `cap_edge_valid`). Relocating a stale cap was
   previously allowed (use-side still refused it, but the dead authority
   leaked into a fresh slot).
2. `syscall/mod.rs SYS_INTERRUPT_BIND` / `SYS_IRQ_ACK` — `(object_ref & 0xFFFF)
   as u8` → `u8::try_from` fail-closed. Removes silent wrap onto an
   unauthorized IRQ if mint-containment is ever violated.

## Tests (kernel/tests/r01a-host, 1501 pass / 0 fail)

- `move_refuses_stale_source_cap` — frees the object under a cap via
  `test_free_notification`, asserts the move refuses, mutates nothing, and a
  live control still moves.
- `gate_move_checks_source_liveness` — source pin: the method span must
  contain `cap_names_live_object` + `cap_edge_valid`.
- `gate_irq_syscalls_narrow_range_start` — source pin: both IRQ arms must
  use `u8::try_from`, never `(… & 0xFFFF) as u8`.
