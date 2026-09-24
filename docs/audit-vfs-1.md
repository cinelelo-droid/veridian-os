# audit-vfs-1 — the 28th external audit cycle (VFS provider machinery)

**Engagement:** lane `audit/vfs-1`, the 28th external adversarial
audit cycle for VeridianOS — the **VFS provider machinery**:
`vfs_server/` (the D3 server every `tmp:`/`blk:`/file op crosses —
the busiest user-mode server in the tree), `tmpfs/` (the RAM
write-path provider), the shared `D3SessionTable`/`d3_contract`
machinery both mount, the `veridian-vfs-core` transport stack
(`client`/`fd_table`/`block_transport`), and the client-side
bind/session layer every U/G-lane verb traverses
(`userland_rt::vfs_read_bulk`/`pull_bounded`/`d3_pull_word`,
`toolcall::vfs_bind`/`vfs_release`, the shell's
`u17_read_bytes`/`u17_scan_lines`/`read_window`/`fs_write_all` —
read for reach, filed-elsewhere pointers recorded where the bug
lands outside this surface). This is the second wave on the
provider surface — the prior cycle (`docs/audits/
AUDIT-REPORT-VFS-TRACK-1.md`, base `83b3a269`, classes A-V1-1..8)
filed its corrective as `a-v1-corr` (merge `c56d8153`); this cycle
re-derives everything at `2f12ca96`, 282 commits later, and hunts
the classes that wave could not have seen.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`2f12ca96`. Branch `audit/vfs-1`. All file:line cites are at
`2f12ca96`, re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_vfs_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a caller inside the designed caller set — the shell,
the assistant's toolcall legs, and every spawned program holding a
registry-resolved service door (the `narrow_reply_caps` mint still
delivers WRITE-only door caps to any `lookup_service` caller —
F-D3-A-1's reach shape, now narrowed but not closed: the door is
still reachable, only the reply channel is gone). Adversarial wire
words through real ops: declared-short sends (the delivered-length
word `out[2]` rides the wire but is never consulted), sentinel-
valued names/fds, HELLO re-binds and mid-epoch death, generation
and token collisions, `got < want` windows, and names crafted to
equal wire sentinels. Boundary: other sessions' pull windows, fd
sets, and files; the providers' own memory.

**Method:** adversarial+fidelity, read-only on source (the lane
authors report + host pins + ledger row + sidecar only). The whole
surface walked end-to-end: `vfs_server/src/main.rs` (1,162 lines —
both arms, mount, the sector closures, serve_op, domain_read_range),
`tmpfs/src/main.rs` (660 lines — arena accounting, fd generation,
serve loop, sweep, all op arms), `shared/src/d3_session.rs` (244),
`shared/src/d3_contract.rs` (426), `crates/veridian-vfs-core/src/
{client,fd_table,block_transport}.rs`, `userland_rt/src/{lib,toolcall}.rs`
(recv_out/reply_one asm, pull_bounded, d3_pull_word, vfs_read_bulk,
vfs_bind/vfs_release, exec_cat/exec_ls/exec_write/mem_drain/mem_collect/
read_window), `shell/src/main.rs` u17/fs legs (:998-1188, :7090-7214,
the write/echo/sed/edit/history verb arms), and the kernel IPC
delivery semantics they all lean on (`kernel/src/syscall/mod.rs`
:220-264, :3564-3680, :3920-3946; `helpers.rs:362-390`;
`libveridian/src/types.rs` RecvOutput layout).

**Verdict: `findings-filed`** — 0 critical, 0 major, **2 minor**,
**6 notes**. The record moves to
`audit: cycle delivered — findings-filed (0c/0M/2m/6n)`.

---

## A. Surfaces table

