# AUDIT-PM-INTERNALS — pm domain internals (post-extraction)

Lane `audit/pm-internals`, branch `audit/pm-internals`, base
`hoplite/parion-f1e092d0` tip `eb876f49`. Read-only audit — no
production bytes changed. Findings pinned at current truth in
`kernel/tests/r01a-host/src/r_audit_pmint.rs`; defect pins FAIL on the
unfixed tree by design and flip green when the fix lands.

Wave C extracted `spawn_door.rs` / `proc_table.rs` / `spawn_pool.rs` /
`pm_loader.rs` out of init into `pm/src/` (plus the new `main.rs`,
`pack.rs`, `runtime.rs`, `tar.rs`). `audit-door-2` covered the door's
handler surface; this pass audits the extracted module **as a unit**:
inter-module invariants, the pack seed-row discipline, pm_loader's mint
paths (the D-PMREG-1 twin mint), the proc_table record/sweep
lifecycle, runtime orchestration, tar payload parsing, and every
cap-staging/revocation path.

## Method

Eight files, 3158 lines, read in full: `main.rs` (87), `pack.rs`
(133), `pm_loader.rs` (615), `proc_table.rs` (279), `runtime.rs`
(212), `spawn_door.rs` (1319), `spawn_pool.rs` (400), `tar.rs` (113).
Cross-checked against the producer/consumer counterparts that own the
same invariants: `init/src/pm_delegation.rs` (pack builder + sentinel
ordering + PM_STAGE_SPAN), `init/src/loader.rs` (the parent loader the
extraction dropped a guard from), `init/src/main.rs` (seed collection
ordering), `shared/src/spawn_contract.rs`, and the kernel's rights
machinery (`created_cap_rights`, `ensure_tcb_target_isolation`, the
≤3-cap deposit bound).

**Fail-closed floor.** pm is single-threaded (`main.rs`: one door
thread, no reaper). A fault before `serve()` completes registration is
a clean lookup refusal; a fault after wedges a registered endpoint
forever — the worst failure domain — so mid-spawn panic paths are
weighted Major-class. Under-declared wire words read 0 under the
kernel's zero-fill floor (AUDIT-DOOR-2): length-gate absence is a
fail-closed latent, not an exploit.

## Verdict

**0 critical / 2 Major / 2 minor / 5 nit.**

| ID | Severity | Site | Mechanism |
| --- | --- | --- | --- |
| F-PMINT-1 | Major | `pm/src/pm_loader.rs:482` | PT_LOAD per-byte copy dropped the parent's `vaddr_here < p_vaddr` guard + `checked_add` — underflow-panic on checked builds, wrong prefix bytes otherwise |
| F-PMINT-2 | Major (latent) | `pm/src/proc_table.rs:252,271`; `spawn_pool.rs:195`; `spawn_door.rs:726,878,915` | `band_base` conflates two capability-space namespaces (init-root seed anchors vs pm-root pool slots); a colliding seed row makes KILL/sweep act on the wrong domain |
| F-PMINT-3 | minor | `pm/src/pack.rs:73` | seed-bound check `8 + SEED_WORDS*(n_proc+n_tids) > 512` is wrapping usize arithmetic — a corrupt count product wraps the gate open and the replay reads seeds past the header page |
| F-PMINT-4 | minor | `shared/src/spawn_contract.rs:138` | `spawn_negotiate_version` never validates `client_min ≤ client_max` — an inverted window returns a version below the caller's floor |
| F-PMINT-5 | nit | `pm/src/spawn_pool.rs:36-95` | every constant is documented "init-root slot" — post-extraction these are pm-root slots; stale geometry invites a wrong-namespace assumption |
| F-PMINT-6 | nit | `pm/src/spawn_pool.rs:291` | `record_tid` writes `tids[index]` without asserting `used[index]` — held today by the single post-acquire caller, unguarded otherwise |
| F-PMINT-7 | nit | `pm/src/proc_table.rs:121` | `record(".elf")` mints a zeroed-name row; interior-NUL seed names silently truncate (no dirty-tail rule like `decode_name`) |
| F-PMINT-8 | nit | `pm/src/spawn_door.rs:734` | proc-table-full rollback tolerates `tcb_delete` on a live thread and skips `notify_registry_exit` — a refused delete leaves a running ghost domain pm can no longer name |
| F-PMINT-9 | nit | `pm/src/spawn_pool.rs:88-95` | dead `SPAWN_DOOR_TCB_SLOT`/`STACK_BASE`/`STACK_PAGES` constants — init-era door-thread geometry, unreferenced post-extraction |

