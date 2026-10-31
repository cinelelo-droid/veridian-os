# REV-PM-DOMAIN-R1 — hostile re-review of corr/pm-domain-r1

Date: 2026-09-27. Branch `rev/pm-domain-r1-1` off
`hoplite/parion-f1e092d0` tip `01ec6098` (the reviewed work is merged:
`pm-domain-r1-corr` commit `916c62fd`, merge `01ec6098`; under review
delta `49efc133..916c62fd`; report of record `docs/tracku/PM-DOMAIN.md`,
prior audit `docs/audits/REV-PM-DOMAIN.md` verdict REVISE 2c/0M/1m/4n).
Review lane — read-only on production files: findings filed, no code
fixed (pin module + this report + ledger row + sidecar only). Commit
style `pm-domain-r1-rev-1: ×N`; pins module `r_rev_pm_domain_r1`
(`kernel/tests/r01a-host/src/r_rev_pm_domain_r1.rs`).

Under review: the corrective's claim that C-PM-1 (pack scratch slot
944→1062 + loud gated build), C-PM-2 (WRITE|GRANT sentinel), M-PM-1
(fail-fast mount) and N-PM-1..4 (doc truth) are all closed.

Verdict: **SOUND — `0c/0M/1m/3n`**. Every corrective claim verifies at
mechanism level: 1062 is genuinely free (full init-root census below),
WRITE|GRANT is exactly least-privilege (children still WRITE-only via
rights intersection; no GRANT-escape path exists), every `pack::mount`
failure arm halts before `serve` and "pm" cannot register pre-mount.
The fresh hostile pass on the delta itself surfaced no
corrective-introduced defect. **The sidecar-flagged slot-498
observation is a REAL pre-existing collision — filed as M-498-1.**
Three minor doc notes remain.

## Verified closed (prior findings)