| surface | anchors (file:line) | verdict |
|---|---|---|
| 1. `vfs_server/` — serve loop + op arms + transports | deposit hygiene :492-497; HELLO+sweep :501-549; CLOSE :558-576; serve_op :591-849 (NEXT tail-pad :609-616, OPEN :622-650, READ :651-682, READ_BULK :690-716, CLOSE :717-729, LS :734-757, STAT :759-780, SEEK :783-838, read-only trio :841-844, `_` :845-848); `domain_read_range` :895-940 (`is_lapse_word` :912); `reply_one` :854-876 | **findings-filed** (F-VFS-1-1 short-args coverage, F-VFS-1-4 stale-out lap, F-VFS-1-5 codec reach) — op parity complete; every armed op typed; no stale-word hazard (kernel zero-fills — F-ULIB-REV-1-1 sibling absent) |
| 2. `tmpfs/` — RAM write-path provider | serve frame :200-290; `name_from_words`/`name_len`/`file_index` :294-312; `fd_alloc` :316-334 (mark-then-add :321-328); `fd_get` :338-353; op arms :355-658 (CREATE :394-438, WRITE :505-541, LS :558-582, DELETE :631-651, SEEK :608-630) | **findings-filed** (F-VFS-1-1, F-VFS-1-2 name mint, F-VFS-1-3 fd_alloc pairing, F-VFS-1-6 residue) — capacity gates typed, contiguous writes, twin-first-free pairing verified live |
| 3. `shared/d3_session` + `d3_contract` | `bind` :68-79, `find` :83, `bound_tid` :98, `release` :105, `owns_fd` :110, `add_fd`/`drop_fd` :119-141, `arm_pull` :150-157 (in-table clamp), `lapse_pull` :159, `pull_next` :169; contract alphabet :85-397, `d3_wire_name_ok` :408-425 | **CONFORMANT** — F-D3-A-5 moved the stage bound INTO the table (`len.min(D3_BULK_MAX)` :151); recycled-tid reach impossible by construction (monotone `NEXT_TID`, kernel-authored `sender_tid`) |
| 4. `veridian-vfs-core` transport | `client.rs` open/close/read/seek/stat; `block_transport.rs` mount validator :100-181 (entry_count>6 reject, ASCII+`/`+NUL+unique names, LBA overlap reject), `send_seek` i128 clamp (A-V1-3), `next_handle` monotone, RMW write bounds | **findings-filed** (F-VFS-1-5 payload-arm reach) — mount validator STRICTER than the wire gate it shadows; all fds `owner=ProcessId(7)` (F-VFS-1-8 posture) |
| 5. Client bind/session layer | `userland_rt/src/lib.rs` `recv_out`/`reply_one` asm, `pull_bounded` :508-545, `d3_pull_word`, `d3_pull_bounded` :552-565, `vfs_read_bulk` :579-627; `toolcall.rs` `vfs_bind`/`vfs_release`/`fs_is_err`/`ls_drain`/`exec_cat`/`mem_drain`/`mem_collect`/`exec_write`/`err_code_or_io`/`read_window`; shell `fs_*`/`u17_*` :960-1188/:7090-7214 | **CONFORMANT** — every pull leg bounded; `err_code` only on actual ERR replies (a-d3-corr); `Ambiguous`/`Lapsed` verdicts type honestly; `+? more` can't-know markers on every undecidable tail; `u17_read_bytes` `got >= n` gate :7149 |

## B. Findings

### F-VFS-1-1 (minor) — the delivered-length word `out[2]` is never consulted: the short-args guard covers only READ/READ_BULK

