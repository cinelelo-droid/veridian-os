# REVIEW-INTERNAL-TRACK-U-2 — 2026-09-22 (Track U-rev-2)

Second internal adversarial + fidelity gate over the merged track-U work —
the first (`REVIEW-INTERNAL-TRACK-U-2026-09-22.md`, U2..U5) closed REVISE and
its corrective lane landed at `bad0d8e`. This pass covers the three lanes
merged since: **U6** (`5168b1c` — D3_VFS v2 + `D3SessionTable` + tmpfs),
**U7** (`b3db29a` — `user/{fetch,ask,bench}` + `manifest/userland.toml` +
`tools/run-userland-tcg.sh`), **U8** (`36539c7` — pm contract v2
KILL/BUDGET + lifecycle). Method: the merged code was read adversarially
against the R-U rulings and the wire contracts, and every ledgered TCG
claim was reproduced verbatim from the raw logs. Review lane — report,
never fix; no functional code was touched.

**Verdict: REVISE** — 3 major / 6 minor / 7 notes.

The merged steps are individually faithful — the wire shapes are additive
and frozen where they must be, the ERR alphabets are contiguous and
closed, the KILL lattice is exactly the declared one, the authority
narrowing the corrective bought (badge-1 register refusal, no bootstrap
untyped) is still intact, and every ledgered marker line reproduces from
the raw logs. What the steps did not do is carry the *liveness* lesson of
M-U-1 to the binding surfaces they introduced: the pm door epoch and both
D3 session tables bind for life and never revalidate that their bound
owner is still alive. U8 then made death-without-close routine — KILL
terminates a program that consequently can never release its epochs. The
dead-epoch brick on `pm` and the four-leak `sessions-full` on vfs/tmpfs
are the same failure class the corrective already fixed once for pool
bands, now reopened on the door/session surfaces. Separately, R-U-3's
"delegation revisit at U8" produced no wire-level caller gate: any
spawned program can HELLO `pm` and reach the full SPAWN alphabet
(RUN included).

## Findings

### M-U2-1 (major) — the pm door epoch is death-blind: a bound-then-dead requester permanently bricks `pm`

`init/src/spawn_door.rs:546-594` — the epoch state is two locals in the
serve loop:

```
546    let mut bound_tid: u64 = 0;
547    let mut epoch_ver: u64 = 0;
…
568                sc::SPAWN_OP_HELLO => {
…
573                    } else if bound_tid != 0 && bound_tid != sender {
574                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)
…
579                        bound_tid = sender;
…
590                sc::SPAWN_OP_CLOSE => {
591                    if bound_tid != 0 && bound_tid != sender {
592                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)
593                    } else {
594                        bound_tid = 0;
```

`bound_tid` is written at HELLO (579) and cleared at exactly one place —
the CLOSE arm's else branch (594) — which is reachable only from the
bound tid itself (591-592). The door sweeps *bands* (`reap_dead_bands`
at op_run/op_status/op_kill entry, spawn_door.rs:622) but never its own
epoch: there is no liveness probe on `bound_tid`, no lease, no timeout.
A requester that HELLOs and then dies — exits, or is KILLed, which after
U8 is the routine way a spawned program ends — leaves `bound_tid`
pointing at a dead tid forever. Every later HELLO from any other tid
takes the 573 busy arm; CLOSE from any other tid takes 591's busy; the
binding can never be cleared. Since `NEXT_TID` is a monotonic
`fetch_add` (`kernel/src/sched/tcb.rs:432`) the dead tid never aliases a
living caller — the brick is permanent, not a stall.

Reachability is real, not hypothetical: pm is a named registry service;
any domain that can `lookup("pm")` can HELLO it — spawned programs
included (M-U2-3), and the shell itself if it dies mid-command between
`pm_open` and `pm_close`. One dead bound requester kills `run`, `ps`,
`status`, `kill`, `budget` for every client until reboot — including the
band sweep's own entry point, so the pool degrades behind the wall it
was built to protect.

Disposition: correctness hole in the epoch design — needs a corrective
lane (see Exit recommendation).

### M-U2-2 (major) — both D3 session tables are death-blind: four killed/parked clients permanently `sessions-full` the userland filesystem

