# VFS3-REV-1 — adversarial review of corr/vfs-3 (a-vfs3-corr)

Lane: `vfs3-rev-1` · branch `rev/vfs-3` · one commit `rev vfs-3: ×1` ·
cut from `hoplite/parion-f1e092d0` at merge `ec36f365` (corrective
`037a78b5`). Subject under review: the a-vfs3-corr corrective for
**R-VFS2-REV-1-1** — the F-VFS-1-2 sentinel class surviving on
vfs_server dirent NAME words (word0-3 of the packed `D3_VFS_LS`
dirent rows): `entry_at` returns blk-image entry names verbatim and
the LS arm packed them raw into the row — the image validator
(`crates/veridian-vfs-core/src/block_transport.rs`) admits every
ASCII byte, `0x35`/`0x37` included, so a crafted image entry name
minted `D3_OP_DONE`/`D3_OP_ERR` mid-row. The fix consults
`d3_wire_name_ok(&nw)` ahead of the pack line at the single
name-pack site, answering `err_marker(op, "wire-ambiguous-name")` +
`d3_vfs_err(D3_VFS_ERR_IO)` at request level — claimed zero client
edits, zero wire changes, zero kernel/src bytes. Claims source:
`docs/a-vfs3-corr.md` + `docs/vfs2-rev-1.md`.

Verdict: **findings-filed — 0c/0M/0m/2n**. All seven review items
re-derived at mechanism level on the merged tree — the lane's own
pin text never trusted (the vfs2-rev-1 lesson: that review found
this very residual, so the census is adversarial, not clerical).

REVIEW — never fix: zero `kernel/src` bytes, zero `shared/src`
bytes, zero `tools/` bytes changed by this lane.

## Per-item verification

### Item 1 — sole-site census adversarial: **VERIFIED**

Every vfs_server path writing bytes the client decodes as dirent
NAME words enumerated mechanically (`code()` — `//` comments
stripped before flattening, so a comment can never fake a census
row):

- `buf[wlen..wlen + 32].copy_from_slice(&nw)` — **count == 1** —
  the LS dirent arm (`vfs_server/src/main.rs:811`). The only
  wire-bound name write.
- `entry_at(` — **count == 1** — the sole image-side name producer
  has exactly the one caller (`:780`, inside the LS arm).
- `.copy_from_slice(&name[` — **count == 1** — the `:797` nw build
  (local buffer, guarded before it reaches the wire).
- `copy_from_slice(&words[i].to_le_bytes())` — **count == 1** —
  the `:949` request-word → name decode (request input; bound at
  `:666`/`:823` on the OPEN/STAT legs).
- STAT arm packs `[size.to_le_bytes(), D3_VFS_TYPE_FILE.to_le_bytes()]`
  verbatim (`:837-838`) — no name leg on the reply; the request
  name transits `entry_by_name` under the `:823` request bound.
- OPEN replies an fd word (`:686-690`); READ/READ_BULK serve
  staged sector words (honest payload); CREATE/WRITE/DELETE →
  `D3_VFS_ERR_READ_ONLY` (`:909`).
- Every `err_marker` reason is a string literal — `err_marker(op,`
  /`err_marker(w0,` call count equals the literal-quoted count —
  **no error path echoes the request name on the wire**.

No second site. The hole the census was hunting does not exist.

### Item 2 — guard position: **VERIFIED**

The consult fires AHEAD of the pack on the identical buffer —
verbatim adjacency in the flat code:

```
nw[..nlen].copy_from_slice(&name[..nlen]);
if !d3_wire_name_ok(&nw) {
    err_marker(op, "wire-ambiguous-name");
    return d3_vfs_err(D3_VFS_ERR_IO);
}
buf[wlen..wlen + 32].copy_from_slice(&nw);
```

The bound consults `&nw` — the SAME 32-byte wire field being
packed (`d3_wire_name_ok(&nw)` count == 1), not the
pre-transformation `name` slice. Ordering proven: name-build `<`
guard `<` pack `<` the arm's `arm_pull` — the refusal `return`
exits before the stream ever arms, so the client never drains a
hung window.

### Item 3 — refusal parity: **VERIFIED**

Identical refusal path to the tmpfs twin — the tmpfs LS row
refusal is the same shape verbatim:

```
tmpfs :615  if !d3_wire_len_ok(file.len) {
                err_marker(op, "wire-ambiguous-len");
                return d3_vfs_err(D3_VFS_ERR_IO);
            }
vfs   :807  if !d3_wire_name_ok(&nw) {
                err_marker(op, "wire-ambiguous-name");
                return d3_vfs_err(D3_VFS_ERR_IO);
            }
```

Same `err_marker` + typed `d3_vfs_err(D3_VFS_ERR_IO)` + `return`
before `arm_pull`. (tmpfs needs no LS name bound: every tmpfs name
is minted through the request-level `d3_wire_name_ok(&name)` gate
at CREATE/OPEN/STAT/DELETE — count == 4 — a refused name can
never exist there; vfs_server's names come from the untrusted
image, so the consult at the row is the required site.)

Client legs land typed — re-derived, not trusted:

- `userland_rt/src/lib.rs` `d3_pull_word` classifier:
  `w == d3_contract::D3_OP_DONE || d3_contract::d3_vfs_is_err(w)` —
  exact-`==` Sentinel; `is_lapse_word(w)` → `Lapsed`.
- `pull_bounded`: `PullWord::Sentinel` before `want` →
  `PullDrain::Ambiguous { got, word }` — typed, never a hang.
- `userland_rt/src/toolcall.rs` `fs_is_err`: `w & 0xffff_ffff ==
  d3::D3_OP_ERR` — masked-ERR read; `ls_rows` → `Err`/refused
  wire-ambiguity marker.
