# AUDIT-VFS-SERVER — hostile audit of `vfs_server` (the VFS service domain)

Lane: `audit/vfs-server` · Base: `0ec1ac02` (`origin/hoplite/parion-f1e092d0`)
Scope: `vfs_server` as a unit — `src/main.rs` (1241 LoC, the crate's only
source file): the two boot arms (`agent_boot` mailbox transport +
`domain_boot` registry lookup → HELLO → mount → `register_vfs` → door
serve), the `serve` reply-bound loop (per-message deposit-revoke, the
`sess.bind`/`bound_tid`-sweep/`release` admission arm, `D3_OP_CLOSE`
teardown), `serve_op`'s whole op alphabet (NEXT/OPEN/READ/READ_BULK/
VFS_CLOSE/LS/STAT/SEEK + the read-only write-class refusal + unknown-op),
the NEXT pull machinery over `SESS_STAGE`, the registry legs
(`lookup_service`/`register_vfs`), the provider transport closures
(`domain_read_range`/`domain_write_range`/`provider_read_range`/
`provider_write_range`), `reply_one`, `call_deadline`, and the mailbox
legs (`mbx_post`/`mbx_wait_rsp`/`mbx_call`). Cross-checks:
`shared/src/d3_session.rs` (the session table), `shared/src/
d3_contract.rs` (the wire constants/ERR alphabet/`d3_wire_name_ok`),
`crates/veridian-vfs-core` (`fd_table`/`client`/`block_transport` — the
in-process VfsClient the door wraps), `kernel/src/syscall/{mod,helpers}.rs`
(SYS_TCB_BIND_THREAD's isolation + rebind gates), `init/src/loader.rs`
(the domain bootstrap Untyped's R|W|G rights ceiling).

**Verdict: 0 critical / 1 Major / 2 minor / 11 nit.** The hot read path
is honest — every op arm carries a declared-length gate, the fd word is
bounded *before* the `+1` token arithmetic, names refuse interior-NUL and
sentinel-shaped words, the pull cursor can never underflow its stage, and
the RO mount types its write refusals. The defects live in the *cold*
surface: the U-corr2 sessions-full sweep reaps LIVE sessions because it
reads a cross-root-authority refusal as death, OPEN mints wire-dead
handles whenever the global fd table hands out a slot ≥ 8, and both
provider write legs over-read `data` when the length isn't 48-aligned.

## Surfaces

| Surface | Mechanism read | Result |
|---|---|---|
| `_start` / `ENTRY_RDI` (main.rs:108-129) | strong `_start` wins over the crate's weak one; DDENV-zero corroborate picks the domain arm | clean (A-AURT-4 class repaired: `call`, not `jmp`) |
| `domain_boot` (265-327) | OP_LOOKUP len-5 retry ×4096 → HELLO → `mount_and_serve` bounded recursion (`tries_left`) → `register_vfs` retry ×8 → `serve` | clean; `register_vfs` retry is honest (re-REGISTER degrades to NAME_TAKEN — LOOKUP takes first hit, no dup row) |
| `serve` deposit-revoke (505-508) | `out[12] > 0` → revoke `out[13]` + `out[13+i]` for `i < out[12].min(3)` before dispatch | clean — m-U-1 bound held on the serve leg only (A-AVS-8: not on the lookup leg) |
| HELLO admission + sweep (519-567) | `sess.bind(tid)` → on `Err(SESSIONS_FULL)` + `probe_armed`, `tcb_bind_thread(PROBE_SLOT, bound_tid).is_err()` ⇒ `sess.release` + close fds + stage clear | **F-AVS-1** — the probe conflates authority refusal with death; every cross-root client tid fails the kernel's REVOKE gate on an R|W|G scratch |
| `D3_OP_CLOSE` (577-595) | `sess.find(tid)` → release + `client.close` each token + `SESS_STAGE[idx].fill(0)`; idempotent on dead epoch | clean (m-U-6 stage-clear verified); `let _ =` close tolerances noted A-AVS-6 |
| session gate (597-604) | every non-HELLO/CLOSE op resolves `sess.find(tid)` → `no-session` before `serve_op` | clean — no foreign-tid reach |
| declared-length gates (638-648) | `out[2]` (sender-declared `1+extra_words`) per-arm minima: NEXT/LS 1, VFS_CLOSE 2, READ/BULK 3, SEEK 4, name ops 5, WRITE 8 — ahead of the read-only arm | clean — F-VFS-1-1 shape held, refusal precedes read-only |
| NEXT pull (651-672) | `sess.pull_next` → `take=(len-off).min(8)` slice `stage[off..off+take]`, zero-pad tail | clean — `arm_pull` clamps ≤ 4096 = stage width; no underflow (`off < len` guard) |
| OPEN (662-690) | name interior-NUL refusal → `client.open(READ)` → `add_fd(fd.0+1)` → raw `fd.0` reply | **F-AVS-2** — `fd.0` is the GLOBAL fd_table slot; ≥8 mints a wire-dead handle |
| READ / READ_BULK (692-760) | `out[6]==0`→malformed; `out[5]>=8 \|\| !owns_fd(+1)`→bad-handle; `min(len, 512)`/`min(len, 4096)` stage clamp; `arm_pull(bytes)` | clean (A-V1-2 bound order held) |
| VFS_CLOSE fd (762-770) | same fd bound → `client.close` + `sess.drop_fd` → ACK | A-AVS-6 — `let _ =` drops token unconditionally on transport close failure |
| LS (776-825) | per-entry `d3_wire_len_ok(size)` + `d3_wire_name_ok(&nw)` request-level refusals; `wlen+48 > 4096` → break; `arm_pull(wlen)` | clean (F-VFS-REV-1-M2 / R-VFS2-REV-1-1 held); A-AVS-13 silent clip |
| STAT (827-853) | name refusal → `entry_by_name` → [size, TYPE_FILE] 16B stage, `d3_wire_len_ok` first | clean |
| SEEK (855-908) | fd bound; whence ∈ {SET,CUR,END} else malformed; `out[7] as i64`; post-seek `client.stat` re-clamp; `d3_vfs_val(ACK, off)` = `off << 32` | A-AVS-4 (payload truncates ≥2³²) + A-AVS-5 (post-seek legs dead under the transport's own clamp) |
| CREATE/WRITE/DELETE (912-917) | typed `read-only` — the blk mount is RO forever (R-U-4) | clean |
| `_` arm (918-921) | typed `unknown-op`; `D3_VFS_ATTR` (0x4B) has no arm → unknown-op | clean — contract-sanctioned (the RO blk provider carries no attr surface); the tmpfs exec bit lives provider-side, not on this door (see Gaps) |
| `lookup_service` / `register_vfs` (360-424) | len-5 wires; lookup gates `words[0]==0 && extra_caps_count>0`; register deposits Endpoint+ALL badge-0; deadline-armed + bounded | A-AVS-8 — lookup leg drops deposits on non-success replies |
| `domain_read_range` (968-1028) | `checked_mul(512)` extent (F-C3C-2); drains the full NEXT stream even past `buf` (cursor honesty); sentinel words terminate-and-retry (F-D3-A-2 documented) | clean |
| `domain_write_range` / `provider_write_range` (1029-1069, 1200-1235) | `len % 512 == 0` gate; 48B chunk stride copying `data[base..base+8]` per word | **F-AVS-3** — tail word over-reads OOB when `len % 48 != 0`; latent under the RO mount |
| `provider_read_range` (1175-1198) | `off > buf.len()` refuse; `min(48, len-off)` copy `bytes_here/8` words | A-AVS-11 — `off == len` ACKs zero-progress forever (provider honesty); tail is always word-aligned (buf.len() ≡ 0 mod 8) |
| `reply_one` (927-948) | SYS_REPLY_RECV r15=0 unarmed; return feeds `w0` directly | A-AVS-9 — a failed reply_recv re-dispatches the *previous* `out` |
| `probe_armed` (490-496) | one-shot retype of the scratch TCB | A-AVS-10 — a transient retype failure permanently disables the sweep |
| `mbx_wait_rsp`/`mbx_call` (1149-1173) | unbounded `wait`/`got==MAX` yield spin; no retry ceiling | A-AVS-12 — documented decay workaround |
| badge `out[3]` | never read — no privileged ops exist on this door | clean (verified absence) |

## Findings

| ID | Sev | Surface | Defect |
|---|---|---|---|
| F-AVS-1 | M | sessions-full sweep (main.rs:533-558) | `tcb_bind_thread(...).is_err()` reads a cross-root authority refusal as death — every live session is reaped on a full-table HELLO |
| F-AVS-2 | m | OPEN arm (main.rs:679-690) vs fd gates (:704/:738/:762/:858) | global fd_table slot ≥ 8 mints a handle the wire can never name — OPEN replies success on a dead fd |
| F-AVS-3 | m, latent | `domain_write_range` (:1041) + `provider_write_range` (:1212) | `data[base..base + 8]` over-reads/panics when `len % 48 != 0`; the `% 512` gate is the wrong modulus |

### F-AVS-1 (M) — the sessions-full sweep reaps LIVE sessions

**Stream** `D3_VFS_HELLO` on the service door with all 4 session slots
bound. **Reach** the domain arm — every requester past the fourth (the
contract's own shape: shell + a spawned program + assistant + one spare —
main.rs:447-449). **Bound** bounded loop, bounded release; the verdict is
what's wrong.

When `sess.bind(tid)` returns `Err(D3_VFS_ERR_SESSIONS_FULL)`, the sweep
probes each bound session's tid for death before refusing
(:533-558, the U-corr2 / M-U2-2 mitigation: "a PROVEN-dead tid's session
is released... a parked-but-alive holder is a legitimate lease"). The
proof is `tcb_bind_thread(DOMAIN_SERVICE_PROBE_TCB_SLOT, dead_tid)
.is_err()` — a fresh scratch TCB retyped once at serve start
(:490-496, `probe_armed`) is bound to the candidate tid; `is_err()` ⇒
"dead" ⇒ `sess.release(idx)` + every owned fd closed + the staged pull
zeroed.

The kernel's `SYS_TCB_BIND_THREAD` (kernel/src/syscall/mod.rs:~1684-1724)
runs `ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)`
(helpers.rs:252-262): a bind to a thread in **another CSpace root**
requires the TCB cap to carry `CapRights::REVOKE` —
"target thread outside caller CSpace root (REVOKE right required for
cross-root control)". Every session holder is another domain's thread —
the door exists to serve them — so every live probe needs REVOKE on the
scratch. The scratch TCB is minted from the domain bootstrap Untyped,
which init mints at exactly `R|W|G` — "R|W|G is the least-privilege
ceiling the delegated retype pattern needs; X|V remain dropped"
(init/src/loader.rs:3199-3203) — and `retype_into_slot` children inherit
the source's rights verbatim. The scratch can never carry REVOKE, so
every cross-root probe returns `u64::MAX` ⇒ `.is_err()` ⇒ the LIVE
session is reaped. A second kill mechanism sits one gate deeper: even
same-root, binding a second distinct tid over an already-bound scratch
needs REVOKE — "TCB object already bound; REVOKE right required to
rebind" (mod.rs:1724) — so at most one probe could ever answer "alive"
even if the rights appeared.

Net effect: a sessions-full HELLO does not refuse — it releases **all
four** bound sessions (fds closed at the transport, armed pulls lapsed,
stages zeroed), then binds the newcomer. `is_err()` conflates
"tid proven absent" (`thread_idx_by_tid` → None → MAX) with "probe
lacks authority" (isolation → MAX); the kernel collapses both to the
same return word, so the sweep cannot distinguish them at all — the
dead-proof never exists on this arm. The fix shape: stop using TCB
bind as the liveness oracle (a tid-existence oracle that doesn't
require cross-root authority — the pm-internals arm reached the same
verdict and moved to a snapshot oracle), or don't sweep at all.

### F-AVS-2 (m) — OPEN mints handles the wire can never name

**Stream** `D3_VFS_OPEN`. **Reach** any tree state where ≥8 fds are open
across all sessions (4 sessions × 8-wire-fds ≪ the transport's
`D1_MAX_OPEN_HANDLES = 16` and fd_table's `MAX_FD_COUNT = 64`).
**Bound** typed refusal exists (`TOO_MANY_FDS`); it's applied to the
wrong counter.

The OPEN arm hands the session `fd.0 as u64 + 1` (:679) and replies the
raw `fd.0` (:681). `fd.0` is the lowest-free slot of the crate-global
`FileDescriptorTable` shared by every session
(crates/veridian-vfs-core/src/fd_table.rs:530-545 — `allocate` scans
slots 0..63 lowest-first, bound only by the transport's 16-handle cap).
Every op arm gates the wire fd at `out[5] >= D3_VFS_MAX_FDS` — the
contract's per-session bound of **8** (d3_contract.rs:327). A
`fd.0 ∈ 8..15` is stored as token 9..16 and reported to the client as a
successful open, but READ/READ_BULK/CLOSE/SEEK all refuse it
`bad-handle` — and CLOSE refuses it too, so the dead handle survives
until session teardown (the CLOSE-session arm frees it at :583). Two
multiplied surfaces: a client holding fd 8..15 has an fd it can never
use or close; and earlier sessions' fds eat later sessions' wire
namespace — session B's third OPEN can mint fd 9 while session B's own
count is 3. The fix shape: refuse (`TOO_MANY_FDS` + `client.close`) when
the transport returns `fd.0 >= D3_VFS_MAX_FDS`, or give the wire a
per-session handle indirection (the session table already owns the token
map — the wire fd could be session-local, not transport-global).

### F-AVS-3 (m, latent) — both write legs over-read `data` past a 48-unaligned tail

**Stream** the provider write path (`send_write` → `write_sectors` →
`domain_write_range` on the domain arm / `provider_write_range` on the
mailbox arm). **Reach** latent today — the mounted provider is read-only
and the door types CREATE/WRITE/DELETE refusals; the legs are live code
wired to the transport's write side, reachable the moment a writable
mount exists. **Bound** `data.len() % 512 == 0` gate — the wrong modulus.

Both legs stream `data` in `D3_CHUNK_BYTES` = 48 chunks
(`D3_CHUNK_DATA_WORDS` = 6 words): `while off < data.len() { ... off +=
48 }`, and the inner word loop copies `data[base..base + 8]` for
`base = off + i*8`, i ∈ 0..6 (domain :1030-1056; provider :1201-1219).
For `len = 512`: the loop reaches `off = 480`, and `i = 5` slices
`data[520..528]` — past the 512 end → **panic** (slice OOB). The loop
terminates cleanly only when `len` is a multiple of
lcm(512, 48) = 1536; every other admitted length panics at its tail. And
even where it doesn't panic, the 48-byte chunks stride across sector
boundaries — `off = 480` covers bytes 480..528, i.e. the last 32 bytes
of sector `lba` and the first 16 of `lba+1`, sent to the provider as
`[STORE_CHUNK, lba, 480, ...]` — a chunk whose `lba` label describes
only its leading sector. The fix shape: bound the copy at
`min(48, len - off)` with zero-padding of the tail word, or gate on the
stride (`len % 48 == 0`) — either side, but the `% 512` gate as written
admits the panic.

## Notes (nit)

- **A-AVS-4** — the SEEK reply packs `d3_vfs_val(D3_OP_ACK, new_off)` =
  `ACK | off << 32` (:880/:887/:894): an offset ≥ 2³² silently truncates
  on the wire. `byte_len` is image-declared `u64` and mount validates
  overlap/arithmetic, not device capacity — a crafted image mints a
  wrapped offset reply.
- **A-AVS-5** — the post-seek `client.stat` re-clamp (:877-887) and the
  `InvalidInput → stat → seek(0)` leg (:891-904) are dead under the
  transport's own i128 `0..=byte_len` clamp (block_transport.rs:604-620,
  the A-V1-3 fix). SEEK pays a stat round-trip per call for an arm the
  transport already guarantees.
- **A-AVS-6** — `D3_VFS_CLOSE` runs `let _ = client.close(...)` then
  drops the session token unconditionally (:766): a failed transport
  close leaks the handle until session teardown (self-heals at the
  `D3_OP_CLOSE` arm — bounded).
- **A-AVS-7** — sessions carry no idle/lease expiry: four live holders
  pin the door forever (the sweep only ever intends proven-dead reaps —
  F-AVS-1 makes it do the opposite). Session-squat starvation by
  construction.
- **A-AVS-8** — `lookup_service` (:362-379) never revokes
  `out.cap_slots` on non-success replies — a registry that deposits on
  a refused lookup leaks one mint per iteration (≤4096). Today the
  registry deposits only on success; the serve loop's m-U-1 discipline
  isn't applied on this leg.
- **A-AVS-9** — `reply_one`'s return feeds `w0` straight into dispatch
  (:598): a `u64::MAX` reply_recv failure re-matches on the *previous*
  `out`, lapses that session's pull (`serve_op`: `op != NEXT` →
  `lapse_pull`), and answers unknown-op — a transport failure
  masquerading as a delivered message.
- **A-AVS-10** — `probe_armed` is a one-shot (:490-496): a transient
  retype failure at serve start permanently disables the dead-holder
  sweep — conservative, but silent and never retried.
- **A-AVS-11** — `provider_read_range` gates `off > buf.len()`
  (:1186): `off == len` yields `bytes_here = 0`, ACKs, and spins on a
  stuck-offset provider stream (provider honesty is the terminator —
  the documented pull class, but the `>`/`>=` boundary is the honest
  one).
- **A-AVS-12** — the agent arm's `mbx_wait_rsp` (:1149-1167) spins
  unbounded on `got == MAX` / `got & 1 == 0`: a non-posting mailbox
  wedges the arm (documented decay workaround; no retry ceiling).
- **A-AVS-13** — LS truncation is silent (:787): entries past
  ⌊4096/48⌋ = 85 rows clip mid-listing with no more-flag; a client
  cannot distinguish complete from clipped (in-contract today — VRD1FS
  ≤ 6, tmpfs ≤ 8 — the comment says so).
- **A-AVS-14** — the `tcb_bind_thread`-as-death-oracle idiom is shared
  verbatim: tmpfs:252-262, pm/spawn_door.rs:934/:1089, registry:221.
  F-AVS-1's mechanism likely infects every sibling sweep — the
  corrective should audit the class, not just this instance.

## Verified-good (pinned at truth)

- Per-message deposit-revoke runs *before* dispatch on every arm and is
  bounded at the wire's 3 slots (`out[12].min(3)`, :505-508) — m-U-1.
- The declared-length gates precede every armed arm **and** the
  read-only refusal (:638-648) — F-VFS-1-1's ordering held; a
  declared-short WRITE is `malformed`, never `read-only` on phantom
  args.
- The fd word is bounded *before* the `+1` token arithmetic
  (`out[5] >= 8 || !owns_fd(idx, out[5]+1)` — A-V1-2) at all four sites;
  `u64::MAX` can't wrap to the 0 sentinel.
- `d3_wire_name_ok` refuses interior-NUL/control/`/`/`:`/`..`/whitespace
  and sentinel words on OPEN/STAT names *and* LS dirent names;
  `d3_wire_len_ok` refuses sentinel-shaped sizes before staging —
  F-VFS-REV-1-M2 / R-VFS2-REV-1-1 held at request level.
- The pull machinery cannot underflow or overrun its stage: `arm_pull`
  clamps `pull_len ≤ 4096` (the stage width), `pull_next` iterates only
  `off < len`, and the NEXT tail is zero-padded, not residue (F-D3-A-5).
- Session isolation is `find(tid)` on every op; teardown clears the
  stage (m-U-6) and `owns_fd` makes a foreign session's fd unusable —
  the wire namespace is per-session even though the transport namespace
  is global.
- The badge word (`out[3]`) is never read: no privileged op exists on
  this door, so no badge check is owed. The kernel fills all 16 words of
  `RecvOutput` per delivery — no stale-word reads.
- `domain_read_range`'s extent is `checked_mul(512)` (F-C3C-2) and the
  pull drains the full stream before DONE regardless of `buf` length —
  the provider cursor never desyncs.
- `mount_and_serve` is bounded-recursive (tries = 8) and the blk mount
  validates ASCII/`/`-free/NUL-padded unique names, `lba_start != 0`,
  `checked_add` extents, and non-overlap.
- `lookup_service`/`register_vfs` are deadline-armed and bounded
  (4096/8), and the lookup success gate requires both `words[0]==0` and
  a delivered cap.
- Write ops are typed `read-only` (R-U-4) and `D3_VFS_ATTR` falls to
  typed `unknown-op` — sanctioned by the contract ("unknown-op on a
  provider without an attr surface").
- Tids are never reused (kernel i1-corr2) — no session-fixation-by-
  recycle window; `bind` is idempotent on same-tid re-HELLO.

## Gaps / non-goals

- **tmpfs exec bit** (lane question): this door carries no exec verb —
  `D3_VFS_ATTR`/EXEC are contract-known but the RO blk provider has no
  attr surface, so ATTR is `unknown-op`. Exec-bit enforcement lives in
  pm/loader (the exec path), not in the VFS read path; vfs_server
  serving bytes with the exec bit unset is not its decision to make.
  Nothing to enforce here — recorded, not a finding.
- The mailbox agent arm is a distinct transport for the same serve
  loop; the audit read its legs but the live arm today is the domain
  arm.
- No TCG run this lane (host-side audit; the findings are
  mechanism-level and the write legs are latent — a smoke boot would
  not surface them).
- `shared/src/d3_session.rs` and `d3_contract.rs` are pinned for the
  shapes this audit cites; they were audited as surfaces in
  `audit/vfs-1` — this lane audits vfs_server as the unit.

## Recommendations (fix order)

1. F-AVS-1 first — it's live: replace the bind-oracle sweep with a
   tid-existence check that needs no cross-root authority, or drop the
   sweep and keep the honest `sessions-full` refusal. Audit the sibling
   idiom (tmpfs/pm/registry) in the same corrective — A-AVS-14.
2. F-AVS-2: bound `fd.0` at OPEN (refuse + close ≥ 8) or make the wire
   fd session-local — one line either side of `add_fd`.
3. F-AVS-3: bound the tail word copy (or the `% 512` gate) in both
   write legs before any writable mount adopts them.
4. Nits: A-AVS-4/5/6 are cheap (mask the SEEK payload, drop the dead
   stat arms, propagate close failure); the rest are documented trades
   worth keeping visible.

## Verdict & gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test
--manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib` — **the
suite is expected RED**: `r_audit_vfssrv::tests::defect_pins` asserts
the fix shapes and fails on the unfixed tree by design (plus
pre-existing defect-pin failures on the base). `bash
tools/check-abi-freeze.sh`, the `cargo check` matrix, and crate tests
all green — verbatim tails in
`kernel/logs/solo-integration/audit-vfs-srv.cmd.txt`.