## Census

| Unit | Role | Verdict |
| --- | --- | --- |
| `main.rs` | entry: DDENV-zero corroboration → `pack::mount` → `serve` | conformant |
| `pack.rs` | delegation-pack mount + seed replay | violation (F-PMINT-3) |
| `pm_loader.rs` | ELF stage/map + child-root minting | violation (F-PMINT-1) |
| `proc_table.rs` | census table, sentinel funnel | note (F-PMINT-2 latent, F-PMINT-7) |
| `runtime.rs` | syscall wrappers | conformant |
| `spawn_door.rs` | door loop + op lattice | latent (F-PMINT-2 consumer, F-PMINT-8) |
| `spawn_pool.rs` | band allocator + tids | note (F-PMINT-5/6/9) |
| `tar.rs` | ustar payload reader | conformant |
| `pm_delegation.rs` (init) | pack producer + sentinel ordering | conformant |

## Findings

### F-PMINT-1 — Major: pm_loader's PT_LOAD copy lost the below-`p_vaddr` guard

`pm/src/pm_loader.rs:482-485`:

```rust
let file_off_base = phdr.p_offset + (page_vaddr - phdr.p_vaddr);
for byte in 0..PAGE_SIZE as u64 {
    let file_pos = file_off_base + byte as u64;
```

The parent loader the extraction descended from — `init/src/loader.rs:368-377` — computes `vaddr_here = page_vaddr + byte` per byte, `continue`s when `vaddr_here < phdr.p_vaddr`, and forms the file offset by `checked_add(vaddr_here - phdr.p_vaddr)` under a comment that `p_offset`/`p_filesz` are untrusted. The extracted copy dropped both mechanisms:

- **Panic prong (checked builds):** for any page-misaligned
  `PT_LOAD` — the normal shape of every non-first segment
  (`p_vaddr & 0xFFF != 0`) — the first mapped page has
  `page_vaddr < p_vaddr`, so `page_vaddr - phdr.p_vaddr` underflows.
  Under `overflow-checks` (dev profile) that is a panic → `[PM] PANIC`
  → `halt()` mid-spawn. Mid-door pm halt is the module's worst failure
  domain: the door is already registered, so the wedge is permanent —
  every later spawn hangs unanswered rather than refused.
- **Release prong:** the wrap recomposes mod 2^64 and the bytes below
  `p_vaddr` in the first page get copied from file range
  `[p_offset - d, p_offset)` (d = `p_vaddr & 0xFFF`) when `p_offset ≥ d`
  — init's loader leaves those bytes zero. For a congruent phdr that
  happens to be what an mmap-style loader produces, but the two loaders
  now disagree, and for a non-congruent phdr (malformed member — the
  pack tar is pm-built today but nothing in `program_preflight`
  validates `p_vaddr ≡ p_offset (mod 4096)` or `p_align`) arbitrary
  unrelated file bytes — ELF header included when `p_offset < d` — land
  in the child's address space silently.

Fix shape: restore the per-byte `vaddr_here < phdr.p_vaddr` skip and
the `checked_add` file-offset derivation; ideally also a congruence
gate at `program_preflight`.

### F-PMINT-2 — Major (latent): `band_base` conflates init-root and pm-root namespaces

`ProcRow.band_base` is the anchor shared by three mechanisms: KILL's
`spawn_pool::band_index_of(row.band_base)` (`spawn_door.rs:878`), the
sweep's mark path, and `proc_table::mark_exited`/`mark_killed` first
live-row match (`proc_table.rs:252`, `:271`). Two producers write it
in **different coordinate systems**:

- `pack::mount` replays proc seeds whose `band_base` values are
  **init-root** slot numbers (`init/src/pm_delegation.rs` records
  `spec.stage_span.base` / agent frame bases — e.g. 342, 465, 704,
  3888).
- `spawn_named` records `band.cnode_slot` (`spawn_door.rs:726`) — a
  **pm-root** pool slot in {3760, 3792, 3824, 3856}.

