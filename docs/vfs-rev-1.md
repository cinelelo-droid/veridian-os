# VFS-REV-1 — adversarial + fidelity review of a-vfs-corr

Lane `rev/vfs-1` (cut from `hoplite/parion-f1e092d0` tip `4af294e7` —
the merged tree carrying `a-vfs-corr`). Claim sources:
`docs/audit-vfs-1.md` (findings F-VFS-1-1..8) and
`docs/a-vfs-corr.md` (the fixes). Review lane: findings are
reported, never fixed — the only edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_vfs_rev1.rs`), this report, one
`## U-ledger` row, the sidecar
(`kernel/logs/solo-integration/vfs-rev-1.cmd.txt`), and
equal-or-greater Re-aims on the pins the lane's own END-mod +
END-ledger-row trip.

Verdict: **SOUND** — findings-filed 0c/0M/2m/1n (0 critical /
0 major / 2 minor / 1 note)

Both fixes verify at source on the merged tree. F-VFS-1-1: all
thirteen armed op arms in EACH provider consult `out[2]` before
consuming args — the serve-loop pair (HELLO/OP_CLOSE) plus all
eleven `serve_op` arms — and the required-word table equals the
per-arm derived arity exactly (re-derived below, not read off the
doc). F-VFS-1-2: the refused set derives from `D3_OP_DONE` /
`D3_OP_ERR` / `is_lapse_word` — no hand-copied literal — mounted at
all six name sites, and the mint battery re-executes refused on the
real `d3_wire_name_ok`. The client-arity cross-census closes the
fresh hole the audit invited: every in-tree vfs/tmpfs-door send
declares 8 words (`call_words`), and the only sub-8 sends in-tree
are `=5` `OP_LOOKUP`/`OP_REGISTER` registry-door calls — a
different alphabet the gate never sees, so no legit client is
bricked. The six notes' dispositions are honest — every
unreachable-by-construction claim's in-tree proof anchor re-verifies
(fd_alloc mark-before-add, positional OP_CLOSE clear, reaper
all-clear). Zero vacuous pins in `r_vfs_corr1`; its audit re-aims
are equal-or-greater. The ABI manifest is byte-identical and the
bound's home (`pub const fn`) is outside the frozen consts/structs
surface — the identical-manifest outcome is honest.

## Findings

- **M1** (minor — pin strength, repaired in this lane):
  `r_vfs_corr1`'s gate census is needle-shaped — thirteen fixed
  guard-row strings plus `count("out[2]") >= 13`. An op arm added
  tomorrow WITHOUT a guard row escapes every pin: the needle set
  does not enumerate arms and the count does not read `out[2]` in
  an ungated arm. Repaired at equal-or-greater:
  `f_vfs_1_1_arm_census_structural` enumerates every top-level arm
  in each provider's two dispatch matches, derives each armed arm's
  required-word count from the `out[i]` indices its body actually
  consumes (literal and slice forms; dynamic indexing is refused
  rather than undercounted), requires a preceding `out[2] < N` row
  with `N >= derived`, and pins the armed-op SET — an arm arriving
  or leaving fails.