`RecvOutput.length` lands at `out[2]` on every delivery
(`kernel/src/syscall/helpers.rs:375`), carrying the sender's
declared `1 + extra_words` (`kernel/src/syscall/mod.rs:243`). Both
serve loops index `out[0]` (tid), `out[4]` (op), `out[5..12]`
(args) and `out[12..16]` (caps) — **`out[2]` has zero read sites**
in either provider. The only short-send detection is the
`out[6] == 0` proxy on the READ/READ_BULK arms
(`vfs_server:654`/`:691`, `tmpfs:442`/`:477` — "dropped-extra-words
signature — callers retry until the args land"). The sibling arms
with longer arg lists ACK or mutate on zero-filled missing args:

| arm | needs | short send's effect | cite |
|---|---|---|---|
| `D3_VFS_WRITE` | len + 5 data words | `len` bounds `data[..len]`; missing data words are **zeros written to the file and ACKed** (`d3_vfs_val(ACK, len)`) — silent zero-fill, never `malformed` | `tmpfs:505-540` |
| `D3_VFS_SEEK` | whence + offset | a send carrying `whence` but not `offset` (declared length 3) lands `out[7]=0` → seek to base+0, `ACK`ed | `tmpfs:615-629`, `vfs:789-814` |
| `D3_VFS_CLOSE` | fd | declared length 1 → `fdv=0` → fd 0 closed if owned, `ACK`ed | `tmpfs:543-554`, `vfs:717-728` |
| `D3_VFS_OPEN`/`STAT`/`CREATE`/`DELETE` | 4 name words | a declared length 2-4 truncates the name to its zero-tail **prefix** — a prefix-collided existing name resolves to the *wrong* file (`DELETE config.b` on a `config.bak` intent), a non-collided one refuses `not-found` honestly or mints a squat file on CREATE | `tmpfs:375-438,583-605,631-651`; `vfs:622-650,759-780` |

Reach: the kernel's extra-words copyout is all-or-nothing
(`mod.rs:239-242` fails the whole send; :3650-3656 delivers
`SYS_ERR_IPC_COPYOUT`, a lapse word — never a truncated message),
so in-tree callers (always `extra_words=7`) cannot produce a
short send — but a foreign/buggy door holder can (the door is
registry-resolvable by every spawned program), and the anomaly
class is the one `out[6]==0` was minted to catch. Every effect is
self-inflicted on the caller's own session — except tmpfs's
shared namespace, which widens WRITE/CREATE/DELETE's blast to
files other sessions own. Minor per the calibration that made
A-V1-2 (bogus-ACK-on-wrap) minor: typed-refusal coverage gaps,
not new authority.

### F-VFS-1-2 (minor) — tmpfs mints non-canonical names: the F-7 sentinel shapes are attacker-creatable, and the wire gate is narrower than the D1 format it shadows

`d3_wire_name_ok` (`d3_contract.rs:408-425`) enforces exactly one
property — NUL-padding after the first NUL. Every other byte class
is admitted on CREATE (`tmpfs:394-438`): `/`, `..`, `:`-bearing
names, control bytes `0x01-0x04`, whitespace/`;`/`|`/`$(`, and
non-UTF8. All are *addressable* (`tmp:x:y` strips only the `tmp:`
prefix — `resolve_ns` `assist_toolcall.rs:1743-1751`), so the
blast is not unreachability but:

1. **Sentinel-valued dirent words.** LS stages
   `[name0..3, byte_len, type]` rows (`tmpfs:571-577`). A file named
   `\x35` (single byte) packs `name0 = 0x0000_0000_0000_0035` —
   **the `D3_OP_DONE` terminator verbatim**. Every bounded pull on
   every session then reads a legitimate-looking DONE mid-listing
   and truncates: `ls tmp:` silently omits that entry and every
   later one; `mem_drain`'s census under-counts. A `\x37`-name is
   an ERR-shaped word (honest refusal), `\xff`×8 a lapse word
   (honest Lapsed) — the `\x35`-mint is the censored one because
   it reads as *legitimate* end, not a fault. F-7 documented the
   wire restriction ("payload words in the sentinel set are
   unrepresentable"); tmpfs's CREATE makes it **mintable by any
   bound session** — cross-session listing censorship that
   persists until someone deletes the file. Deletion needs the
   name on the wire — reachable (raw words), just not typable.
2. **Canonicalization asymmetry.** The sibling authority — the D1
   mount validator (`block_transport.rs:100-181`) — requires
   ASCII, `/`-free, NUL-padded, unique names *on disk*. The wire
   gate enforcing the weaker rule means the RAM provider admits
   name shapes the image format can never carry (`/`, `..`,
   control bytes) — F-SHELL-1-3's class reaches the server: the
   client-side grammar the shell sanitizes against is not
   re-enforced at the mint.

### F-VFS-1-3 (note) — `fd_alloc` marks `tfds[idx][h]` before `add_fd` is known to succeed: the twin-first-free pairing is caller-side convention

`tmpfs:321-328`: `tfds[idx][h] = Some(...)` lands, then
`sess.add_fd(idx, h+1)?` early-returns on a full token array —
leaving a TFDS entry with no session token. Orderly OP_CLOSE
clears positionally (`closed.fds[h] != 0 → tfds[idx][h] = None`,
:264-269), so a leaked slot at position `h` where `fds[h]==0`
survives session release and a recycled session index would
inherit a live fd binding (generation still matching → `fd_get`
passes). Unreachable in-tree: the twin-first-free allocators keep
`fds[k] != 0 ⟺ tfds[k]` owned under the shared first-free order
(verified live — the position-based CLOSE clear is exactly the
shape that *relies* on it), and the reaper path clears all
(`:237-239`). F-D3-A-5-class latent API precondition — the
pairing lives in the caller, not the table.

### F-VFS-1-4 (note) — a failed `reply_one` dispatches once on stale `out`

`reply_one` returns the next message's word0 and fills `out` only
on a delivered recv; on reply failure (`u64::MAX` — e.g.
`mod.rs:4014-4018` "reply target not waiting for server", binding
dropped, recv still pending → returns MAX only when the fused
recv errors too), the loop iterates on `w0 = u64::MAX` with `out`
still holding the *previous* message. The `_` arm then resolves
`sess.find(out[0])` on the stale tid — a hit lapses that
session's pull and replies `unknown-op`/`no-session` into a
consumed binding. Bounded: the stale tid is always the
failed-reply client's own (the only reachable side effect is
`lapse_pull` on a session whose reply already died), the ERR goes
nowhere, and the next `reply_one` blocks for a fresh message.
In-entitlement but latent — worth recording before a future arm
reads `out` on the error lap.

### F-VFS-1-5 (note) — `d3_vfs_val(ACK, payload)` truncates `payload ≥ 2³²` — vfs SEEK reach on a crafted D1 image

`d3_vfs_val`/`d3_vfs_err` pack `class | (payload << 32)` unmasked
(`d3_contract.rs:333-352` — the F-D3-A-6 codec shape). vfs's SEEK
replies `ACK | new_off << 32` (`vfs_server:807-821`); `new_off`
follows the file's declared `byte_len`. The mount validator
bounds LBA ranges with `checked_add` but never enforces the
documented <4 GiB file-size contract — a crafted image declaring
`byte_len = 2⁴⁰` mounts (sector_count `checked_add` passes,
overlap only checked against siblings). `SEEK_END` then ACKs a
`new_off` whose bits ≥32 vanish — the client's `r >> 32` recovers
the truncated low 32. tmpfs is unreachable (files ≤8 KiB). Blast:
misreported cursor on crafted image input only — follow-on reads
fail device-side as typed `io`. F-D3-A-6 class, new vfs reach.

### F-VFS-1-6 (note) — dead-fd and arena residue on DELETE

`tmpfs:631-651`: DELETE marks `used=false, len=0, name_len=0` —
open fds degrade to `bad-handle` honestly, but the session token
+ TFDS slot stay owned until the holder's explicit VFS_CLOSE
(own-session capacity spend — POSIX-adjacent) and the file's
arena bytes + name array keep residue until slot reuse (no wire
reach — `file_index` gates on `used`+`name_len`; bounded leak is
informational only).

### F-VFS-1-7 (note) — the partial-dst posture is client-shaped: no abort/commit exists on the wire

`fs_write_all`-loop verbs on a mid-write ERR: `write` (:1393-1411),
`echo` (:4248-4260), `sed` (:4599-4620), `edit` (:8382-8400),
`history` (:9649-9658) report the typed refusal and leave the
partial destination — where `fs_copy` deletes its partial dst
(:1704/:1713/:1724, the a-shell-corr posture). Server side the
posture is correct — each WRITE op is all-or-nothing ≤40 B
(`tmpfs:505-540`), `len` only advances on success, capacity gates
type-refuse, never truncate. The wire has no abort/commit op —
the file-level partial is inherent to the verb, not the provider;
filed here as a pointer only (the bug lands on the read-only
shell verbs, not this surface).

### F-VFS-1-8 (note) — every vfs transport fd shares `owner = ProcessId(7)`

`VfsClient::new(ProcessId::new(7), …)` (`vfs_server:470`) — the
transport's fd_table keys `owner` uniformly; cross-session
isolation rests entirely on the session token sets (verified
unforgeable — `owns_fd` + the A-V1-2 pre-bound on all four fd
arms). Per-session `ProcessId`s would be defense-in-depth only;
recorded posture, not a finding class.

## C. Filed-class index cross-check (docs/audits/)

| class | state at `2f12ca96` |
|---|---|
| F-ULIB-REV-1-1 (word0-success-over-stale-output) | **closed, sibling absent** — kernel zero-fills undelivered words (`MessageRegisters::one_word`/`empty` `mod.rs:226`, `helpers.rs:362-390`); both serve loops compute `reply = f(armed state, fresh out)` then `reply_one` — no success word written over an unrefreshed output buffer |
| F-D3-A-1 (blk door ride-along) | **closed** — `bound_tid`/`BLK_PROBE_TID` rider set on `door_probe` (`blk/src/main.rs:227,665`); stream ops carry the tid gate |
| F-D3-A-2 / F-SHARED-1-1 (lapse band) | **closed** — `domain_read_range:912` uses `is_lapse_word` (`LAPSE_BAND_FLOOR = SYS_ERR_IPC_CANCELLED` post-a-shared-corr); `d3_pull_word`/`spawn_pull_word` same single source; no vfs_server arm re-instantiates the 2-word set |
| F-D3-A-3 (ERR-alias width) | **closed** — pull legs test `w == D3_OP_ERR` exactly (`:912`); request legs use `d3_vfs_err_reply` mask then `err_code_or_io` — `err_code` decoded only on actual ERR replies (a-d3-corr) |
| F-D3-A-4 (raw pull legs) | **out of surface** — `user/fetch`/`filereader`/`bulkread` enumerated there, unchanged |
| F-D3-A-5 (`arm_pull` unbounded) | **closed** — the bound moved INTO the table: `s.pull_len = len.min(D3_BULK_MAX)` (`d3_session.rs:151`); NEXT tail-pad is zeros (`:609-616` vfs, `:363-371` tmpfs) |
| F-D3-A-6 (codec footguns) | **partially closed** — call sites disciplined (`err_code_or_io`); the `payload << 32` unmasked shift persists — new vfs reach filed as F-VFS-1-5 |
| F-D3-A-7 (conformance harness drift) | **out of surface** — harness-only |
| F-7 (sentinel-set restriction) | **carried, sharpened** — the restriction is documented verbatim at `:912-928`; F-VFS-1-2 files that tmpfs makes sentinel words **attacker-mintable** via dirent names |
| A-V1-1 (LOOKUP mint dead WRITE) | **closed** — `narrow_reply_caps` SEND-only on the reply-deposit path (`helpers.rs` + `mod.rs:3965-3976`) |
| A-V1-2 (fd `u64::MAX` wrap) | **closed** — `out[5] >= D3_VFS_MAX_FDS` pre-bound on all four vfs fd arms (`:662`,`:696`,`:720`,`:785`) + tmpfs `fd_get` (:339) |
| A-V1-3 (SEEK overflow parity) | **closed** — `send_seek` i128-clamps `0..=byte_len`; tmpfs `saturating_add`+`clamp` (:624-625) |
| A-V1-4 (tmpfs generation u8 wrap) | **closed** — u32 + `saturating_add` on claim only (:425) |
| A-V1-5 (registry decoder bounds) | **closed** — `info.length >= 5` + NAME_TAKEN dup refusal |
| A-V1-6 (interior-NUL names) | **closed** — `d3_wire_name_ok` on all 6 name-op sites (vfs OPEN/STAT ×2, tmpfs OPEN/CREATE/STAT/DELETE ×4); F-VFS-1-2 files the residual name-plane class |
| A-V1-7 (tmpfs CLOSE stage residue) | **closed** — `SESS_STAGE[idx].fill(0)` on both CLOSE and reaper (`:274-276`,`:241-243`) |
| A-V1-8 (cross-requester delete) | **recorded posture** — shared namespace by design; fds degrade typed |

## D. Verified CONFORMANT

- **Op parity + fail-closed:** every declared op in the
  `0x40..0x4A` band + `0x39`/`0x38`/`0x30-0x37` family arms is
  dispatch-typed on both providers; vfs write trio → `read-only`,
  `_` → `unknown-op` — no silent drop on either provider. Reply
  discipline is single-word `reply_one` — no stale-output sibling
  of the closed F-ULIB-REV-1-1 class.
- **Session lifecycle:** `find(tid)` gates every non-HELLO op;
  `sender_tid` is kernel-authored and `NEXT_TID` monotone —
  recycled-tid → foreign-session is impossible by construction;
  `release(tid)` is reachable only for the caller's own tid
  (CLOSE) or a probe-proven-dead one (sweep) — the F-SHELL-1-2
  reach has no server-side instance.
- **tmpfs session↔fd pairing:** the twin-first-free invariant
  (`fds[k]≠0 ⟺ tfds[k]` owned, token `k+1`) verified live — the
  position-based OP_CLOSE clear is exact under it; file-slot
  generation is u32-saturating on claim; DELETE→re-CREATE bumps.
- **Pull machinery:** stage bound lives in `arm_pull` itself;
  `pull_next` `off`/`take` arithmetic bounds `stage[off..off+take]`
  ≤ `pull_len` ≤ 4096; `op != NEXT` lapses before dispatch on both
  providers; per-session stages cannot alias.
- **Capacity honesty:** tmpfs WRITE gates `len==0||len>40` and
  `cursor+len>8KiB` typed; 9th file → `too-many-files`; `cursor >
  file.len` → `malformed` (contiguous writes — no stale-tail
  hole); every vfs mutation → `read-only` typed (R-U-4 intact).
- **Client layer:** `vfs_read_bulk` drains bounded, types
  Overrun/io and ERR terminators distinctly; `u17_read_bytes`
  requires `got ≥ n`; `u17_scan_lines` bounds `max_lines`×
  `DIFF_LINE_LEN` *before* each delivery; `read_window`/`exec_cat`
  SEEK-armed `want` + can't-know `+? more`; `ls_drain`'s
  mid-window sentinel → `more`-marker, never silent hole.
- **Bounds on peer bytes:** fd tokens pre-bound then +1 (no
  wrap); name fields NUL-gated at the server (A-V1-6); `whence`
  alphabet refuses 0; D1 mount validates magic/count/ASCII/`/`/
  NUL/uniqueness/LBA-overlap; transports cap `count ≤ buf.len`.

## E. Reproduction notes

- **F-VFS-1-1 (source-level):** a SYS_SEND with `extra_words=2`
  `[WRITE, fd, 20]` delivers `out[2]=3`, `out[7..12]=0` — WRITE
  copies 20 zero bytes into the file and ACKs 20. Length `≥8` is
  the arm's real bound; nothing checks it.
- **F-VFS-1-2 (host arithmetic):** `0x35u8` packed little-endian
  in a dirent name word = `0x35` = `D3_OP_DONE`. CREATE of
  `[0x35,0,…,0]` passes `d3_wire_name_ok` (NUL-padded ✓); LS row 0
  emits `0x35` as its first payload word; `pull_bounded` classifies
  it DONE → `Done{got:0}` — clean-looking truncation of itself
  and all later rows, for every session's pull.
- **F-VFS-1-3/-4/-5/-6/-7/-8 (source pins):** anchors asserted
  verbatim in `r_vfs_audit1.rs`; no state change required.

## F. Pins

`kernel/tests/r01a-host/src/r_vfs_audit1.rs` (+`pub mod
r_vfs_audit1;` at lib.rs END) — code-verbatim live censuses:
report shape + verdict cells; `| audit-vfs-1 |` ledger-END row +
sidecar fields; own-mod-LAST; op-parity census (armed-op needles
both providers vs the declared alphabet, `_`/read-only/unknown-op
arms); bound-literal census (MAX_SESSIONS=4, MAX_FDS=8,
SESS_STAGE=512, BULK_MAX=4096, DIRENT_WORDS=6, WRITE_DATA_WORDS=5,
TMPFS_MAX_FILES=8, ARENA=64KiB, FILE_CAP=8KiB, WRITE_CAP=40,
D1_MAX_ENTRIES=6, D1_NAME_LEN=64); session-generation sites
(saturating_add claim, fd_get generation check, owns_fd pre-bound
×4 vfs + tmpfs, in-table arm_pull clamp); closed-class pins
(`is_lapse_word` at the drain, interior-NUL gates ×6, NEXT
tail-pad zeros); and the finding pins standing verbatim on the
offending shapes (the two `out[6]==0` sites vs the absent
`out[2]` reads, `d3_wire_name_ok` as the sole name gate, the
`tfds` mark before `add_fd`, the position-based CLOSE clear, the
unmasked `payload << 32`).

## G. Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml` — green at
  baseline (4,495/0) and post-pins.
- `tools/check-abi-freeze.sh` — PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  and `--features pci-program` — clean; **zero kernel/src bytes
  moved**.
- Verbatim tails in the sidecar
  `kernel/logs/solo-integration/audit-vfs-1.cmd.txt`.
