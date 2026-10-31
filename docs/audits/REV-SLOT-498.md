# REV-SLOT-498 — hostile re-review of corr/slot-498

Date: 2026-09-27. Branch `rev/slot-498-1` off
`hoplite/parion-f1e092d0` tip `3a7695c0` (the reviewed work is merged:
`slot-498` commits `d85ef415` + `c999c453`, merge `3a7695c0`; under
review delta `c62f3172..3a7695c0`; defect of record M-498-1 from
`docs/audits/REV-PM-DOMAIN-R1.md`). Review lane — read-only on
production files: findings filed, no code fixed (pin module + this
report + ledger row + sidecar only). Commit style
`slot-498-rev-1: ×N`; pins module `r_rev_slot_498`
(`kernel/tests/r01a-host/src/r_rev_slot_498.rs`).

Under review: the corrective's claim that (a) `CHOREO_DOORBELL_SLOT`
498→499 is collision-free on every profile, (b) making both doorbell
failure arms FATAL cannot wedge or false-alarm a legitimate profile,
(c) the grant-store 498 claim was correctly identified as the live
one, and (d) the re-derived defect pin is sharp (fails on the old
broken tree).

Verdict: **SOUND — `0c/0M/0m/4n`**. All four claims verify at
mechanism level: 499 is provably free on every profile (static census
reproduced independently + all dynamic consumers floored at ≥500), the
FATAL arms are unreachable on any profile that legitimately lacks a
pending program AND are honest (not false-alarm) on the one class of
profile where they can fire, the grant-store claim is the live one and
moving the doorbell (single consumer) was the minimal-blast-radius
choice, and the re-derived pin fails the pre-merge tree at three
independent points. Four note-level findings below — none
corrective-caused, none blocking.

## Verified claims

- **Slot-499 freedom — VERIFIED on every profile.** Independent
  reproduction of the census: every statically-named init-root
  consumer was re-enumerated from source, not trusted from the pin.
  `DRIVER_DOMAINS` is fully surveyed (all 10 specs' `cnode_slot`/
  `tcb_slot`/`anchor_base`/`stage_span`/`claim_span`/`reserved_slot`/
  `service.*`/`aux_tcb.init_slot`): pairs 240/241 vfs, 250/251 vmm,
  260/261 tcg, 270/271 vblk, 280/281 e1000, 643/644 assistant,
  890/891 console, 935/936 shell, 944/945 bootcheck, 1130/1131 tmpfs;
  anchors 400/408/416(+417 re-claim)/445/899/946/1138; staging
  282..300, 342..400, 465..490, 600..643, 910..934, 947..987,
  1140..1199, 1340..1434, 3888..3947; service tails 242..247,
  272..277, 645..650, 892..897, 937..942, 1132..1137. Bootstrap roots
  0/1/2/3/20/23/30, registry EP 51, `AGENT_MEM_UNTYPED_SLOTS` 24..28 +
  1040..1058, agent band 200..233 + endpoint/scratch 300..341,
  provision cursor 252..260 (hard-bounded — `PROVISION_STORE_LIMIT`
  refuse-arm precedes the retype), sync pairs 450/451 + 454/455 +
  pt-gated 494/495, validate 460..464, 459 VFS_READY, 490 grant slot,
  491..493 VFS_MBX, 498 grant store 0. **Nothing occupies 499**; the
  token `499` appears in `init/src` exactly at the three decl lines of
  the corrected constant. No *dynamic* consumer can reach it: frame
  bands are `FRAME_ALLOC_START + idx*1000` (floor 500), LLM bands
  `3500/3600 + idx*32`, virtio window 2820..3092, spawn pool
  3760..3888, claim anchors ride `anchor_base + i` ≤ ~947 with all
  bases pinned. The only `#[cfg]`-gated init-root slot consts are the
  pt pair (494/495 under `pt`) — 499 is free on bootcheck-staged,
  run-u5, TCG, vmm_smoke, ptvblk, and ptgpu alike. The bootcheck-root
  landing slot (50) is untouched.

- **FATAL arms cannot wedge a legitimate profile — VERIFIED.** Reach
  analysis: `deliver_bootcheck_choreo` runs only from
  `provision_bootcheck_authority` (post-spawn sweep, pre-READY). With
  `CHOREO_PENDING == 0` it returns before the retype — a profile that
  legitimately arms no choreo (no sync spec spawned, or the
  blk-conf-profile suppression arm) is untouched. With bootcheck.elf
  absent but sync specs staged (e.g. the r25-11-style minimal
  initramfs), the sweep DOES reach the copy arm and the new FATAL
  prints — and it is **honest, not a false alarm**: on that profile
  the sync-carrying drivers genuinely wedge without the sweep —
  `virtio_blk_driver` under `domain_arm` parks on
  `while seen & SVC_I2D_VFS_UP == 0` and `svc_revoke_leg`'s unbounded
  `wait(SVC_I2D_SLOT)`; `tcg_driver` parks on
  `while i2d_seen & I2D_REVOKED == 0`. No tool/verifier greps `FATAL`
  (checked: `grep -rn FATAL tools/` empty) — the louder line cannot
  flip a log gate. Both arms are print+return, not halt, so init
  itself continues. The bootcheck-side skip print is a plain
  `print()` after a non-destructive `cap_present` probe copy — no
  panic path (no unwrap/expect/format-allocation in bootcheck's print
  chain), and ordering is race-free: `provision_bootcheck_authority`
  precedes `signal_bootcheck_ready`, and bootcheck spins on
  `BOOTCHECK_READY_SLOT` before `run_domain_choreo`, so the
  `cap_present(50)` gate reads a settled root.