`shared/src/d3_session.rs` `D3SessionTable` is `[Option<D3Session>; 4]`
(`D3_VFS_MAX_SESSIONS=4`, `shared/src/d3_contract.rs`). A slot frees at
exactly one place: `release(tid)` called from the `D3_OP_CLOSE` arm
(`vfs_server/src/main.rs:493-511`, `tmpfs/src/main.rs:185+`), which
requires the owning tid itself to send the close. No provider probes
owner liveness — there is no tid-liveness door under R-U-6 and none was
added.

Every spawned program that HELLOs a provider and then dies or parks
without closing leaks its session permanently:

- `user/filereader` is the in-tree proof: it HELLOs vfs + tmpfs and
  ends at `user/filereader/src/main.rs:250 park()` — the marker it
  emits is literally `[FR] parking epochs-held vfs+tmpfs`
  (`kernel/logs/track-u6/track-u6-vfs2-tcg.log:3641`). By design it
  holds one slot on each provider forever.
- U8's KILL makes the leak routine rather than designed: `op_kill`
  tears down the band (`TCB_DELETE` → `revoke_band` → `mark_killed` →
  `pool.release` — `init/src/spawn_door.rs:640+`) but nothing notifies
  providers; a killed program's HELLOed sessions are orphaned in place.
  Exit-without-close has the same shape.

Four leaked sessions → `sessions-full` for every later requester. This
is not confined to demos: the shell opens a per-command session for
`ls`/`cat`/`stat`/`tail`/`write`/`rm`/`append`, so at four leaks the
userland filesystem is dead for the shell too — permanently, with no
recovery surface (the un-leaser would need a session to ask for it).
tid monotonicity removes the fd-inheritance vector (a recycled slot can
never re-match a dead tid — checked: `alloc_slot` recycles the THREADS
index at `kernel/src/sched/scheduler.rs:886` but `t.tid` is
per-creation), so this is an availability failure, not a confusion one —
but it is total and irreversible in-band.

Disposition: same corrective class as M-U-1 (dead-band release) but on a
surface where the probe door doesn't exist — needs an explicit contract
amendment (lease/eviction or provider notification), see Exit.

### M-U2-3 (major) — spawned programs are unscoped `pm` clients: the door binds any tid and serves the whole SPAWN alphabet — R-U-3's delegation hole is live on the wire

R-U-3 (ARCH-DECISION-5): "*init-only spawn service*; delegation revisit
at U8." U8 revisited the *operations* (KILL/BUDGET) but never installed a
caller-class boundary: the HELLO arm binds whatever tid calls
(`spawn_door.rs:579 bound_tid = sender`) and no arm checks the caller's
badge, pid, or band. The corrective built the mechanism for exactly this
— `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE=1` minted on spawned programs'
registry EP copies (`init/src/loader.rs:2867-2874`), with the registry
refusing `OP_REGISTER` from `out.badge != 0` (`registry/src/main.rs:89-90`)
— and it stops at the registry; lookup replies still delegate `pm`'s EP
badge-0 to a badged caller, and the pm door reads no badge at all.

A spawned program can therefore `lookup("pm")` → HELLO → reach every
declared op:

- `RUN`: nested spawn — a spawned program mints children through init's
  door, i.e. the delegation R-U-3 deferred; `user-*.elf` lookup +
  `acquire` work for any caller. Two RUNs drain both bands
  (`MAX_SPAWNED_PROGRAMS=2`) → the shell's own `run` gets
  `pool-exhausted`.
- `KILL`: the lattice gates the *target* (`band_index_of` keeps services
  out — verified, `not-spawned` at track-u8.log:2248) but a live spawned
  sibling is a valid target — a spawned program can kill the other
  pool member by pid.
- Epoch squat: HELLO then never CLOSE nor die — every shell pm command
  reads `busy` forever (live version of M-U2-1's brick, no death
  needed). `pm_open`'s bounded retry (`shell/src/main.rs` — LOOKUP_RETRIES)
  then exits; the userland process surface is gone until reboot.

The honest bound would be a caller-class gate the way the registry got
one: the registry already knows the requester's class (`out.badge`); it
mints badge-0 copies for every lookup reply today. This is a real
authority finding — the deferred delegation is reachable by the wire —
classed major because it compounds M-U2-1 (any spawned program, not just
the shell, can brick pm) and because the ruling's revisit produced no
recorded wire decision.

