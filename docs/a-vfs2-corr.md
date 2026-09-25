# A-VFS2-CORR — corrective for the vfs-rev-1 M2 carry

Lane: `a-vfs2-corr` · branch `corr/vfs-2` · one commit
`corr vfs-2: ×1` · cut from `hoplite/parion-f1e092d0` tip `ec1d9eb8`.
Subject: the vfs-rev-1 adversarial review of a-vfs-corr
(`docs/vfs-rev-1.md`, verdict **SOUND — 0c/0M/2m/1n**) — the M2
(minor) carry. Scope: `tmpfs/` + `vfs_server/` + `userland_rt/` +
`kernel/tests` pins + docs/tracker — **zero `kernel/src` bytes, zero
`tools/` bytes, zero `pub` items on the frozen surface** (the
manifest stays byte-identical). Sidecar:
`kernel/logs/solo-integration/a-vfs2-corr.cmd.txt`.

Verdict: **CLOSED** — F-VFS-REV-1-M2 fixed on both provider twins;
the mint battery re-executed on the REAL mounted bound refuses a
`0x35`-byte file's dirent (typed `D3_VFS_ERR_IO` at request level —
never a mid-row DONE), and every length-word reader keeps its
existing typed-refusal path unchanged.

---

## F-VFS-REV-1-M2 (minor) — FIXED

**Finding (verbatim carry, docs/vfs-rev-1.md §Findings).** The dirent
row's `byte_len` word packs the RAW `file.len` — a file of exactly
`0x35`/`0x37` bytes mints a word colliding with `D3_OP_DONE` /
`D3_OP_ERR` mid-row (the same class a-vfs-corr closed for names via
`d3_wire_name_ok`; the LENGTH field was left packing raw). STAT's
word0 is the same field on the `[len, type]` pull.

**Census — every length-word pack site tree-wide.** Four sites, all
on the two provider serve loops; no third producer exists (the blk
leg serves sectors, not dirent metadata):

| twin | arm | word | verbatim pack line |
|---|---|---|---|
| `tmpfs/src/main.rs` | `D3_VFS_LS` | dirent word4 | `buf[wlen + 32..wlen + 40].copy_from_slice(&file.len.to_le_bytes());` |
| `tmpfs/src/main.rs` | `D3_VFS_STAT` | reply word0 | `stages[idx][0..8].copy_from_slice(&files[f].len.to_le_bytes());` |
| `vfs_server/src/main.rs` | `D3_VFS_LS` | dirent word4 | `buf[wlen + 32..wlen + 40].copy_from_slice(&size.to_le_bytes());` |
| `vfs_server/src/main.rs` | `D3_VFS_STAT` | reply word0 | `stages[idx][0..8].copy_from_slice(&size.to_le_bytes());` |