- `shell/src/main.rs` `fs_is_err`: `w & 0xffff_ffff == D3_OP_ERR`
  — the masked-ERR leg lands the typed ERR on every LS reader
  (`fs_arm_err` shape).

A refused row therefore lands as a typed ERR response — never a
mid-row DONE mint, never a silent truncation, never a hang.

### Item 4 — refused-set derivation + sibling class: **VERIFIED**

`shared/src/d3_contract.rs:427` — `pub const fn
d3_wire_name_ok(name: &[u8; 32]) -> bool`: NUL-padding discipline,
control bytes `0x01..=0x04`, `/`, `:`, `..`, edge whitespace, and
every packed word in `{D3_OP_DONE, D3_OP_ERR} ∪ lapse band` via
`word == D3_OP_DONE || word == D3_OP_ERR ||
crate::syscall_abi::is_lapse_word(word)` — derived from the frozen
constants (`d3_contract.rs:106-112`, `syscall_abi.rs:541-551`,
`LAPSE_BAND_FLOOR = SYS_ERR_IPC_CANCELLED = u64::MAX - 19`), never
`0x35`/`0x37`/`u64::MAX` literals in the body. Const-provable:
`"5"` (word0 DONE), `"aaaaaaaa7"` (word1 ERR), word3 DONE, and an
all-`0xFF` lapse-band name all refuse at compile time; a name
containing byte `0x37` whose word is not ≡ `0x37` mod 2^32 is
admitted — no over-refusal (and a masked-ERR word
`[0x37,0,0,0,…]` is unmintable through names regardless: the
interior NULs trip the padding rule first — consistent with the
pull wire's exact-`==` DATA classification, F-D3-A-3).

Sibling sentinel class — closed: a name byte reaches only words
0-3 of the row. word4 `byte_len` carries the a-vfs2-corr
`d3_wire_len_ok(size)` bound (`:791`); word5 `type` is the
`D3_VFS_TYPE_FILE` constant (`:813`). The pull wire has no
out-of-band row-class byte or trailing delimiter — the six packed
words are the only carrier, and every word that could mint a
sentinel is bound or constant.

### Item 5 — posture honesty: **VERIFIED**

"file exists, row unservable" is the a-vfs2-corr bound verbatim —
typed refusal at request level, never a minted DONE mid-row,
never a silent censor, never a fabricated name.

Delta vs the tmpfs twin — documented, not fixed (finding N-2):
the vfs_server refusal fires per row INSIDE the listing loop, so
one crafted-image name aborts the WHOLE LS window — the refused
entry shadows itself and every sibling after it. tmpfs's posture
is weaker but structurally sufficient: a refused name can never
be minted there (CREATE gate), so no row can refuse. The
vfs_server reach is crafted-image only — the provider is
read-only on the wire (`CREATE`/`WRITE`/`DELETE` →
`D3_VFS_ERR_READ_ONLY`), and a sentinel-named entry is
additionally unaddressable by name (the `:666`/`:823` request
bounds refuse it before `entry_by_name`).

### Item 6 — escape census: **VERIFIED**

`git diff ec36f365^ ec36f365 -- kernel/src shared/src tools/` —
**empty**. The merge moved zero bytes outside
vfs_server+tests+docs+logs+tracker: no new mints, no wire op, no
frozen-surface drift (the bound already lived in
`shared/src/d3_contract.rs` from a-vfs-corr — ABI-freeze manifest
byte-identical). kernel/src recount stays at merged truth: **246
files / 147,824 LoC / 570 lexical `unsafe` / 135 `asm!`**.

### Item 7 — residual-class sweep: **VERIFIED**

After this fix, no provider-side byte source can mint a sentinel:

- dirent names — bound (this corrective);
- dirent lengths — bound (a-vfs2-corr);
- dirent types — constant;
- blk sector contents — honest payload: the READ legs serve
  staged sector words verbatim, and the F-7 restriction
  (`vfs_server/src/main.rs:983-995`) documents verbatim that
  payload words equal to sentinels are unrepresentable on the
  wire — a protocol restriction, not a bug;
- request-side name decodes — input, guarded at `:666`/`:823`.

Names were the last structured echo. The structured-echo class is
closed.

## Findings filed

- **N-1** — the F-7 sentinel-in-payload wire restriction stands:
  payload words equal to `D3_OP_DONE`/`D3_OP_ERR`/lapse-band are
  unrepresentable on the D3 NEXT pull wire (no escape/framing) —
  standing documented restriction, unchanged by this corrective;
  names were the only structured echo remaining, now bound.
- **N-2** — posture delta vs the tmpfs twin: one refused
  crafted-image name aborts the entire LS listing (listing-wide
  reach, stronger than tmpfs's can't-exist mint bound) —
  documented posture, the architect dispositiones.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — GREEN
- `tools/check-abi-freeze.sh` — PASS
- `cargo check` clean — veridian-kernel, vfs_server, tmpfs,
  userland_rt, shell
- TCG legs not run — host-side review surface
  (audit-evid-1/fp-rev-1 precedent)

Verbatim tails: `kernel/logs/solo-integration/vfs3-rev-1.cmd.txt`.

Re-aim census: 113 prior pin files, 246 `// Re-aim (vfs3-rev-1):`
markers — 15 SUCCESSORS/LAST_OK unions (+1 member, +1 size each;
LAST_OK 37→38), 16 FAMILIES row unions +1, ~87 END-row/next-row
whitelist chains admitted `| vfs3-rev-1`, ~51 last-mod disjunctions
admitted `pub mod r_vfs3_rev1;` (incl. r_shell_rev1's `==` arm),
pw2r nine-file tuples +1 (61/54/52/49/48/45/55/57/44) + usize and
string mirrors (assert needles re-derived).
