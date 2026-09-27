# DOOR-8 — close F-DOOR-8 (Track U, corr/door-8)

Closes `docs/audits/AUDIT-DOOR-1.md` finding **F-DOOR-8** (latent,
cap-scoped): the choreo notification threads — `tcg_choreo_thread`,
`svc_revoke_choreo_thread`, `pt_choreo_thread`, now living in
`bootcheck/src/choreo.rs` after the Wave-A move — consume raw
notification bits (`seen |= got`) with no sender discrimination, so
any holder of a choreo notification cap could set protocol bits early.

## The wire admits no sender identity

`SYS_SIGNAL` requires `WRITE` on the notification cap and ORs the
caller-supplied bits into `Notification.word`; `SYS_WAIT` requires
`READ` and returns the bare word — **no badge is delivered on the
notification channel** (`kernel/src/syscall/mod.rs` SYS_SIGNAL /
SYS_WAIT arms). Badged-notification sender discrimination is therefore
not available on this wire: a writer's bits are indistinguishable by
construction. The only enforcement surface is the capability graph —
who can name these objects at all.

## Cap census (current tree, post Wave-A)

Each of the six sync notifications (i2d + d2i per domain) has exactly
**three** capabilities; the choreo doorbell has two:

| object | init root (original retype) | domain child (spawn mint) | bootcheck root (sweep copy) |
| --- | --- | --- | --- |
| tcg i2d / d2i | 450 / 451 | tcg cnode 41 / 42 | 450 / 451 |
| svc i2d / d2i | 454 / 455 | blk cnode 71 / 72 | 454 / 455 |
| pt i2d / d2i | 494 / 495 | vmm cnode 112 / 113 | 494 / 495 |
| choreo doorbell | 498 (`CHOREO_DOORBELL_SLOT`) | — | 50 (`BOOTCHECK_CHOREO_DOORBELL_SLOT`) |

Every path that produces one of these caps is in
`init/src/loader.rs`:

- spawn step 7.5 — `retype_notification` ×2 into init's root, then
  `cnode_mint` ×2 into the child cnode (`CapRights::ALL`, badge 0);
- `deliver_bootcheck_choreo` — `cnode_copy` of each sync slot and the
  domain cnode cap into bootcheck's root at the same slot numbers,
  `cnode_move` of the claim anchors (moved, not copied — init retains
  no anchor reach), doorbell copied 498 → 50 then rung once with the
  arm mask;
- `spawn_unwind` revokes the sync pair on the abort path;
- `pm/src/pm_loader.rs` refuses `spec.sync.is_some()` outright, so
  pm-spawned domains can never carry a sync pair mint.

Mint/copy/deposit require `GRANT` on the source
(`resolve_source_grantable`), and no code path in the tree
mints, copies, moves, or IPC-deposits a choreo notification cap into
any cspace besides the two sanctioned destinations above — the only
`send_words_with_caps` deposits carry test endpoints.

## The unintended holder — and the fix

The enumeration did find one escape. The bootcheck gauntlet's
test-transaction fixtures installed `cnode_copy(0, <child cspace>,
CHILD_CSPACE_SELF_SLOT)` — a copy of **bootcheck's own root self cap**
(ALL rights incl. GRANT), not the child's. Since `lookup_slot_cap`
walks cptrs multi-level through CNode caps, every fixture child could
resolve two-level cptrs into bootcheck's root and extract or signal
*every* cap there — all seven choreo notifications included. The
payloads never exercised the reach (they use flat cptrs of their own
slots only), but the authority was real — exactly the "any holder"
class F-DOOR-8 names.

Fixed at the four sites in `bootcheck/src/gauntlet.rs` (echo ×2,
test-registry, shmem): each fixture's slot 0 now installs a copy of
**its own** root cap — `cnode_copy(CPTR_*_CSPACE_ROOT,
CPTR_*_CSPACE_ROOT, …)` — the idiom the console fixture already used
and the minimal-root shape `spawn_driver_domain` authors. Behavioural
delta for the fixtures: none (no payload resolves multi-level cptrs);
authority delta: a test child no longer holds any path to
bootcheck-root caps.

## The second writer on pt's i2d word

pt's i2d notification also carries bound-IRQ badge bits: the vmm binds
the pt devices' MSIs (badges `1 << 40..44`) and the e1000's IOAPIC
line onto `PT_I2D_SLOT` (the domain-side i2d mint). The MSI badges are
disjoint from the protocol band by design and are consumed via
`msi_verdict` — that IS sender discrimination on the wire, the good
shape. But `PT_IRQ_BADGE` was `0x32` = bits 1/4/5, and bit 1 is
`PT_I2D_RECLAIMED`: a hardware INTx IRQ could latch RECLAIMED before
the choreo signaled it, advancing the vmm's second wait prematurely
(it then read gen2 = 0 and exited — fail-closed, but a real sender
confusion). `PT_IRQ_BADGE` is now `1 << 45`: every writer's bits on
the pt i2d word are disjoint — protocol `0..7`, gen2 `8..15`,
per-device gens `16..39`, MSI `40..44`, INTx `45`.

## Resulting trust statement (what Wave B may rely on)

- d2i write set: the domain's own mint (the intended sender) plus
  init/bootcheck caps that no running code signals on.
- i2d write set: bootcheck's choreo threads (the intended senders)
  plus the bound IRQ badges, bit-disjoint from the protocol band.
- Holder set per sync object: `{init root, domain cnode, bootcheck
  root}` — all loader-authored TCB domains; no other cspace can name
  the objects.
- The doorbell rings once, pre-READY, carrying the arm mask; its
  holders are `{init, bootcheck}`.
- Residual honesty: the channels are still `seen |= got`
  OR-accumulate with no message words — a holder *inside* the
  census (init, bootcheck, the domain itself) could still set bits
  early. The bound enforced here is cap-scoped, exactly as the audit
  scoped it; intra-domain misuse is outside the finding.

## Pins

`kernel/tests/r01a-host/src/r_door_8.rs` — the census is pinned: the
four fixture self-cap sites carry the corrected source arg and zero
`cnode_copy(0, <foreign cnode>, …)` shapes remain in the tree; the
loader's mint/copy sites and counts; the pm sync-refusal; the wire
facts (SYS_SIGNAL WRITE gate, SYS_WAIT bare-word return); the slot
map constants; the badge disjointness (`PT_IRQ_BADGE = 1 << 45` plus
the MSI band and protocol/gen fields); deliverables bookkeeping and
successor_admits.

## Verdict

**CLOSED** — census enumerated, the one unintended holder path sealed
(self-cap copies now name the child's own root), the IRQ badge
collision disjointed, and the trust assumption recorded here and at
the consume site (`bootcheck/src/choreo.rs` band header). Gates: host
pin suite, `tools/check-abi-freeze.sh`, `cargo check` across the
kernel profiles and every userland crate, crate tests — verbatim
tails in `kernel/logs/solo-integration/door-8.cmd.txt`.
