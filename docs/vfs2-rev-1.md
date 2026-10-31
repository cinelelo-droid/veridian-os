# VFS2-REV-1 — adversarial review of corr/vfs-2 (a-vfs2-corr)

Lane: `vfs2-rev-1` · branch `rev/vfs2-1` · one commit `rev vfs2-1: ×1` ·
cut from `hoplite/parion-f1e092d0` at merge `e49ae5e9` (+ pin-fixup
`8636aa46`). Subject under review: the a-vfs2-corr corrective for
`docs/vfs-rev-1.md` **F-VFS-REV-1-M2** — the LS dirent word4
`byte_len` and the STAT reply word0 packed the RAW file length on
both provider twins, so a file of exactly `0x35`/`0x37` bytes minted
`D3_OP_DONE`/`D3_OP_ERR` mid-row. The fix mounts
`pub const fn d3_wire_len_ok(len: u64) -> bool`
(`userland_rt/src/d3_len.rs`) at four pack sites — tmpfs LS
`file.len`, tmpfs STAT `files[f].len`, vfs_server LS+STAT `size` —
each answering `err_marker(op, "wire-ambiguous-len")` +
`d3_vfs_err(D3_VFS_ERR_IO)` at request level, zero client edits.
Claims source: `docs/a-vfs2-corr.md` + `docs/vfs-rev-1.md`.

Verdict: **findings-filed — 0c/0M/0m/1n**. Every corrective claim
verified at mechanism level at merge HEAD: the refused set is
const-derived, the four-site census is complete (no fifth pack
site), the evasion path is real but lands inside the documented
bound, client refusal is typed on every reader, the zero-edit claim
is byte-honest, and the bound is a strict SUBSET of the pull
classifier's control alphabet. One note filed — the F-VFS-1-2
sentinel class persists on vfs_server dirent NAME words via crafted
image state (pre-existing, unchanged by this lane).

REVIEW — never fix: zero `kernel/src` bytes, zero `tools/` bytes
changed by this lane.

## Per-claim verification

### Claim 1 — "the refused set is derived from the wire constants, never literals": **VERIFIED**

`userland_rt/src/d3_len.rs` reads:

```rust
use veridian_shared::d3_contract::{D3_OP_DONE, D3_OP_ERR};
use veridian_shared::syscall_abi::is_lapse_word;

pub const fn d3_wire_len_ok(len: u64) -> bool {
    !(len == D3_OP_DONE || len == D3_OP_ERR || is_lapse_word(len))
}
```

- `pub const fn` — compile-time provable; the pin drives it in a
  `const` context on `D3_OP_DONE`, `D3_OP_ERR`, `LAPSE_BAND_FLOOR`
  (refused) and `D3_OP_DONE - 1` (admitted).
- The refused set names the frozen constants verbatim —
  `D3_OP_DONE`/`D3_OP_ERR` (`shared/src/d3_contract.rs:106-112`)
  and `is_lapse_word` (`shared/src/syscall_abi.rs`,
  `w >= LAPSE_BAND_FLOOR`, floored at `SYS_ERR_IPC_CANCELLED =
  u64::MAX-19`). Mechanical proof: the file's code (comments
  stripped) contains **no** `0x35`, `0x37`, `0xFFFF`, or
  `u64::MAX` literal — a moved wire constant moves the bound.
- The masked `0x37 | code<<32` v2 ERR reply shape is DATA on the
  pull wire (the classifier is exact-word `==`), and the bound
  provably admits it — `d3_wire_len_ok(d3_vfs_err(code))` is true
  for all code values (high bits set ⇒ neither sentinel nor lapse
  band). No over-refusal.

### Claim 2 — "the bound reached all four pack sites": **VERIFIED**

Mechanical census, not trust — every `.len`/`size` `to_le_bytes`
copy in both serve loops:

| site | guard (verbatim, flat) | position |
|---|---|---|
| tmpfs LS `file.len` (:615) | `if !d3_wire_len_ok(file.len) { err_marker(op,"wire-ambiguous-len"); return d3_vfs_err(D3_VFS_ERR_IO); }` | before pack :623 |
| tmpfs STAT `files[f].len` (:643) | `if !d3_wire_len_ok(files[f].len) { …same… }` | before pack :648 |
| vfs_server LS `size` (:791) | `if !d3_wire_len_ok(size) { …same… }` | before pack :797 |
| vfs_server STAT `size` (:819) | `if !d3_wire_len_ok(size) { …same… }` | before pack :823 |

- `count(tmpfs, "len.to_le_bytes()") == 2` and
  `count(vfs, "size.to_le_bytes()") == 2` — every length-field pack
  is inside a guarded arm. The type word packs
  `D3_VFS_TYPE_FILE.to_le_bytes()` (a constant, not state), the
  name field packs raw bytes (see the note).