Disposition: wire-level caller gate on `pm` (badge-delegated EPs or
equivalent) — corrective lane.

### m-U2-1 (minor) — `SEEK` cursor semantics diverge between providers: blk/vfs doesn't clamp to the file, tmpfs does

Contract (`shared/src/d3_contract.rs`, A-U6-VFS): the ACK carries the new
cursor "clamped to the file". `send_seek` bounds only
`[0, i64::MAX]` (`crates/veridian-vfs-core/src/block_transport.rs:574-609`)
— `SEEK SET 2^60` on a 56-byte `hello.txt` ACKs the raw offset; tmpfs
clamps `0..=len` (`tmpfs/src/main.rs:474`). Same wire, two behaviors —
a client that relies on the contract's clamp learns the file length on
one provider and garbage on the other. The TCG evidence leg
(`seek-off=256`, track-u6 log:2335) is END-anchored and never exercises
the gap.

Disposition: minor — contract-side clamp parity fix.

### m-U2-2 (minor) — tmpfs fd aliasing across DELETE→CREATE: a stale fd resurrects onto a different file

`fd_get` (`tmpfs/src/main.rs:254-266`) validates `fd < D3_VFS_MAX_FDS`,
`owns_fd`, and `files[f].used` — not that slot `f` still holds the file
the fd was opened on. `DELETE` frees `used`/`len`/`name_len`
(`tmpfs/src/main.rs:480-494`); a later `CREATE` on a new name reuses the
freed slot, and the session's stale fd now resolves to the *new* file —
the "open fds on a deleted file resolve bad-handle" invariant breaks on
slot reuse (DELETE→CREATE→READ-old-fd serves the replacement's bytes).
vfs-on-blk can't hit it (RO, no DELETE) — it's introduced with the write
provider.

Disposition: minor — fd needs a per-file nonce or create/delete epoch
in the fd row.

### m-U2-3 (minor) — tmpfs `D3_VFS_CLOSE` (fd close) replies literal `0`, not `D3_OP_ACK` — the m-U-7 class re-introduced in the new provider

`tmpfs/src/main.rs:399-408` — the fd-close arm ends with a bare `0`
reply word where vfs replies `D3_OP_ACK` (`vfs_server/src/main.rs:604-613`,
the m-U-7 fix). Callers that check for an ACK-class word see 0 —
harmless for the shell's fire-and-forget use, a contract-taxonomy drift
the second provider re-opened.

Disposition: minor — report-not-fix (one-word change on the corrective).

### m-U2-4 (minor) — tmpfs cap-deposit hygiene covers HELLO only — partial m-U-1 regression vs the vfs loop-top blanket

`tmpfs/src/main.rs:169-180`: the serve loop revokes `out[13]` only when
`out[12] > 0` inside the HELLO arm's success path context. Deposits on
any non-HELLO op are never revoked — a CSpace slot leaks per armed
message, the exact class the corrective hoisted to a loop-top blanket on
vfs (`vfs_server/src/main.rs:467-471`, blanket ahead of dispatch). The
tmpfs door is bounded (8 words in/out, claims-free) so the leak is a
slow slot drain, but it re-introduces a closed finding on a new surface.

Disposition: minor — hoist to the loop-top pattern.

### m-U2-5 (minor) — `tools/run-userland-tcg.sh --no-assistant` can never reach `order_pairs=all_honored`

`--no-assistant` correctly skips CHAIN_G/D2 (the ASSIST legs) — but
`ORDER_PAIRS` unconditionally requires
`[D3] vfs registered` → `[ASSIST] WGT_OPEN name=model.gguf`
(tools/run-userland-tcg.sh ORDER_PAIRS table). With the assistant absent
the second marker never exists → the pair is unresolved →
`marker_chains=BROKEN` on a profile whose chains all passed. The
alternate profile's verdict is unreachable, not degraded — the skip and
the pair requirement disagree.

Disposition: minor — the pair should be conditioned on the same flag.

### m-U2-6 (minor) — proc-table-full spawns get `pid=0`: unlisted, unkillable, still consuming a band

`init/src/proc_table.rs:99-117` — `record()` returns `0` at
`PROC_TABLE_MAX=20` and `op_run` ACKs whatever `record` returned, so
past ~11-12 cumulative spawned runs (7-9 static rows + spawned rows,
rows are append-only) a spawned program runs with pid 0: absent from
`ps`, unaddressable by `status`/`kill` (`no-such-pid`), band still held
until the next RUN's sweep reaps it. Bounded and self-limiting, but the
wire gives the requester no signal the record failed — the pid *is* the
failure code.

Disposition: minor — RUN should refuse typed when `record` returns 0
(the ERR alphabet has room: appended codes are the declared pattern).

### n-U2-1 (note) — `spawn_negotiate_version(2, 1)` → `Some(1)`: an inverted (empty) client window negotiates v1

`shared/src/spawn_contract.rs` — the VB1 max-of-intersection gates only
`client_max < MIN` / `client_min > MAX`; `[2,1]` passes both
(`max=1 ≥ 1`, `min=2 ≤ 2`) and returns `Some(client_max=1)`. The
contract text records "an empty window is `unsupported-version`"; the
2-version window admits exactly this one empty-window edge. The assist
twin asserts its refusal (`assist_negotiate_version(3,2)=None`,
`shared/src/assist_contract.rs:320-428`); the spawn one has no
inverted-window pin. Version-downgrade only — wrong input gets v1
service, not privilege — note.

### n-U2-2 (note) — vfs fd-handle `u64::MAX` release-wrap: `fd = u64::MAX` maps to `ERR_IO`, not `bad-handle`

READ gates `sess.owns_fd(idx, out[5] + 1)` (`vfs_server/src/main.rs:~583`);
`out[5] = u64::MAX` wraps to 0 → `contains(&0)` matches an empty fd slot
→ the fd resolves to -1 → `ERR_IO`. `D3_VFS_CLOSE` (`fdv + 1`,
~604-613) has the same wrap. tmpfs bounds `fd < 8` before `owns_fd`
(divergent defense for the same wire). Off-by-wrap, note-class — the
reply is still typed, just the wrong code.

### n-U2-3 (note) — `spawn_pool.rs` doc comments stale post-U6/U8

`init/src/loader/spawn_pool.rs` header still reads free span
"1059..1193" (tmpfs occupies 1130..1199 since U6) and "the shell band
opens at 2000" (shell stage relocated to 3700..3760 at U8 —
`init/src/loader.rs` carries the correct relocation comment). Comments
only, note-class.