- **M2** (minor — residual, recorded not fixed): the dirent row's
  word4 packs the raw `file.len` (`tmpfs/src/main.rs:614`), so a
  file of exactly `0x35`/`0x37` bytes still mints a DONE/ERR word
  mid-row; `stages[idx][0..8]` = `files[f].len` puts the same word
  at STAT reply word0. The corr closed the name-word mint (the
  finding's class); the sibling length field remains. Posture
  verified honest: a mid-row sentinel classifies `Ambiguous`
  (`pull_bounded`), and every in-tree drain lands a typed refusal —
  shell `refused wire-ambiguity` / toolcall `Err(code-or-0)` — never
  a silently-truncated listing reported clean. `pinned:
  dirent_byte_len_residual_posture`.
- **N1** (note — documentation): the corr doc's needs-table
  mislabels two arg lists: WRITE has no `name triple` (fd, len,
  five payload words) and SEEK's order is `fdv, whence, delta` not
  `fdv, delta, whence`. The gate rows themselves are right (WRITE<8,
  SEEK<4 — derived arity agrees).

## Per-claim verdicts

| # | claim | verdict |
|---|-------|---------|
| 1 | F-VFS-1-1: every armed op arm consults `out[2]` | **VERIFIED.** The structural arm census on the merged tree: each provider arms exactly the thirteen expected ops — `match w0` (serve loop): HELLO, OP_CLOSE; `match op` (serve_op): NEXT, OPEN, READ, READ_BULK, CLOSE, LS, STAT, SEEK plus the trio arm (vfs `CREATE|WRITE|DELETE` — read-only refuse, consumes no args) / tmpfs's single arms. Per-arm derived requirement (max consumed `out[i]` index − 3) equals the gate table on every arg-consuming arm: name ops read `out[5..9]` → 5; READ/READ_BULK `out[5],out[6]` → 3; SEEK `out[5..8]` → 4; WRITE `out[5],out[6],out[7..12]` → 8; CLOSE `out[5]` → 2; NEXT/LS/HELLO/OP_CLOSE consume none → 1. Off-by-one shape is right: `out[2] < N` admits exactly-declared sends and refuses one-short via `short_args`'s `malformed` — the sibling typed alphabet (`fn short_args(op:u64)->u64{err_marker(op,"short-args");d3_vfs_err(D3_VFS_ERR_MALFORMED)}` in both providers). `out[2]` is kernel-authored `1 + extra_words` with `extra_words > 7` refused (`kernel/src/syscall/mod.rs:220-243, :3362-3385`) — delivered length is unforgeable upward, and declared-short is truly-short under all-or-nothing copyout. The `out[6]==0` belts on READ/READ_BULK are kept ×2 per provider — honestly named: a fully-declared `len==0` delivers the zero, `out[2]` can't see it. The `<1` rows never fire (`out[2] ∈ [1,8]`) — uniform guard shape, harmless. |
| 2 | F-VFS-1-2: sentinel-name mint refused, derived from constants | **VERIFIED.** `d3_wire_name_ok` (`d3_contract.rs:427-477`) refuses: non-NUL-padded fields, control bytes `0x01..=0x04`, `/`, `:`, exact `..`, edge whitespace, and any of the four packed words `== D3_OP_DONE \|\| == D3_OP_ERR \|\| is_lapse_word` — the sentinel set is DERIVED (`crate::syscall_abi::is_lapse_word` consulted verbatim; pin asserts no `0xFFFFFFFFFFFFFFEC` literal). Mounted at all six name sites (vfs OPEN/STAT :665/:801; tmpfs OPEN/CREATE/STAT/DELETE :418/:436/:625/:673) — the mint arm (tmpfs CREATE) is inside the set. Mint battery re-executed on the real fn: `\x35`/`\x37`/`'5'`/`'7'`/lapse-band (word0 and word1)/control bytes at edge and interior/grammar chars/`..`/edge-whitespace/interior-NUL all refuse; `file5.txt`, `a\x37b`, `a\x35b`, `a.b`, `a b`, `..x`, `.` and the masked-ERR-shaped word (`[0x37,'a'..'f',0x05]` → word0 = masked-ERR-class, which is DATA on the pull wire's exact-word alphabet) all mint — no over-refusal, no under-refusal. `tmp:`/`blk:` prefixes are `resolve_ns`-stripped before the wire, so `tmp:a.b`/`tmp:file-1` mint (`a.b`/`file-1` arrive at the gate) — grammar parity holds. M2 records the sibling `byte_len` residual; the name-word class the finding scoped is closed. |
| 3 | Arity cross-census: required-word table vs real sends | **VERIFIED — no in-tree client bricked.** Every vfs/tmpfs-door send rides `call_words`/`call_words_deadline` (`msg.info.length = 8`, `userland_rt/src/lib.rs:335/:348`; blk's own `call_words` `:2354`) — 8 ≥ the table max (WRITE=8). `toolcall`/`shell` never declare `info.length` at all (0 occurrences each — all sends ride the shared helper). The only sub-8 declarations in-tree are `=5`, and each names a registry op within its send's context: `lookup_service`/`register_service` (`:641`/:669, `OP_LOOKUP`/`OP_REGISTER` word0) and blk `:1753`/`:1297` (same two ops) — the registry door's own alphabet, which this gate never sees. `vfs_bind`, `exec_cat`, `exec_write`, `u17_read_bytes`, `fs_write_all`, blk's `vfs_client_leg` all declare 8. |
| 4 | F-VFS-1-3: fd_alloc mark-before-add (unreachable-by-construction today) | **VERIFIED + honest.** `tfds[idx][h] = Some(TFd{` at tmpfs:338 precedes `sess.add_fd(idx, h as u64 + 1)?` at :345; the twin-first-free pairing the unreachable claim stands on re-verifies: OP_CLOSE clears positionally (:283-285) and the reaper clears all (:253-255). The disposition names its in-tree proof and the claim holds on this tree. |
| 5 | F-VFS-1-4: stale-out lap (carried, in-entitlement) | **VERIFIED + honest.** `w0 = reply_one(door, reply, &mut out);` unconditional in both serve loops; `let tid = out[0];` per-lap. The added gate reads the same `out[2]` the lap dispatches on — the hazard class is unchanged by the fix, correctly carried. |
| 6 | F-VFS-1-5: `d3_vfs_val` unmasked `payload << 32` (fix-deferred) | **VERIFIED + honest.** `d3_contract.rs` keeps the unmasked shift; vfs SEEK replies `d3_vfs_val(D3_OP_ACK, new_off)` / `(D3_OP_ACK, clamped)` (:846/:853) — crafted-input reach only, as recorded. |
| 7 | F-VFS-1-6: DELETE leaves token/binding/residue (carried) | **VERIFIED + honest.** tmpfs DELETE :680-684 sets `used=false`, `name_len=0`, ACKs — POSIX-adjacent shape as recorded. |
| 8 | F-VFS-1-7: partial-dst posture is client-shaped (fix-deferred) | **VERIFIED + honest.** `shell/src/main.rs:997` `fs_write_all` exists; no abort/commit op was minted on the wire (`D3_VFS_COMMIT` absent — the alphabet is untouched). |
| 9 | F-VFS-1-8: transport fds share pid 7 (carried) | **VERIFIED + honest.** `vfs_server/src/main.rs:479` `VfsClient::new(ProcessId::new(7))`. |
| 10 | Pin strength: no vacuous pins; re-aims equal-or-greater | **VERIFIED.** `r_vfs_corr1` has no vacuous pin: the mint battery executes the real `d3_wire_name_ok` (deleting the gate reopens every refusal assert), guard-row needles and `ifout[6]==0` counts trip on row deletion, and `!body.contains("0xFF..EC")` trips on hand-literal regressions. Audit re-aims land equal-or-greater: the zero-read-sites census became a positive gate census (asserts presence, not absence), the mint anchor became the refused-class census + executed battery, and the write-trio count honestly re-based 2→3 (the guard row names the op; the shared read-only arm stays the one real arm — `count == 3` verified on this tree: use-line + guard + arm). M1 files the needle-shape escape; repaired in this lane's pin file. |
| 11 | Freeze honesty: zero wire-shape change, manifest byte-identical | **VERIFIED.** `tools/check-abi-freeze.sh` PASS — derived surface byte-identical to `conformance/abi-freeze-1.0.manifest.txt`. The manifest covers `pub const NAME:` decls and `pub struct` field lists only (`tools/freeze_manifest.py` CONST_RE/STRUCT_RE); `d3_wire_name_ok` is a `pub const fn` — no manifest entry can cover it, so identical is the honest outcome rather than an escape, and no amendment/re-baseline was required. The refusal rides the existing `malformed` alphabet — no new op, no new reply word, no encoder minted (`pub const fn d3_vfs_*` count still 6). |

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml` — green (see sidecar tail).
- `tools/check-abi-freeze.sh` — PASS (frozen surface identical to committed manifest).
- `cargo check` clean: `veridian-kernel` default + `--features pci-program` (`x86_64-unknown-none`), `shared`, `userland_rt`, `vfs_server`, `tmpfs` — see sidecar tails.