- **No fifth site.** There is no `D3_VFS_RENAME` arm on either
  twin; CREATE's reply is a handle (`d3_vfs_val`-packed); the
  SEEK/WRITE replies are `d3_vfs_val(D3_OP_ACK, len)` — an ACK
  envelope carrying `len`, never a staged pull word; OPEN replies
  are the fd word. READ streams payload bytes, not lengths. The
  census closes.

### Claim 3 — "evasion: a sentinel-length file can still be minted": **VERIFIED (documented bound)**

- The mint path is legal: tmpfs WRITE accepts up to 40 bytes per
  op (`let mut data = [0u8; 40]`, `out[7..12]` words), `file.len =
  core::cmp::max(file.len, tf.cursor + len)` grows past `0x35` in
  two ops under `TMPFS_FILE_CAP` (8KiB). The WRITE arm carries **no**
  `d3_wire_len_ok` call — verified positionally between the
  payload decode and the ACK reply.
- So the file exists and stays valid state — OPEN/READ/WRITE/
  SEEK/DELETE all work. Its *metadata row* is what the bound
  refuses: LS drops the whole listing request to
  `d3_vfs_err(D3_VFS_ERR_IO)`, STAT refuses `word0`. That is the
  lane's documented honest bound — the corrective explicitly
  rejected the write-side censor (A-VFS2-2): refusing at write
  time would censor a legal size; refusing at serve time makes the
  unservable-ness explicit and typed. Posture verified consistent
  with the F-7 pull-wire restriction (sentinel/lapse payload words
  are unrepresentable, `vfs_server` :966).
- RENAME swap / d3 truncate: no RENAME op exists; there is no
  truncate arm — `file.len` only grows via WRITE. On vfs_server,
  `D3_VFS_CREATE | D3_VFS_WRITE | D3_VFS_DELETE` are uniformly
  `d3_vfs_err(D3_VFS_ERR_READ_ONLY)` — image state is the only
  reach, and the same bound covers it.

### Claim 4 — "the client lands a typed refusal (no hang, no silent empty)": **VERIFIED**

- **Request level, both twins, before `arm_pull`:** the guard's
  `return d3_vfs_err(D3_VFS_ERR_IO)` precedes `sess.arm_pull(idx, …)`
  in each LS/STAT arm — verified positionally. The request aborts
  before a single dirent row stages; the client reads one typed
  ERR word, not a truncated stream.
- **shell** (`shell/src/main.rs`): `fs_is_err` masked leg
  `w & 0xffff_ffff == D3_OP_ERR` classifies the v2 ERR word;
  `fs_stat_typed`'s `if fs_is_err(len)` returns `Err`; `fs_ls`'s
  pull-drain prints `refused wire-ambiguity` on `Ambiguous`.
- **toolcall** (`userland_rt/src/toolcall.rs`): `ls_rows` decodes
  `PullDrain::Ambiguous{word, ..} => Err(`; `exec_stat` maps the
  request ERR to `RefusedCode`.
- **assistant** (`assistant/src/main.rs`): `fs_stat_len` runs
  `userland_rt::pull_bounded(` and returns `None` on non-CHUNK.
