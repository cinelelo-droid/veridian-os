# A-VFS3-CORR — corrective for the vfs2-rev-1 R-VFS2-REV-1-1 finding

Lane: `a-vfs3-corr` · branch `corr/vfs-3` · one commit
`corr vfs-3: ×1` · cut from `hoplite/parion-f1e092d0` tip.
Subject: the vfs2-rev-1 adversarial review of a-vfs2-corr
(`docs/vfs2-rev-1.md`) — finding **R-VFS2-REV-1-1**, the F-VFS-1-2
sentinel class surviving on vfs_server's dirent NAME words.
Scope: `vfs_server/src/main.rs` + `kernel/tests` pins +
docs/tracker — **zero `kernel/src` bytes, zero `tools/` bytes, zero
`pub` items on the frozen surface** (the manifest stays
byte-identical; the bound already lives in
`shared/src/d3_contract.rs` from the a-vfs-corr landing). Sidecar:
`kernel/logs/solo-integration/a-vfs3-corr.cmd.txt`.

Verdict: **CLOSED — FIXED**. A crafted blk-image entry name that
would pack `D3_OP_DONE`/`D3_OP_ERR` mid-row now answers the typed
`d3_vfs_err(D3_VFS_ERR_IO)` refusal at request level — never a
minted sentinel, never a silent censor, never a fabricated name.

---

## R-VFS2-REV-1-1 — FIXED

**Finding.** The F-VFS-1-2 sentinel class survived on vfs_server's
dirent NAME words (word0-3 of the packed `D3_VFS_DIRENT_WORDS` dirent
rows on the `D3_VFS_LS` NEXT-stream). `entry_at` returns blk-image
entry names verbatim and the LS arm staged them raw into `nw` and
packed `nw` into the row. The image validator in
`crates/veridian-vfs-core/src/block_transport.rs` admits every ASCII
byte (`!byte.is_ascii() || byte == b'/'` refuses non-ASCII and `/`
only) plus interior-NUL/duplicate checks — and `is_ascii` passes
`0x35`/`0x37`. A crafted image entry name of **length ≡1 (mod 8)
ending in '5'/'7'** — `5`, `7`, `aaaaaaaa5`, 17- and 25-char forms —
packs word0-3 as `D3_OP_DONE`/`D3_OP_ERR` verbatim: every later LS
row is censored on every session's pull — the exact class
a-vfs-corr closed for tmpfs names and a-vfs2-corr closed for the
length twin. Lapse-band words are unreachable via ASCII names (top
byte ≤0x7F) but sit in the bound's refused set regardless.

**Census — every vfs_server name-pack site.** The bound covers the
whole class, not one site:

| site | leg | name's wire path |
|---|---|---|
| `vfs_server/src/main.rs` LS arm | dirent words 0-3 | `nw` built from `entry_at(i)` name, packed `buf[wlen..wlen + 32].copy_from_slice(&nw)` — **the sole reply-leg name pack** |
| `vfs_server/src/main.rs` STAT arm | reply `[len, type]` | `entry_by_name` resolves the name request-side; the reply stages only `size` + `D3_VFS_TYPE_FILE` — no name bytes leave |
| `vfs_server/src/main.rs` OPEN arm | reply fd word | name already transits the `:666` request bound `d3_wire_name_ok(&name)` (refused → `malformed`) |
| blk leg | sectors | serves sectors, not dirent metadata |

Guarding the one row-assembly pack closes the class: every LS
dirent row's name words transit exactly this site.

**Encoding choice — refusal, never re-encoding.** Identical to the
twins: the pull wire has no escape/framing for an ambiguous payload
word (F-7 restriction), so the fix is the same serve-side bound the
tmpfs twin carries — `d3_wire_name_ok` (a-vfs-corr's `pub const fn`
in `shared/src/d3_contract.rs`; the refused set derived from
`D3_OP_DONE`/`D3_OP_ERR`/`crate::syscall_abi::is_lapse_word`, never
literals, plus the NUL-padding/control-byte/`/`/`:`/`..`
edge-whitespace name classes) — consulted on the **built 32-byte
wire field** `&nw`, ahead of the pack line, with the identical
request-level refusal:

```rust
// vfs_server/src/main.rs — D3_VFS_LS arm, ahead of the verbatim pack
if !d3_wire_name_ok(&nw) {
    err_marker(op, "wire-ambiguous-name");
    return d3_vfs_err(D3_VFS_ERR_IO);
}
buf[wlen..wlen + 32].copy_from_slice(&nw);
```

**Posture — the a-vfs2-corr bound verbatim.** *The file exists, its
row is unservable.* The request aborts with the typed ERR word
before `arm_pull` — no partial listing is staged, so it is never a
silent censor of the rest of the directory. Skip-the-entry was
rejected (a silently censored row is strictly worse than a typed
refusal). Mint-on-load was rejected (the image validator's ASCII
alphabet is a load contract, not a wire contract — the wire field
is bounded at serve time, where the wire alphabet is defined).
Note the bound also refuses `/` and `:` — an image entry so named
was already unaddressable via OPEN (the `:666` request bound
refuses its name), so the row's refusal changes no
client-reachable surface.

**Client lockstep — zero client edits.** Every dirent-row reader
already lands the typed refusal on this exact reply shape: shell's
`fs_is_err` masked-ERR leg (`w & 0xffff_ffff == D3_OP_ERR`) and its
`ls` drain's typed "refused wire-ambiguity", toolcall `ls_rows`'s
`PullDrain::Ambiguous → Err(0)` mid-row refusal plus its `nameb`
decode of row words 0-3, assistant's `pull_bounded`, and the
`PullWord::Sentinel` classifier. Verified by pin — no client file
moved.

**Mint reach — honestly bounded to crafted-image only.** vfs_server
mutates nothing at runtime: `D3_VFS_CREATE | D3_VFS_WRITE |
D3_VFS_DELETE` fold to `d3_vfs_err(D3_VFS_ERR_READ_ONLY)` on the
wire, and a sentinel-named entry is unaddressable anyway (the
request bound refuses its name). The mint therefore needs a
crafted image, exactly as the finding states — tmpfs names all
transit the CREATE gate's `d3_wire_name_ok(&name)` already.

**Freeze honesty.** The bound predates this lane in §7
(`d3_wire_name_ok` is the a-vfs-corr landing) —
`tools/check-abi-freeze.sh` PASS, manifest byte-identical, no new
`pub` item on the contract.

**Re-aims (equal-or-greater, `Re-aim (a-vfs3-corr)` markers).**
15 union members (14 SUCCESSORS + LAST_OK, all +1 size); 33
last-mod disjunction arms (`last.trim()`/`last == Some`/
`*last_mod`/`mods.last().map`/`m.trim`/`lib[last_pos..]` variants)
plus `r_shell_rev1`'s strict own-mod assert converted to the
disjunction at equal strength; 28 END-sensitive row-chain arms
across `last`/`next_row`/`prev`/`t`/`line`/`rows[idx-1]`/
`last_row.contains`/`!last.contains`/`src.contains` variants; the
pw2r nine-file SUCCESSORS-size census +1 and every mirror
(the three 14-file `(file,n)` tables, the `[59usize,…]` usize
literals → `[60usize,…]` in 14 files, the `"59",…` string lists
in 3 files, the `const LAST_OK: [&str; 36]` → `37` mirrors);
`r_vfs2_rev1`'s `residual_image_name_class_note` retired to
FIXED-shape (guard asserted present + pack-line precedence;
validator/READ_ONLY/tmpfs-transitivity asserts kept);
`r_shell_rev1`'s own_artifacts field census re-aimed onto its own
row. The 16 FAMILIES arrays needed no members — the `| a-` prefix
member already admits `| a-vfs3-corr |` (the a-* corrective rows'
standing admission).

**Gates.** Host suite green (`cargo test --lib`,
`RUST_MIN_STACK=16777216`, from `/tmp`); `tools/check-abi-freeze.sh`
PASS; `cargo check` clean for veridian-kernel, vfs_server, tmpfs,
userland_rt, shell (`x86_64-unknown-none`). TCG/qemu not run —
host-side guard surfaces only (audit-evid-1 precedent); the shape
is pinned verbatim by the host pins.
