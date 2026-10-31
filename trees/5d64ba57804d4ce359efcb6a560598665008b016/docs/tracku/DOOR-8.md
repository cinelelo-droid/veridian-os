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

## Cap census (current tree, post Wave-A + slot-498 + door-8-r1)

Per-cap counts are **profile-conditional** (m-DOOR-8-1): an *armed*
sync pair — one whose `choreo_arm` bit reached `CHOREO_PENDING` and so
was swept into bootcheck's root — has exactly **three** capabilities;
a minted-but-suppressed pair has **two**. The choreo doorbell has two
when a program is pending, zero when `CHOREO_PENDING == 0`.

| object | init root (original retype) | domain child (spawn mint, R\|W) | bootcheck root (sweep copy) |
| --- | --- | --- | --- |
| tcg i2d / d2i | 450 / 451 | tcg cnode 41 / 42 | 450 / 451 |
| svc i2d / d2i | 454 / 455 | blk cnode 71 / 72 | 454 / 455 — **absent under `blk-conf-profile`** (svc arm suppressed at record time, `init/src/loader.rs` "[init-svc] svc choreo suppressed"; the pair stays at 2 caps) |
| pt i2d / d2i | 494 / 495 | vmm cnode 112 / 113 | 494 / 495 |
| choreo doorbell | 499 (`CHOREO_DOORBELL_SLOT`) | — | 50 (`BOOTCHECK_CHOREO_DOORBELL_SLOT`) |