`band_index_of` (`spawn_pool.rs:195`) is pure pm-root geometry — it
cannot tell which namespace an anchor came from. The comment claims a
service row's boot span maps to `None`; that is true today only by
constant coincidence — and it is a near-miss, not a margin: pm's own
stage span in **init's** root is exactly `3760..3888`
(`pm_delegation.rs:85-88`, "the vacated spawn-pool band"). Had
`spawn_pm` recorded pm's row — one `record_proc` call away — its
seed `band_base = 3760` would resolve to pool band 0, and a KILL on
pm's pid while band 0 held a spawned program would walk the identity
lattice against the **occupant's own** band record:
`pool.is_used(0)` true → `band_dead_status` probes the occupant's live
TCB → `tcb_bind_thread(probe, pool.band_tid(0))` binds to the
occupant's own live tid (the stale-binding test is structurally
invisible — it compares the band to itself) → `tcb_delete` kills the
innocent occupant and `mark_killed` marks pm's seed row. The same
aliasing corrupts `mark_exited`/`mark_killed` whenever two rows share
a `band_base` — first live match wins regardless of which domain the
status belongs to.

Reachability today: disjoint seed set (verified against
`DRIVER_DOMAINS` stage bases + agent bases — none ∈ {3760..3856:32})
makes it latent, but nothing enforces the disjointness — no provenance
bit on the row, no seed-time rejection of pool-band anchors in the
pack replay. Fix shape: a `spawned: bool` provenance field on
`ProcRow` consulted by `op_kill` and the sweep (the KILL lattice
should refuse non-spawned rows by provenance, not by geometry), or
equivalently seed-replay rejection of anchors inside
`SPAWN_POOL_BASE..SPAWN_POOL_LIMIT`.

### F-PMINT-3 — minor: pack.rs seed-bound check can wrap

`pm/src/pack.rs:73`:

```rust
|| 8 + PM_PACK_SEED_WORDS * (n_proc + n_tids) > 512
```

`n_proc`/`n_tids` are u64 fields read from a mapped pack frame —
consumer-side validation of producer data with unchecked `usize`
add+mul. A header carrying counts near 2^64 wraps the product under
the gate; the replay loops then read `seeds.add(i * PM_PACK_SEED_WORDS)`
for i up to those counts — wild u64 reads past the header page →
page-fault → `[PM] PANIC` → halt. The *outcome* stays fail-safe (the
mount runs before registration, so the refusal is clean — just a fault
instead of a typed rejection), and the real producer is structurally
incapable of overflowing (seed tables are fixed-capacity: ≤20+16 rows
⇒ 188 ≤ 512 words — `pm_delegation.rs:283`). But the consumer must
not rely on the producer's bound discipline for its own arithmetic —
the fix is `checked_add`/`checked_mul` on the bound, same posture the
loader takes on phdr fields.

### F-PMINT-4 — minor: `spawn_negotiate_version` accepts inverted windows

`shared/src/spawn_contract.rs:138-147`:

```rust
if client_max < SPAWN_VERSION_MIN || client_min > SPAWN_VERSION_MAX {
    return None;
}
```

The window `[client_min, client_max]` is never validated as a window:
`client_min > client_max` (e.g. min 3, max 1) slips both gates and
returns `Some(client_max)` — an epoch bound to a version below the
caller's own advertised floor. A HELLO responder then runs v1 against
a client that declared it cannot speak v1; every subsequent op
mis-decodes until CLOSE. No cross-domain impact (the mis-negotiating
client alone misbehaves), but the negotiation helper's contract is a
silent lie. Fix shape: `client_min > client_max → None` (or clamp).

### F-PMINT-5 — nit: stale "init-root" geometry docs in spawn_pool

`pm/src/spawn_pool.rs` still documents every constant as an
"init-root slot" (header comments through the constant block,
~:36-95). Post-extraction the pool's 3760..3888 territory is pm-root;
init merely reuses the same numbers for pm's own stage span
(`pm_delegation.rs:82-84`). A reader applying the comments literally
concludes the two namespaces are one — which is exactly the
F-PMINT-2 hazard.

### F-PMINT-6 — nit: `record_tid` writes without `used[index]`

`pm/src/spawn_pool.rs:291-295` writes `tids[index]` unconditionally.
The only caller runs post-acquire so the invariant holds; a future
caller could bind a tid onto a free band, and `op_kill`'s probe would
then treat that tid as the band's live occupant.

### F-PMINT-7 — nit: `record` admits empty/truncated names