### n-U2-4 (note) — runner sidecar `tar_member_count` is always 0

`tools/run-userland-tcg.sh` populates `tar_entries` inside a subshell
build step; the recorded `iter1_tar_member_count=0`
(`kernel/logs/track-u7/track-u7-userland-tcg.cmd.txt:82`) is dead — the
actual tar carried all declared members (all 13 chains fired,
`manifest_member_count=14` is correct). Sidecar-accuracy note.

### n-U2-5 (note) — vfs `OPEN` collapses all provider errors to `NOT_FOUND`

vfs `open_file` path maps any open failure — including `ERR_IO` — to
`D3_VFS_ERR_NOT_FOUND` (`vfs_server/src/main.rs:572`). The marker still
carries the real cause; the wire code misclassifies IO as absence.
Preexisting shape, kept at v2 — note.

### n-U2-6 (note) — shell `stat`/fs-stat discards the typed ERR code

A non-CHUNK STAT reply prints a bare `err` instead of decoding the
alphabet (`cat nosuch` prints `code=5 tag=not-found`; `stat nosuch`
prints `err`). Cosmetic surface inconsistency — note.

### n-U2-7 (note) — the U8 ledger's NEXT-pull carry is slightly understated

Recorded carry: "a NEXT-pull row word misclassifies as ERR/DONE when
its low 32 equal 0x77/0x78 — reachable only by pid 119/120 or a 1-char
`w`/`x` program name". Verified: NEXT serves the raw row word
(`spawn_door.rs` pull arm — `pull.words[pull.cursor]` returned
unwrapped); `pm_pull_words`/`cmd_status` break on `wc == DONE(0x78) ||
wc == ERR(0x77)` (`shell/src/main.rs` `pm_pull_words`). The row is
`[pid, state, name_w0..w3]` (`proc_table.rs:121-134`) so a match needs
pid ∈ {119,120} (unreachable: rows are append-only, `record` fails at
20 — pid can never climb there) **or** a name word whose low-32 is a
single trailing `w`(0x77)/`x`(0x78) byte — i.e. name length 1, 9, 17,
or 25 ending `w`/`x`, not only the recorded 1-char shape. Latent today
(manifest holds no such name); fidelity correction only.