- The mid-row sentinel question: the bound makes the mid-row
  sentinel *unmintable at pack time*, so the client never sees one —
  the typed request-level ERR is the refusal it reads. Posture is
  identical on both twins (request-level abort, not skip-entry —
  consistent with A-VFS2-1's rejected alternative).

### Claim 5 — "zero client edits": **VERIFIED**

- `git diff cf47d021..8636aa46` touches only: the two serve loops
  (guard + marker), `userland_rt/src/d3_len.rs` (new), pin files,
  docs, sidecar — **no** `shell/`, `toolcall.rs`, `assistant/`,
  `crates/veridian-vfs-core/` client-path bytes.
- Pinned mechanically: `shell/src/main.rs`,
  `userland_rt/src/toolcall.rs`, `assistant/src/main.rs` contain
  **zero** occurrences of `d3_wire_len_ok` or `wire-ambiguous-len`;
  the bound's call sites count exactly {tmpfs 2, vfs_server 2} and
  nowhere else in the userland surface.
- Every refusal alphabet the clients decode (`D3_VFS_ERR_IO`,
  `Ambiguous`, `Sentinel`) predates the fix — the readers were
  already correct; the fix only stopped minting the input that
  exercised them.

### Claim 6 — "the refused set is a SUBSET of old behavior": **VERIFIED**

- The pull classifier is the value test
  `w == D3_OP_DONE || w == D3_OP_ERR || is_lapse_word(w)`
  (`vfs_server` :966) — the bound's refused set is *exactly* that
  alphabet, no more: `!(len == DONE || len == ERR || is_lapse_word(len))`.
- Consequence: every word the bound refuses was a word the old
  wire *could not* serve correctly (the classifier read it as
  control, never as a length). Nothing servable became refused;
  nothing new is minted (the refusal reuses `D3_VFS_ERR_IO` + the
  existing err_marker alphabet — no new op, no new reply shape, no
  unbounded store — the LS buffer `wlen` bound is unchanged).
- Honest-window proof: `0`, `1`, `DONE±1`, `ERR±1`,
  `LAPSE_BAND_FLOOR - 1`, `u64::MAX >> 8`, and all
  `d3_vfs_err(code)` shapes admit.

## Notes (0c/0M/0m/1n)

### R-VFS2-REV-1-1 — the F-VFS-1-2 sentinel class persists on vfs_server dirent NAME words (crafted-image reach)

The corrective closed the *length* field; the *name* field of the
same dirent row still packs raw state on vfs_server: `entry_at(i)`
returns `(name, size, writable)` from the mounted blk image and the
LS arm copies `nw[..nlen] = name[..nlen]` into word0-3 with **no**
`d3_wire_name_ok` consult on the dirent name (verified: the arm
region between `D3_VFS_LS` and its `arm_pull` contains no
name-bound call). Image names are validated at parse
(`block_transport.rs`) only for `is_ascii` + no-`/` + NUL-pad +
uniqueness — `is_ascii` admits `0x35`/`0x37`, so a crafted image
entry named a single sentinel byte mints `word0 == 0x35` mid-row,
and the client's `Ambiguous` drain refuses the row typed.

Reach: **crafted image state only** — the provider is read-only on
the wire (`CREATE`/`WRITE`/`DELETE` → `D3_VFS_ERR_READ_ONLY`), so no
legal request mints the name. tmpfs is safe transitively: every
tmpfs name is minted through `D3_VFS_CREATE`, which carries
`d3_wire_name_ok` on the request name (verified positionally in
the CREATE arm).

Why a note, not a defect of this lane: pre-existing residual — the
M2 carry scoped the *length* field; the name-word class on
image-state entries was out of the corrective's charter, the
client-side refusal posture is already the documented typed
behavior (row censored, never a silent bad row), and the fix to
mount `d3_wire_name_ok` on `entry_at`'s output or the image
validator is the architect's/corrective's call — not this lane's.

## Re-aim inventory (predecessor pins this lane's artifacts trip)

All repaired at equal-or-greater with `// Re-aim (vfs2-rev-1):`
markers:

- `pub mod r_vfs2_rev1;` at lib.rs END → 15 SUCCESSORS/LAST_OK
  member admissions + array-size bumps (r_g17 37→38,
  r_iommu_r1_corr 56→57, r_lo_rev1 49→50, r_pci_rev1 47→48,
  r_pci_rev1_corr 44→45, r_plat_rev1 43→44, r_plat_wire2 35→36,
  r_plat_wire2_rev 34→35, r_plat_wire_r1_corr 39→40,
  r_plat_wire_rev1 40→41, r_u22 38→39, r_u23 33→34,
  r_urt_r1_corr 50→51, r_urt_rev1 52→53, r_llm_audit1 LAST_OK
  33→34); 31 last-mod disjunctions + r_vfs2_corr's own-mod pin →
  disjunction.
- `| vfs2-rev-1 |` at `## U-ledger` END → 79 last-row
  `| vfs2-rev-1 |` disjunctions + r_vfs2_corr's own-row pin →
  disjunction (its field census now rides its own row); 16
  FAMILIES row-prefix members `"| vfs2-rev-1"` + size bumps.
- Nine-file SUCCESSORS-size census +1 → tuple
  `(57, 50, 48, 45, 44, 41, 51, 53, 40)` propagated to pw2r's
  cases + 12 literal mirrors + 3 string lists
  (r_llm_r1_rev/r_u29/r_llm_r2_corr) + r_fp_rev1's (file,n) table.

## Pins

`kernel/tests/r01a-host/src/r_vfs2_rev1.rs` — 14 tests: bound
derivation + const-provability + no-literal census; four-site
verbatim guard census + pack-line precedence; no-fifth-site sweep
(`len.to_le_bytes` counts, no-RENAME, ACK-pack census); evasion
reach (WRITE arm verbatim + no-bound positional proof); client
typed-refusal census (shell/toolcall/assistant + pull_bounded
Anchors); zero-client-edit mechanical sweep; refused-set SUBSET
proof vs the pull classifier (incl. masked-ERR no-over-refusal +
honest window); residual-name note census (LS arm lacks the name
bound, block_transport admits the class, read-only reach, tmpfs
CREATE transitively safe); report needles; ledger-END row +
fields; sidecar fields; own-mod-LAST + unique; re-aim census
(SUCCESSORS members + sizes, FAMILIES members, nine-tuple +
mirrors + string lists, marker census ≥140 across ≥95 files);
kernel/src zero-drift recount 246 / 147,824 / 570 / 135.

## Gates

Recorded verbatim in `kernel/logs/solo-integration/vfs2-rev-1.cmd.txt`:

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — **GREEN**
- `tools/check-abi-freeze.sh` — **PASS**
- `cargo check -p veridian-kernel` — **clean**