**M-DOOR-8-1 closure (carried M-498-1, healed by `corr/slot-498`,
merge `3a7695c0`):** the doorbell's init-root staging slot is 499, not
498 — 498 is `GRANT_STORE_CNODE_SLOTS[0]`, claimed for the whole
lifetime of assistant.elf's `mem_grant` inside the `DRIVER_DOMAINS`
spawn loop, strictly before `deliver_bootcheck_choreo`. The pre-fix
shape retyped into an occupied slot and silently dropped the entire
pending program (every armed pair at 2 caps, doorbell at 0,
bootcheck's `cap_present(50)` gate skipping the sweep). Post-fix both
doorbell failure arms print FATAL and bootcheck's absent-doorbell skip
prints its reason, so a dropped program can never again read as a
clean no-program run.

Every path that produces one of these caps is in
`init/src/loader.rs`:

- spawn step 7.5 — `retype_notification` ×2 into init's root, then
  `cnode_mint` ×2 into the child cnode (`CapRights::RW`, badge 0 —
  narrowed from `ALL` by door-8-r1, m-DOOR-8-2 below);
- `deliver_bootcheck_choreo` — `cnode_copy` of each sync slot and the
  domain cnode cap into bootcheck's root at the same slot numbers,
  `cnode_move` of the claim anchors (moved, not copied — init retains
  no anchor reach), doorbell copied 499 → 50 then rung once with the
  arm mask;
- `spawn_unwind` revokes the sync pair on the abort path;
- `pm/src/pm_loader.rs` refuses `spec.sync.is_some()` outright, so
  pm-spawned domains can never carry a sync pair mint.

Mint/copy/deposit require `GRANT` on the source
(`resolve_source_grantable`), and no code path in the tree
mints, copies, moves, or IPC-deposits a choreo notification cap into
any cspace besides the two sanctioned destinations above — the only
`send_words_with_caps` deposits carry test endpoints. Since
door-8-r1 this is enforced by **rights**, not by restraint
(m-DOOR-8-2 fix): the domain-side mints carry `R|W`, so a domain
cannot re-mint its sync caps intra-cspace and cannot IPC-deposit them
— both doors gate `GRANT` on the resident cap ("source capability
missing GRANT right" / "IPC capability missing GRANT right"). `R|W`
is provably sufficient: the domain waits on i2d (READ), signals d2i
(WRITE), and binds IRQs onto i2d (`SYS_INTERRUPT_BIND` and
`interrupt_msi_bind` gate the notification on WRITE only — the vmm's
MSI/IOAPIC binds onto `PT_I2D_SLOT` still work). Residual honesty:
init's retype originals and bootcheck's sweep copies still carry full
rights — those holders are loader-authored TCB domains, and no code
in either delegates the caps; the export surface that was real (the
untrusted domain arm) is now closed by construction.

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
- Holder set per armed sync object: `{init root, domain cnode,
  bootcheck root}` — all loader-authored TCB domains; no other cspace
  can name the objects, and the domain arm can no longer change that
  (its mint is `R|W` — the export and intra-mint doors both gate
  `GRANT` on the resident cap). Under `blk-conf-profile` the svc
  pair's holder set is `{init root, blk cnode}` — minted but never
  swept.
- The doorbell rings once, pre-READY, carrying the arm mask; its
  holders are `{init, bootcheck}` (init staging at 499, bootcheck
  root at 50).
- Residual honesty: the channels are still `seen |= got`
  OR-accumulate with no message words — a holder *inside* the
  census (init, bootcheck, the domain itself) could still set bits
  early. The bound enforced here is cap-scoped, exactly as the audit
  scoped it; intra-domain misuse is outside the finding.

## Dormant fields and bands (rev/door-8-1 nits)

- **n-DOOR-8-1 — ptvblk `vgen2` is dormant wire evidence.** In the
  ptvblk re-claim arm (`bootcheck/src/choreo.rs`), the vblk record's
  re-claim generation is computed and printed (`[init-pt] vblk
  re-claim gen=`) but never packed into `reclaim_bits`: the pt i2d
  field map (protocol 0..7, gen2 8..15, ptgpu gens 16..39, MSI badges
  40..44, INTx 45) leaves no free 8-bit field below the badge band, so
  the value is deliberately not on the wire — the serial print is its
  only evidence channel. Not removed: the print is the audit trail for
  the re-claim having succeeded, and a failed re-claim prints
  `vblk re-claim FAILED` — the field is a log surface, not dead code.
- **n-DOOR-8-2 — dormant slot overlap, `GRANT_STORE_CNODE_SLOTS[1..5]`
  (892..896) vs console's service tail (892..897).** The grant-store
  index counts minted objects (`parked >> 12`), and hugepage minting
  keeps assistant's 96 MiB grant at ~48 objects, so only store 0 (498)
  ever allocates; the band is unreachable at current grant shapes. If
  it were reached (a ≥4097-object grant — the all-4 KiB fallback the
  `GRANT_MAX_PAGES` bound still permits), the retype hits console's
  occupied service tail and fails closed at spawn — the same
  retype-into-occupied class as M-498-1, never a silent alias. The
  stale "free run" comment at the array decl is corrected.

## Pins

`kernel/tests/r01a-host/src/r_door_8.rs` — the census is pinned: the
four fixture self-cap sites carry the corrected source arg and zero
`cnode_copy(0, <foreign cnode>, …)` shapes remain in the tree; the
loader's mint/copy sites and counts; the pm sync-refusal; the wire
facts (SYS_SIGNAL WRITE gate, SYS_WAIT bare-word return); the slot
map constants; the badge disjointness (`PT_IRQ_BADGE = 1 << 45` plus
the MSI band and protocol/gen fields); deliverables bookkeeping and
successor_admits.

`kernel/tests/r01a-host/src/r_door_8_r1.rs` — the door-8-r1
corrective pins: the R|W step-7.5 mints and the rights-sufficiency
census (every consumer gated READ/WRITE, none GRANT), the
profile-conditional census wording, the 499 doorbell, the dormant
`vgen2` field and the 892..896 dormancy condition, plus deliverables.

## Verdict

**CLOSED** — census enumerated, the one unintended holder path sealed
(self-cap copies now name the child's own root), the IRQ badge
collision disjointed, and the trust assumption recorded here and at
the consume site (`bootcheck/src/choreo.rs` band header). Gates: host
pin suite, `tools/check-abi-freeze.sh`, `cargo check` across the
kernel profiles and every userland crate, crate tests — verbatim
tails in `kernel/logs/solo-integration/door-8.cmd.txt`.