## Row-by-row verdicts (each with verbatim evidence)

### U6 — D3_VFS v2 + multi-requester + tmpfs — VERIFIED, riding the two session-surface findings

Everything the row claims reproduces from
`kernel/logs/track-u6/track-u6-vfs2-tcg.log`:

```
489  [TMPFS] arena bytes=65536 files=8 cap=8192
1490 [SHELL] ls ns=vfs entries=5
1500 [SHELL] ls ns=tmpfs entries=0
1677 AABBCCDD            (byte-verbatim write)
1988 EEFFGGHH            (byte-verbatim append)
2198 [SHELL] write err code=8 tag=read-only        (R-U-4 blk refusal)
2335 [SHELL] tail name=multisector.bin seek-off=256
2542 [FR] bound vfs=1 tmpfs=1                      (multi-requester)
2558 [FR] vfs hello.txt bytes=56                   (concurrent read)
3624 [FR] exhaust write err code=11 at-bytes=8192  (file-too-large)
3640 [FR] exhaust create err code=9 at-count=6     (too-many-files)
3641 [FR] parking epochs-held vfs+tmpfs            (the designed zombie)
4031 [SHELL] ls ns=tmpfs entries=8
4230 [SHELL] cat err code=5 tag=not-found          (post-rm)
```

Sidecar: all 11 chains `present_in_order`, `order_pairs=all_honored`,
`session_err_count=0`, `exit_status=124` designed. Code audit: v1 ops
frozen; `D3_OP_CLOSE` owner-only + idempotent-ACK on dead epochs
(ahead of the find gate, `vfs_server/src/main.rs:493-511`); bind is
idempotent same-tid returning the existing session verbatim
(`d3_session.rs:67-79`); per-session pulls sound (a foreign session's
traffic can't lapse yours); `owns_fd` uses fd-0-as-empty so borrowed fds
across sessions fail `no-session`/not-found — the CLOSE owner-check is
not bypassable; sessions-full is typed and host-pinned
(`u6_vfs2.rs:211` — never wire-exercised, consistent with
`session_err_count=0`); ERR alphabet contiguous 1..=12 on both
providers, code 0 = the v1 untyped sentinel and is never emitted.

Caveats: M-U2-2 (death-blind slots), m-U2-1 (SEEK clamp parity),
m-U2-2 (fd aliasing), m-U2-3 (bare-0 close reply), m-U2-4 (deposit
blanket), n-U2-2 (fd wrap), n-U2-3 (stale comments), n-U2-5/6.

### U7 — demos + manifest + runner — VERIFIED

`kernel/logs/track-u7/track-u7-userland-tcg.log` + sidecar:

```
1598  [FETCH] ns=vfs path=hello.txt bytes=56
1602  [FETCH] exit
9543  [ASK] sid=3
9810  [ASK] emitted=96 bytes=96
9811  [ASK] exit
9882  [BENCH] iters=4096 check=11400714825385622549 tsc=1343760
9883  [BENCH] done / 9884 [BENCH] exit
10271 [SHELL] write err code=8 tag=read-only
10346 no-such-program
10406 [SHELL] cat err code=5 tag=not-found
```

All 13 chains `present_in_order`, `order_pairs=all_honored`, zero
fail-pattern hits, `spawned_run_count=3`, `manifest_member_count=14`,
`exit_status=124` designed. `manifest.py` is a restricted-TOML
fail-closed parser (grammar-documented, no serde, host-only); `members`
mode validates grammar only — roster coverage lives in the `u7_demos.rs`
host re-parse, which is a defensible split (the runner asks only
`members`). Demo authority is the narrowed post-corrective mint
(registry WRITE+badge-1 → `REGISTER_DENIED`, `grant_untyped:false` → no
CDT drain — both verified in code).

Caveats: m-U2-5 (`--no-assistant` unreachable verdict), n-U2-4 (dead
tar count), n-U2-7+`bench`'s unused lookup mint (uniform spec shape).

### U8 — pm v2 KILL/BUDGET + lifecycle — VERIFIED, riding the pm-door majors

`kernel/logs/solo-integration/track-u8.log` + sidecar:

```
2248 not-spawned                  (kill <svc pid> — R-U-3 band gate)
2346 [SPAWN] killed band 1
2348 killed pid=10
2490  pid 10 kill hello           (ps kill row)
2511 spawn bands used=1/2 …region=1065   (occupancy tracked)
2518  untyped watermark: kernel-internal (no init-re…  (R-U-6 named)
2686 no-such-pid                  (status 999)
2764 already-exited               (kill <dead>)
```

All chains + pairs honored, `status_cmd_count=3`, `reaped_band_count=2`,
`exit_status=0`. Code audit: KILL's lattice is exactly
sweep→find_pid→live-check→band_index_of→is_used→dead-probe→checked
`TCB_DELETE`→revoke→`mark_killed`→release→`[SPAWN] killed band N` — the
sweep-first ordering makes KILL-vs-lazy-reap converge (kill-failed is
transient and retry-legal: TCB_DELETE failure modes are
bad-cptr/dead-bound/isolation, all convergent); `band_index_of` requires
exact cnode-slot alignment (`off % STRIDE == 0`,
`init/src/loader/spawn_pool.rs`) — service/agent anchors
(600/704/910/1140/3700…) can never alias the pool; `epoch_ver` gates
KILL/BUDGET typed `unsupported-version` on a v1 epoch (host-pinned; the
wire run negotiates v2 only — pin-only evidence, noted not claimed);
`run`+`kill`+`run` leaks no stage slots (`revoke_band` covers the whole
band); killed-vs-swept ordering and `ALREADY_EXITED` verified verbatim;
the exit-status record is honestly `exited`/`killed` only (no fabricated
code) and the watermark absence is named verbatim per R-U-6 — both are
the honest record, not gaps.

Caveats: M-U2-1 (death-blind epoch), M-U2-3 (ungated callers),
m-U2-6 (pid-0 spawns), n-U2-1 (inverted window), n-U2-7 (carry
understated).

## Cross-cutting refusal-path audit

| Refusal | Verified at |
|---|---|
| `read-only` code 8 on blk CREATE/WRITE/DELETE | vfs_server:696-699 + log 2198/10271 — uniform, R-U-4 holds |
| `not-spawned` on service pid | spawn_pool band_index_of cnode-only + log 2248 |
| `no-such-pid` / `already-exited` / `kill-failed` | proc_table + op_kill lattice + log 2686/2764; kill-failed transient (TCB_DELETE failures converge) |
| `unsupported-version` on v1 epoch v2 ops | epoch_ver<2 arm (638/648) — pinned, wire-unexercised |
| `sessions-full` after 4 | D3SessionTable::bind + u6 pin — wire-unexercised, death-blind (M-U2-2) |
| `no-session` on unbound ops | find-gate both providers — verified |
| `REGISTER_DENIED` on badged caller | registry:89-90 — unforgeable without GRANT |
| No `SYS_DEBUG_*` surface | grep-verified + pinned — R-U-6 holds; watermark named absent |
| `assistant-absent` typed | shell cmd_ask `lookup` failure → "ask: assistant not registered" |
| `unsupported-version` on assist | log 8514 (ASSIST ERR op=50) — window honored |

## Suite honesty

Scoped run this session:
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`
→ **2502 passed / 0 failed / 19 ignored + 19 doctests** — matches the
head commit's claim exactly. Ledger rows record each lane's own base
honestly (U6 2407, U7 2452, U8 2411 — chronological bases, no
inflation). No `track_u_rev2` pins added — the lane found no new
structural invariant worth pinning that the existing u5/u6/u8 pin sets
don't already cover (the dead-epoch/dead-session surfaces are behavioral,
not pin-checkable shapes); convention did not require a pins file.

## Diff hygiene

Additive-only on the wire: v1 op alphabets frozen on both contracts;
v2 ops appended past the reply alphabet per the contract's own
amendment rule; `u_rev.rs`/`u5_spawn.rs` pin updates are honest
restatements (VERSION→2 window, release paths 2→3, V2 disjointness) —
verified in the U8 diff, no pin loosened to pass. Shell staging
relocation carries its own slot-map justification. `userland_rt` mem
libcalls verified correct (memmove backward-on-overlap; bcmp==memcmp).
Zero functional edits in this lane.

## Evidence reproduction (the greps, verbatim)

```
# U6 — kernel/logs/track-u6/track-u6-vfs2-tcg.log
489  [TMPFS] arena bytes=65536 files=8 cap=8192
2198 [SHELL] write err code=8 tag=read-only
2335 [SHELL] tail name=multisector.bin seek-off=256
2542 [FR] bound vfs=1 tmpfs=1 / 2558 [FR] vfs hello.txt bytes=56
3624 [FR] exhaust write err code=11 at-bytes=8192
3640 [FR] exhaust create err code=9 at-count=6
3641 [FR] parking epochs-held vfs+tmpfs
4031 [SHELL] ls ns=tmpfs entries=8 / 4230 cat err code=5 tag=not-found
sidecar: chains A/R/B/V/G/C/P/X/T/F/S all present_in_order,
         order_pairs=all_honored, session_err_count=0

# U7 — kernel/logs/track-u7/track-u7-userland-tcg.log
1598 [FETCH] ns=vfs path=hello.txt bytes=56
9810 [ASK] emitted=96 bytes=96
9882 [BENCH] iters=4096 check=11400714825385622549
10271 write err code=8 tag=read-only / 10346 no-such-program / 10406 code=5 tag=not-found
sidecar: 13 chains present_in_order, order_pairs=all_honored,
         spawned_run_count=3, manifest_member_count=14, exit 124 designed

# U8 — kernel/logs/solo-integration/track-u8.log
2248 not-spawned / 2346 [SPAWN] killed band 1 / 2348 killed pid=10
2490 pid 10 kill hello / 2511 bands used=1/2 / 2518 untyped watermark
2686 no-such-pid / 2764 already-exited / 1336 pid 7 exit bye
sidecar: chains all present_in_order, order_pairs=all_honored,
         reaped_band_count=2, status_cmd_count=3, exit_status=0
```

## Exit recommendation

**REVISE.** Corrective scope, precisely:

1. **pm caller-class gate (M-U2-3)** — extend the corrective's own
   badge mechanism one hop: registry lookup replies mint service-EP
   copies carrying the requester's class badge (badge-1 for badged
   callers — the registry already reads `out.badge`), and the pm door
   refuses non-lookup SPAWN ops from a badged caller. That closes
   RUN/KILL/epoch-squat for spawned programs while leaving
   services/shell untouched.
2. **pm dead-epoch recovery (M-U2-1)** — revalidate `bound_tid`
   liveness on the busy path: a HELLO arriving while bound to a dead
   tid should reap the epoch the way `reap_dead_bands` reaps bands
   (the door owns the pool TCB slots for spawned requesters; a bound
   tid outside the pool needs the architect's shape — same-priority
   probe or a declared residual for the service-death case).
3. **D3 session liveness (M-U2-2)** — contract amendment, architect's
   call between: (a) bounded-idle session lease with eviction at
   `sessions-full` (parked-but-live sessions become a declared
   casualty), or (b) pm-door→provider reap notification on
   KILL/sweep (new provider op or registry-mediated). Either way the
   4-slot leak needs a release path that doesn't require the dead
   owner.
4. **Minors, report-not-fix but named for the same lane**: SEEK
   clamp-to-file parity on blk/vfs; tmpfs fd aliasing (per-file nonce
   in the fd row); tmpfs `D3_VFS_CLOSE`→`D3_OP_ACK`; tmpfs deposit
   blanket hoisted to loop-top; runner `ORDER_PAIRS` conditioned on
   the assistant flag; RUN refusal when `record()` returns 0.
5. Nits are ledger-fidelity/comment drift — no code required; fold
   the n-U2-7 carry correction into the next pull-hazard fix.