- **Grant-store 498 claim — VERIFIED live; moving it would NOT have
  been safer.** `provision_domain_grant` retypes
  `GRANT_STORE_CNODE_SLOTS[store_idx]` into a radix-12 store CNode on
  each store's first parked object (`in_store == 0`); the assistant
  spec's `mem_grant` (96 MiB at `ASSISTANT_WEIGHT_BASE`) claims store
  0 = slot 498 on every assistant-staging profile, and the claim is
  retained for the domain's whole lifetime (`revoke_grant_stores` runs
  only as failure unwind — verified: no non-failure call site). The
  grant table's own spawn order (assistant idx ~4 < console idx 6 <
  bootcheck idx 9) means the store claims 498 long before the
  doorbell's post-sweep retype — the doorbell was always the loser.
  Moving the *store* instead would have been strictly worse: the
  array's `p/4096` indexing is load-bearing (GRANT_MAX_PAGES = 6
  stores is exactly the 96 MiB budget), the literal is pinned verbatim
  by `g4_staging`, and shrinking/relocating it changes the grant
  envelope — vs. the doorbell, a single-consumer constant. Taking 499
  vacates nothing and sits inside no band another lane's pin reserves
  (fx_provision's occupied table was re-aimed to (490,500)).

- **Re-derived defect pin is sharp — VERIFIED by construction.**
  `r_rev_pm_domain_r1::slot_498_collision_fixed` fails the pre-merge
  tree (`c62f3172`) at three independent points: the `= 499` decl
  assert (old text `= 498`), both `FATAL:` arm `.expect`s (old text
  was the bare `doorbell * failed` prints), and the bootcheck
  skip-print `.find().expect()` (absent — only the cap gate existed).
  Confirmed against `git show c62f3172:` blobs. Not vacuous.

## Findings

- **N-498R-1 (n, doc drift):** `docs/tracku/DOOR-8.md` still maps the
  choreo doorbell at init-root 498 — the slot-map row
  (`| choreo doorbell | 498 (CHOREO_DOORBELL_SLOT) | — | 50 |`) and
  the § narrative (`doorbell copied 498 → 50`). The corrective
  re-derived `WAVE-A-C4.md` ×2 but missed DOOR-8.md. A future lane
  should re-derive both cells to 499. Pinned stale in
  `r_rev_slot_498` until then.
- **N-498R-2 (n, census precision):** the pin's "complete sub-500
  census" table is micro-imprecise — vblk's 27.5 re-claim anchor at
  init-root 417 is unlisted (the (416,417) row covers only 416), and
  the pt row (494,497) covers 496 which is a *bootcheck-root*-only
  slot (`BOOTCHECK_PT_CHOREO_TCB_SLOT`); init-root 496/497 are in fact
  free. Both directions are verdict-safe (499 untouched either way),
  and the `= 499` decl-count guard plus the `FRAME_ALLOC_START` floor
  pin are the load-bearing checks. Residual caveat: the band table is
  asserted self-referentially — a future `SlotSpan`/computed slot that
  *covers* 499 without a `= 499` literal would slip both guards.
- **N-498R-3 (n, stale claim — adjacent defect class):**
  `loader.rs:89` still declares the overflow grant stores "892..896
  sit in the free run 890..999 of the r28_1 band audit" — false since
  console.elf's service band occupies 892..897 (endpoint 892,
  provider_tcb 893, client_ep 894, req/rsp/irq notifs 895..897, aux
  898, anchor 899). REV-PM-DOMAIN-R1 already noted the overlap as
  "unreachable at current grant sizes" — accurate today (the 96 MiB
  grant mints ~48 hugepage objects → store 0 only; stores 1+ need
  >4096 minted objects) — but the in-code comment still contradicts
  it, and the collision is the same defect class as M-498-1
  (retype-into-occupied) gated on grant-object count. Pinned at
  current truth.
- **N-498R-4 (n):** `r_door_8.rs` comments still narrate the doorbell
  as "498 -> BOOTCHECK slot" / "498 → 50" (lines ~228, ~259) — the
  assertions are symbolic (`CHOREO_DOORBELL_SLOT`, `BOOTCHECK_*`) so
  the tests hold; comment drift only.

## Reachability ledger (per profile)

| profile | choreo pending? | bootcheck staged? | doorbell path | result |
|---|---|---|---|---|
| no-sync profiles | mask==0 | any | early return pre-retype | clean skip; bootcheck print if staged |
| r25-11-class (vblk, no bootcheck) | armed | no | retype 499 ok → copies into empty 944 fail | FATAL copy arm — honest (driver parks unbounded) |
| tcg/sync + bootcheck (run-u5, r24-6b) | armed | yes | retype ok → bundles → copy to root slot 50 → signal | delivered |
| tcg/sync + bootcheck + 499 occupied | armed | yes | retype fails | FATAL retype arm — the M-498-1 class, now loud |

## Gates

All four convention gates green on this branch; verbatim tails in
`kernel/logs/solo-integration/slot-498-rev-1.cmd.txt`. No TCG evidence
claimed (no KVM on this box).