**Encoding choice — the wire discipline prescribes refusal, never
re-encoding.** The names precedent and F-7's serve-loop restriction
("payload words in the sentinel/lapse set are unrepresentable on the
D3 NEXT-stream" — `vfs_server/src/main.rs` ~:955) settle it: the
pull wire has no escape/framing for an ambiguous payload word —
`d3_wire_name_ok` refuses names in the refused set, so the length
field gets the identical bound. No new encoding was invented; the
raw `to_le_bytes` pack lines stand verbatim (in-bounds lengths mint
unchanged).

**Fix.** One bound, in the pull-wire's home crate, outside §7:

```rust
// userland_rt/src/d3_len.rs
pub const fn d3_wire_len_ok(len: u64) -> bool {
    !(len == D3_OP_DONE || len == D3_OP_ERR || is_lapse_word(len))
}
```

— `D3_OP_DONE`/`D3_OP_ERR`/`is_lapse_word` imported from the frozen
`veridian_shared::{d3_contract, syscall_abi}` — the refused set is
DERIVED, never literal (no `0x35`/`0x37`/`u64::MAX` in the file's
code). The masked v2 ERR reply `0x37 | code<<32` is provably Data
(it is none of DONE / bare ERR / lapse) — no over-refusal.

Guard mounted identically at all four sites, ahead of the pack:

```rust
// a-vfs2-corr/F-VFS-REV-1-M2: a byte_len the pull wire would read
// as a sentinel/lapse word can never be staged — typed refusal at
// request level, never a minted DONE mid-row, never a fabricated
// length.
if !d3_wire_len_ok(file.len) {
    err_marker(op, "wire-ambiguous-len");
    return d3_vfs_err(D3_VFS_ERR_IO);
}
```

(tmpfs LS shown; tmpfs STAT binds `files[f].len`, vfs_server arms
bind `size`.) `D3_VFS_ERR_IO` (12) is the refusal code — the provider
cannot stage an honest reply for that entry; the request is
well-formed (`MALFORMED` would misstate), and no new code is
reachable under the freeze. The refusal lands BEFORE any `arm_pull`,
so no partial row set is ever served — no silent censor, no
fabricated substitute word.

**Client lockstep — zero client edits.** Every word4/word0 reader
already lands a typed refusal on the masked ERR at request level
(and keeps its mid-row Ambiguous posture for any other producer):

- `shell/src/main.rs` `fs_ls` — `r != D3_OP_CHUNK` → the
  masked-ERR leg `w & 0xffff_ffff == D3_OP_ERR` in `fs_is_err` →
  typed `u15_err`; `fs_stat_pair`/`fs_stat_typed` — `fs_is_err(r)`
  and `fs_is_err(len)` legs → `Err(w)`; `du`/`find`/`fs_status` —
  `pull_bounded` drains.
- `userland_rt/src/toolcall.rs` — `ls_rows` keeps `row[4]` decode
  inside `PullDrain::Done` rows only; `exec_stat` rides
  `pull_bounded`; `PushDrain`-classified refusal output.
- `assistant/src/main.rs` `fs_stat_len` — `pull_bounded` → `None`
  on the refused reply.
- `userland_rt/src/lib.rs` pull machinery — `PullWord::Sentinel` /
  `PullDrain::Ambiguous{got, word}` unchanged; the bound removes the
  mint, the drain semantics are untouched.

**Mint battery — re-executed on the REAL production bound.**
`kernel/tests/r01a-host/src/r_vfs2_corr.rs` mounts
`userland_rt/src/d3_len.rs` verbatim (`#[path]`) and executes
`crate::d3_len::d3_wire_len_ok` — the function both providers call:

- refused: `D3_OP_DONE` (0x35), `D3_OP_ERR` (0x37),
  `SYS_ERR_IPC_CANCELLED`, `LAPSE_BAND_FLOOR`, `LAPSE_BAND_FLOOR+1`,
  `+0x40`, `u64::MAX`, `u64::MAX-1` — all refuse;
- admitted (honest mint): `0`, `1`, `0x34`, `0x36`, `0x38`,
  `d3_vfs_err(1)`, `d3_vfs_err(12)` (masked v2 ERR shapes are Data),
  `0x1000`, `u64::MAX >> 8`;
- serve-arm projection `len → if !d3_wire_len_ok(len) { d3_vfs_err(D3_VFS_ERR_IO) } else { len }`:
  `0x35`/`0x37`/`LAPSE_BAND_FLOOR` answer `0x37 | (12<<32)` —
  `d3_vfs_err_reply(w)`, `d3_vfs_err_code(w) == 12`, `w != D3_OP_DONE`,
  `w != D3_OP_ERR`, `!d3_vfs_is_err(w)` — a `0x35`-byte file's dirent
  **no longer mints DONE**; honest lengths project to themselves.

**Freeze honesty.** `d3_wire_len_ok` is `pub const fn` in
`userland_rt/src/d3_len.rs` — outside the §7 watched surface, so the
manifest is byte-identical and the freeze gate is unmoved. A
`shared/src/d3_contract.rs` promotion is an §8-amendment-shaped
change — the architect's call, not a lane's.

## A-NOTES

**A-VFS2-1 — listing-level refusal vs per-entry skip.** The bound
refuses the whole LS request when one entry's length is
unservable — skipping the entry would silently censor the listing
(the `+N more` marker would under-count truthfully-stored files).
Request-level ERR is the M2 posture the review's doc prescribes:
mid-row ambiguous ⇒ typed refusal.

**A-VFS2-2 — write-side refusal deliberately rejected.** A file's
length is honest state; CREATE/WRITE must not refuse a legitimate
53-byte file, and the blk leg mints files image-side. The bound sits
at the serve leg where the unservable word would be minted — the
only uniform point.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — GREEN.
- `tools/check-abi-freeze.sh` — PASS (manifest byte-identical; no
  watched-file `pub` item added).
- `cargo check -p veridian-kernel`, `-p userland_rt`, `-p tmpfs`,
  `-p vfs_server` — clean.

## Re-aims (equal-or-greater, `Re-aim (a-vfs2-corr)` markers)

- `r_vfs_rev1.rs` `dirent_byte_len_residual_posture` — residual pins
  kept verbatim + bound-guard asserts adjoined (the posture closes:
  guard precedes pack on both twins).
- 78 `## U-ledger` last-row asserts admit `| a-vfs2-corr |`.
- 42 last-mod admissions: 14 `const SUCCESSORS` + `LAST_OK` unions
  (+1 member each, sizes re-derived), 15 `trim() ==` disjunctions,
  6 `last == Some(_)` disjunctions, 4 `mods.last().map` disjunctions
  (incl. `r_evid_r1_corr`'s own-mod strict → disjunction), 3
  `*last_mod` disjunctions, `r_u28`'s `m.trim()` census.
- pw2r nine-file SUCCESSORS-size census +1 → `(54, 47, 45, 42, 41,
  38, 48, 50, 37)` + every mirror literal/list re-derived.
- LoC cells: `r_lo_audit1` + `r_urt_audit1` (tmpfs 699→714,
  userland_rt/src/lib.rs 685→690).