- **C-PM-1 — CLOSED.** `PM_PACK_SCRATCH_SLOT = 1062`
  (`shared/src/pm_pack.rs:76`). Full census of init-root consumers
  proves it free at pack-build time: pm's trio (1059/1060, anchor 1061
  declared but never minted — `requests: &[]`), `DRIVER_DOMAINS` stage
  spans (max base 3888; bootcheck 947..987; console svc tail 892..897
  overlaps `GRANT_STORE_CNODE_SLOTS[1..]` but is unreachable at current
  grant sizes — the store's declared headroom note acknowledges this),
  agent pair/anchor bands (200..651), grant stores (498,892..896),
  provision stores (252..260), sync pairs (450/451, 454/455),
  PT/mailbox/ready-notif (494/495, 491..493, 459), `AGENT_MEM_GRANT_SLOT`
  490, `AGENT_MEM_UNTYPED_SLOTS` (24..28 + 1040..1058 — live untyped
  caps, all below 1059), TCG i2d/d2i (450/451), choreo doorbell 498 —
  nothing reaches 1062..1129. No *dynamic* consumer can: frame bands
  are `500+idx*1000` (idx≤3 → ≤3500+page-count, never 1062), the
  provision-store cursor is bounded 252..260, claim anchors ride
  `anchor_base+i` ≤651+len. A stale live cap at 1062 is impossible:
  the band's old occupants (door/pool machinery) were deleted by the
  move itself — nothing on the current tree ever retypes into 1062
  before `pack_frame_begin` does. The pin's literal-census covers all
  six `init/src` files (`main/loader/pm_delegation/runtime/tar.rs` +
  `loader/claim_span.rs`) — complete, not self-consistent-only. The
  loud path cannot be bypassed: `build_delegation_pack` has no
  non-printing failure arm (every `return false` is preceded by a
  print), `spawn_pm`'s early arms all print, and a failed build skips
  the sentinel mint so pm fails fast instead of serving empty.
- **C-PM-2 — CLOSED, least-privilege verified.** The sentinel mints
  `WRITE|GRANT` (`pm_delegation.rs:412-418`). Both consumers verify:
  pm's probe `cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, 0, PROBE_SLOT)`
  passes `resolve_source_grantable` (`space.rs:2437` — GRANT gate
  shared by COPY and MINT; `Authority` rejected unconditionally), and
  `pm_loader`'s registry-door leg mints WRITE∩(WRITE|GRANT)=WRITE —
  `mint` intersects (`capability.rs:449` `self.rights.mask(new_rights)`).
  No GRANT escape path for children: pm's only child-mint site requests
  `WRITE.0` and no caller-controlled rights path exists; a child's
  WRITE-only copy cannot be further delegated (the same GRANT gate
  rejects it). pm itself gaining GRANT is the point — it is the mint
  authority by design.
- **M-PM-1 — CLOSED.** All five `pack::mount` failure arms print FATAL
  + `halt()`; no `return;` survives in the function (pinned). Ordering
  is structural: `spawn_door::serve()` runs strictly after `mount()`
  returns, the door endpoint is retyped inside `serve`, and OP_REGISTER
  "pm" issues only from `spawn_door_server_entry` — so no code path
  registers "pm" before a mount failure is detected, and no path
  serves an empty or stale census (a partially-delivered pack
  withholds the sentinel → arm 1 halts). pm's earlier entry arms
  (`entry_rdi` mismatch → `park()`, `[PM] PANIC` → `halt()`) likewise
  never reach `serve`.
- **N-PM-1..4 — CLOSED.** Whole-pack denial is now the documented
  truth (`pm_pack.rs` header, `PM-DOMAIN.md`, code agrees); the door
  header names pm's own VSpace/CSpace and the pack (stale "inside
  init's own VSpace/CSpace" / "still-mapped initramfs" text gone); the
  one-thread/no-reaper failure domain is documented in
  `pm/src/main.rs` + PM-DOMAIN.md and matches the code (panic →
  halt → extant-unserved endpoint wedge, deliberate); the untyped is
  honestly described as a shared-watermark ALL-rights mint.

## New findings

| id | class | file:line | summary — evidence / reach | scope |
|----|-------|-----------|----------------------------|-------|
| M-498-1 | minor | `init/src/loader.rs:90` (`GRANT_STORE_CNODE_SLOTS[0] = 498`) vs `init/src/loader.rs:3850` (`CHOREO_DOORBELL_SLOT = 498`, `retype_notification` at 3965 in `deliver_bootcheck_choreo`); consumer `bootcheck/src/choreo.rs:941` (`cap_present(50)` → `run_domain_choreo` early return) | **The sidecar-flagged sharing is a REAL collision, pre-existing (not corrective-caused).** A spec with `mem_grant` (today: only `assistant.elf`, `provision_domain_grant` step 5.5 of `spawn_driver_domain`) retypes a radix-12 store CNode into init-root 498, live for the domain's lifetime; `deliver_bootcheck_choreo` later `retype_notification`s the doorbell original into the same slot → "destination slot already occupied" → `doorbell retype failed` → early return: no cap bundles copied, no doorbell delivered, `CHOREO_PENDING` drained silently. Bootcheck then sees `cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT)=false` → `run_domain_choreo` no-ops — the entire pending choreo program (sync-pair sweeps for tcg/svc/pt arms) is silently dropped with only a console print. Reachable on any profile staging `assistant.elf` + one sync-carrying spec + `bootcheck.elf` — e.g. `run-u5-spawn-tcg.sh`'s DEFAULT staging (assistant + virtio_blk's SVC arm + bootcheck). Provenance: slot 498 was the grant store since the ai-g series; `wave-a-c4` (ce06c7ec) placed the doorbell on it on a "last slot below the 500+ rows" survey that missed the store. | out of corrective scope — file for a future lane: move `CHOREO_DOORBELL_SLOT` off the grant-store band (or the store off 498) and print on the `cap_present`-false skip. |
| N-PM-5 | note | `docs/tracku/PM-DOMAIN.md` "Boot ordering" ("the door registers `pm` with the registry — all before `signal_bootcheck_ready()` fires") vs `init/src/main.rs:392,401,408` (no wait between `spawn_pm` and READY) | **Doc overclaim — the ordering is unfenced.** `spawn_pm` returns the instant the sentinel mint lands; pm's `mount → serve → OP_REGISTER` runs concurrently on pm's own thread while init mints the bootcheck authority and the READY sentinel. Nothing makes registration happens-before READY — the real edge is only sentinel→pack-visibility. Benign in practice (every consumer retries: shell `LOOKUP_RETRIES=256`, the registry answers not-found cleanly), but the claimed guarantee does not exist and a bootcheck leg resolving `pm` in its first post-READY act could observe the gap. | doc lane: soften to "concurrent, registration races ahead in practice; consumers retry". |
| N-PM-6 | note | `docs/tracku/PM-DOMAIN.md` ("a pm restart gets a fresh pack"); `init/src/pm_delegation.rs:54` (`PM_ANCHOR_BASE=1061` declared-but-never-minted) | **"The pack dies with pm" exceeds mechanism.** Moved pack frames are pm-owned, but nothing revokes pm's root post-spawn: the anchor base is never minted (claims-free → no anchor-revoke handle), there is no reaper (N-PM-3), and no restart path exists to get the "fresh pack" the doc describes. A halted pm leaves its pack frames resident forever. | doc lane: drop the restart framing or state the retention truth. |
| N-PM-7 | note | `init/src/main.rs:392` (`spawn_pm` never calls `record_proc`/`record_boot_domain` for pm itself) | **pm is absent from its own census.** Every `DRIVER_DOMAINS` spawn records proc+tid seeds; pm — the last bootstrap spawn — records neither, so `LIST`/`ps` omit pm and `BOOT_DOMAIN_TIDS` never learns pm's tid (pm is also un-KILL-able via the door — arguably intended, undocumented). Structurally unfixable by seeding (the seeds must be complete BEFORE pm's spawn), but the doc's "every proc/tid seed must already be collected" quietly excludes pm's own row. | doc lane: one sentence naming the gap. |

## Residual observations (not findings)

- The 1M-yield sentinel spin is now terminal-by-design (fail-fast is
  the point, per M-PM-1's resolution) — but the bound is still a
  timing bet: an exhausted spin halts a healthy pm if init's pack
  build (~193 retype+map+zero+move + tar stream) outlasts it under
  TCG contention. Low reachability; unmeasured.
- pm's probe-slot revoke+re-probe (`PROBE_SLOT 6`) is sound:
  `revoke_cap_in_slot` revokes the copy's CDT node and the sweep
  removes the slot's cap — reuse across both probes verified
  (`space.rs:6929`).

## Reachability note

No TCG evidence claimed by the corrective, and none claimed here: all
verdicts are proven against the kernel's own cap semantics and slot
allocation table by inspection. M-498-1's effect is a console print +
a skipped choreo sweep — it produces no failure marker, which is why
it survived two lanes; a TCG run of `run-u5-spawn-tcg.sh` would show
`[init-choreo] doorbell retype failed` on the serial log.
