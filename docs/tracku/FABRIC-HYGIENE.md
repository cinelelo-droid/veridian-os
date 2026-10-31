# FABRIC-HYGIENE — the Wave C hygiene tail (Track U wave C, C2)

Lane `feat/fabric-hygiene` · commits `fabric-hygiene: ×N` · base
`hoplite/parion-f1e092d0` tip at lane start.

Closes `docs/plans/PLAN-TRACKU-NEXT.md` §Wave C → C2: three fabric
bounds re-derived against measured truth at the merged tip — tmpfs's
arena, pm BUDGET's accounting surface, and the registry's row bound
under the merged death-lease shape. Per-item verdict:
**measured-and-kept / still-impossible-with-reason /
measured-and-kept**. Zero production bytes moved; the pins in
`r_fabric_hygiene.rs` bind the measurements and the impossibility
proof so the bounds are evidence, not folklore.

## C2.1 — tmpfs bounds: measured, kept at 8 files / 64 KiB

`tmpfs/src/main.rs` today: `TMPFS_MAX_FILES = 8`,
`TMPFS_ARENA_BYTES = 64 KiB`, `TMPFS_FILE_CAP = ARENA / MAX_FILES =
8 KiB` — a dedicated slice per file, demand structural (64 KiB bss
inside the domain's own address space), the ninth CREATE is the typed
`too-many-files`.

### The measurement

Two demand classes were counted across the initramfs members and the
`tools/run-*-tcg.sh` scripted corpus:

**Organic demand** (what the fabric needs to function):

- the **assistant** persists transcripts through ordinary tmpfs
  writes — `assist_history_<sid>` files in its own namespace, bounded
  by `MAX_HISTORY_FILES = 4` with reclaim-oldest-own semantics
  (M-G3-1: a new sid's persist deletes the oldest own file first, so
  the domain can never exhaust tmpfs for the rest of the boot). Its
  T20 legs add `t20probe` + `t20pad0..2` transiently.
- the **shell** is the only other writer: `run-userland-tcg`'s
  `tmp:hello.tmp` (8 B), and per-run fixtures the u26 runner
  documents as a **live foreign footprint ≤3** (each `tmp:rc*`
  fixture is `rm`'d after its source run).
- measured in-run census: u15's `df tmpfs` leg reports
  `slots=3/8 bytes=193/65536` mid-session.
- organic live peak: **≤7 files** (4 assistant + ≤3 shell),
  **≤193 B observed**, per-file organic writes ≤ a few hundred bytes.

**Bound-probing demand** (evidence legs that exist *because* the
bound exists):

- `user/filereader`: `tmpfs_exhaust_file` saturates `fr_big.tmp` to
  the per-file cap (the `file-too-large` refusal lands at exactly
  8192 B written); `tmpfs_exhaust_slots` CREATEs `fr_1..fr_8.tmp`
  expecting `too-many-files` at the seventh (hello.tmp + fr_big.tmp
  already resident → 8/8).
- `run-u13/u14`: the "tmpfs fill to 8 slots → the 9th `write`/`cp`/
  `mv` all earn `too-many-files`" leg; `cp model.gguf tmp:big.tmp`
  earns `file-too-large` before CREATE (the STAT'd 1.18 MB > the
  8 KiB slice).
- `run-u26`: the assistant's T20 namespace lattice needs the table
  to hold exactly `4 own + t20probe + 3 pads = 8` — the runner's own
  comment budgets to the bound.
- per-file ceiling: the largest *legitimate* single-file write in
  the system is the assistant transcript,
  `ASSIST_MAX_TRANSCRIPT_BYTES = 8192` — **equal to
  `TMPFS_FILE_CAP` to the byte**, plus the 8 B `XSCR_HDR` inside it.
  fr_big.tmp's saturation reaches the same 8192.

### Verdict: keep 8 / 64 KiB — measured, not arbitrary

The ×2-headroom convention prices *organic* need: ≤7 live files and
≤8192 B/file are already inside 8 files / 8 KiB-file / 64 KiB. What
would break under a raise is not demand but *evidence*: three runner
corpora calibrate their typed-refusal legs to exactly 8 slots and the
8 KiB slice — a 16-file arena would land `slots-no-refusal` where
`too-many-files` is the committed transcript, and double a claims-free
domain's bss to 128 KiB for a need nobody measured. The bound is the
tested interface; it stays, now with the demand pinned
(`r_fabric_hygiene::tmpfs_bounds_measured`).

## C2.2 — pm BUDGET: still impossible — the surface was re-surveyed

R-U-6 named it and this lane re-checked it at merged truth: **there is
still no init-readable untyped watermark.** Precisely:

- The state that *is* pressure lives at
  `kernel/src/cap/untyped.rs` `UntypedMemory.watermark` — a
  `pub(crate)` field on the capability object, monotonically advanced
  by `SYS_RETYPE` and reachable only inside the kernel's cap
  resolution. The syscall alphabet (`SYS_0..=80` in
  `shared/src/syscall_abi.rs`) contains **no query op** — retype is
  write-only, `SYS_CNODE_*` are copy/mint/move/revoke, the telemetry
  page carries counters (`context_switches`, `syscall_count`,
  `page_faults`, `cpu_ticks`) and the inventory page is a static boot
  publication (INV-DD-14: "no query syscall" by design).
- Init-side accounting cannot substitute: `CPTR_BOOTSTRAP_UNTYPED`
  (the shared 4 MiB `BOOTSTRAP_UNTYPED_ORDER` pool) is minted with
  `CapRights::ALL` into **every `grant_untyped: true` domain spec**
  (10 of the 11 `DRIVER_DOMAINS` rows) — and domains draw on it
  themselves (tmpfs's one-time `retype` of its
  `DOMAIN_SERVICE_PROBE_TCB_SLOT` scratch TCB). The watermark is
  per-*object*, moved by writers init never observes; an init-side
  ledger would silently undercount. Spawned programs hold no retype
  authority at all (`grant_untyped: false`, M-U-2b) — that bound
  keeps the program class honest but cannot help with the service
  class.
- What BUDGET honestly serves, unchanged: band occupancy — the
  totals row `[max, live, stride, stage_slots, base, limit]` plus
  per-band `[index, used, cnode, tcb, stage_base, stage_limit]`.
  That *is* the real pressure surface: G10's measured disposition
  bound spawns on init-root band territory (4 × 32 at 3760..3888),
  not on untyped bytes (~484/2048 CDT sustained; untyped headroom is
  not the binding constraint).

**Path to real pressure** (deliberately not taken): a kernel read
surface — a `SYS_*` untyped query or a cap read-back — is a §13
frozen-ABI amendment, outside this lane's "no ABI expected" scope and
not justified by any measured need (the band figure is the binding
one). `SPAWN_OP_BUDGET`'s wire text already names the limit verbatim;
the pin (`budget_still_has_no_untyped_surface`) locks the
impossibility: no `SYS_*UNTYPED*`/`SYS_*QUERY*` symbol exists, the
watermark stays `pub(crate)`, and the shared-mint writer census stays
honest.

## C2.3 — registry rows under the death-lease shape: kept at 32

`MAX_SERVICES = 32` pre-dates the lease machinery
(`registry-lease` + `registry-lease-r1-corr` merged). The audit
question: does a table past 32 rows behave under tombstones?

### Mechanism audit — the table is count-relative end to end

Every path binds `count`, never the literal 32:

- `register` gates `count >= MAX_SERVICES`; `release` swap-removes
  (`services[i] = services[count - 1]`); `lookup` and
  `tombstone_index` scan `0..count`; `sweep_dead` (capacity leg,
  probe-armed only) is one bounded pass over `count`; `sweep_bounded`
  is `≤ SWEEP_BUDGET = 4` probes per mutating op with tombstones
  stepped over *without* spending a probe.
- Tombstones are index-stable rows: a dead owner's `(name, scope)`
  persists, LOOKUP answers `NOT_FOUND` in place, a same-name claim
  reclaims in place (consuming **no** slot), and capacity pressure
  drains tombstones *before* probing live rows — so a saturated table
  of dead leases can never permanently refuse a fresh name.
- The only invariants that mention the number are
  `SWEEP_BUDGET < MAX_SERVICES` (the lazy leg stays strictly below a
  full pass) and the drain bound `⌈MAX_SERVICES / SWEEP_BUDGET⌉`
  mutating ops — both scale.

### Measured need

The writer class is closed: `REGISTER` is badge-0 only
(kernel-written `out.badge`; spawned programs carry the badged
lookup-scoped mint → `REGISTER_DENIED`), so programs can never add a
row. The full-fabric name set is **≤8**: the six service specs
(`blk`, `assistant`, `vfs`, `console`, `tmpfs`, `shell`), `pm` (the
spawn door's self-register), and `llm_agent` (agent-profile only).
Tombstone backlog is bounded by distinct dead-owned names — same ≤8 —
for a worst-case table pressure of ≈16, already **2×** under 32.

### Verdict: keep 32 — the growth path is documented, not taken

A raise is mechanical (every site is `count`-relative; the only
literal pins to re-aim are `r_u2`'s `const MAX_SERVICES: usize = 32;`
and `r_v_audit1`'s flat-form census) but aspirational, not measured —
the honest-bound doctrine applies to growth too. If a real ninth
name class ever lands (e.g. a second user-facing service family),
the lift is one const + the two pin re-aims, and the lease machinery
needs nothing else. Pinned at `registry_bound_is_count_relative`
(including the closed-writer census).

## Deliverables

- This doc; `kernel/tests/r01a-host/src/r_fabric_hygiene.rs` (4 pin
  tests); `| fabric-hygiene |` TRACK-U END row; sidecar
  `kernel/logs/solo-integration/fabric-hygiene.cmd.txt`; MODS/ROWS
  admits + END decl in `kernel/tests/r01a-host/src/lib.rs`
  (`Re-aim (fabric-hygiene)` marks).
- ABI: none — no wire op, syscall, or frozen constant moved; the
  §13 check stays PASS.