`proc_table.rs:121-127`: `record(".elf")` strips to the empty string
and records a valid pid on a zeroed-name row; a seed name with an
interior NUL silently truncates (the pack field is fixed 32 bytes —
`decode_name`'s clean-tail rule has no twin here). Cosmetic against a
trusted producer, but the door's `find_pid`/`LIST` then serve a row
no caller can name.

### F-PMINT-8 — nit: proc-table-full rollback tolerates a live-thread delete and skips the lease report

`spawn_door.rs:726-737`: on `record == 0` the rollback runs
`let _ = tcb_delete(band.tcb_slot)` — the one `let _ =` in the module
applied to a **live, just-started** thread (every other tolerated
delete/revoke targets a proven-dead or empty slot — `reap_dead_band`
:502, `revoke_band` :449-453, `revoke_deposits` :540, `spawn_unwind`
pm_loader.rs:255-261, `pack.rs` :39/:54). A refused delete leaves the
domain running with its band caps revoked and released — a ghost pm
can never name (no row, band reusable). It also skips
`notify_registry_exit(spawn_tid)`, so a rolled-back program that made
a registry call between `tcb_start` and the delete leaves a lease pm
never reports (registry's lazy liveness re-proof covers it — hence
nit, not minor).

### F-PMINT-9 — nit: dead door-thread geometry constants

`SPAWN_DOOR_TCB_SLOT` / `SPAWN_DOOR_STACK_BASE` /
`SPAWN_DOOR_STACK_PAGES` (`spawn_pool.rs:88-95`) describe the init-era
door thread, unreferenced post-extraction under the module's
`#![allow(dead_code)]`. They mint the appearance of a second reserved
slot range beside the live probe slot 944.

## Verified-good invariants (pinned at truth)

- **D-PMREG-1 twin mint holds**: pm's `grant_untyped` bootstrap mint
  is `R|W|G` (`pm_loader.rs:351-368`), matching init's loader
  (`init/src/loader.rs:3186-3201`) — the `created_cap_rights`
  inheritance ceiling is preserved and X|V still drop.
- **Sentinel-name funnel is total**: every proc-row producer funnels
  through `proc_table::record` → `name_field_pull_safe`
  (`proc_table.rs:125`,171-179): bare DONE/ERR words and the whole
  lapse band are refused at mint for door names (`decode_name`,
  spawn_door.rs:396-429) **and** pack-seed replays alike — no
  unguarded producer remains.
- **Per-message deposit hygiene**: `revoke_deposits` revokes
  `min(3, out.caps)` — complete against the kernel's ≤3-cap deposit
  bound — and runs on every refusal arm and loop-top
  (spawn_door.rs:538,581,1032). RUN/RUNV `ArgStage` carries no caps —
  no cap leaks across arg staging.
- **Sweep ordering**: `reap_dead_band` consumes the kernel record via
  pop-on-read `tcb_exit_status` → delete → revoke → mark → tid
  capture → `pool.release` → `notify_registry_exit`
  (spawn_door.rs:496-536,593+). Write-before-publish throughout — pm
  is single-threaded, so no door-epoch/proc-table interleaving exists.
- **Boundedness**: the registration spin (≤64), pack sentinel probe
  (≤1_000_000 yields, bounded), `program_preflight` member search ≤37B
  buffer + `demand+5 ≤ SPAWNED_STAGE_SLOTS` staging bound, pull budget
  `PULL_WORDS_CAP = 120` with a compile-time pull-safety proof sweep
  (spawn_pool.rs:375-400) — all closed-form.
- **Mint rights ceilings**: child self-CNode WRITE-only (slot 0),
  registry endpoint minted WRITE+badge into child slot 96 requiring
  GRANT on pm's source (init delegates W|G —
  `pm_delegation.rs:463-468`), DDENV authored via SCRATCH and mapped
  read-only.
- **Sentinel ordering**: `build_delegation_pack` completes before the
  registry-endpoint sentinel mint, which is the last write in
  `spawn_pm` (`pm_delegation.rs:448-473`) — pm cannot observe a
  provisioned endpoint over an undelivered pack.
- **`let _ =` discipline**: every drop-silently site is a tolerated
  revoke/delete on a proven-dead or empty slot except the
  F-PMINT-8 site.

## §13/ABI

None. Internal audit only — no wire shapes, syscall numbers, or
contract surfaces touched.
