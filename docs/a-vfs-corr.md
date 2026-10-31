# a-vfs-corr — the audit-vfs-1 corrective

Lane: `corr/vfs-1` over `hoplite/parion-f1e092d0`. One commit
`corr vfs-1: ×8`. Sidecar `kernel/logs/solo-integration/a-vfs-corr.cmd.txt`.
Report pins `kernel/tests/r01a-host/src/r_vfs_corr1.rs`; audit pins
re-aimed at equal-or-greater under `// Re-aim (a-vfs-corr):` markers.

This lane closes the two minors filed by `docs/audit-vfs-1.md` and
records the six notes' dispositions. **Zero wire-shape change**: no
new op, no new reply word, no reply-format change — the length gate
emits the existing `malformed` refusal and the name bound tightens
an existing alphabet (same class as A-V1-6's wire-name bound).

## F-VFS-1-1 (minor) — `out[2]` consults on every armed op arm

Both serve loops now consult `out[2]` — the sender's declared
`1 + extra_words` — on **every** armed op arm before its args are
consumed. Each arm declares the arg-word count its shape needs; a
send that declares fewer is refused typed `malformed`, the same
alphabet the sibling bounds answer.

Per-op declared needs (identical for both providers):

| op | needs |
|---|---|
| D3_VFS_HELLO / D3_OP_CLOSE / D3_OP_NEXT / D3_VFS_LS | 1 |
| D3_VFS_CLOSE | 2 (`fdv`) |
| D3_VFS_READ / D3_VFS_READ_BULK | 3 (`fdv`, `len`) |
| D3_VFS_SEEK | 4 (`fdv`, `delta`, `whence`) |
| D3_VFS_OPEN / D3_VFS_STAT / D3_VFS_CREATE / D3_VFS_DELETE | 5 (name) |
| D3_VFS_WRITE | 8 (`fdv` + name triple + `len` + `payload`) |

Mechanism: `fn short_args(op) -> u64` (one helper per provider,
next to `err_marker`) emits `err_marker(op, "short-args")` +
`d3_vfs_err(D3_VFS_ERR_MALFORMED)`. Match-guard rows carry the gate:

- serve loop: `D3_VFS_HELLO`, `D3_OP_CLOSE` precede the bind arms;
- `serve_op`: one guard row per armed op (`D3_OP_NEXT`, OPEN, READ,
  READ_BULK, CLOSE, LS, STAT, SEEK, CREATE, WRITE, DELETE), then the
  unguarded arms run exactly as before — the read-only trio shares
  its arm and is gated by its three rows.

`out[2]` is kernel-delivered — the sender's declared
`1 + extra_words` — so the gate reads truth the client cannot
forge upward: a declared-short send really did arrive short, and
refusing it typed is the honest answer.

**Belt kept, named honestly:** the READ arms' `out[6] == 0` guards
stay (`tmpfs:481/516`, `vfs_server:693/730`). `out[2]` caps at 8 —
a fully-declared `len == 0` read is only refused by the belt.

Evidence: WRITE no longer ACKs a zero-padded payload from a
3-word declared send; SEEK no longer ACKs whence-only-as-offset-0;
CLOSE no longer ACKs `fdv = 0`; the name ops no longer resolve
zero-tail prefix-collided names. Every arm reads `out[2]` before
any arg word — pin census, not a needle.

## F-VFS-1-2 (minor) — `d3_wire_name_ok` grows the refused classes

The wire-name bound in `shared/src/d3_contract.rs` — the single
authority A-V1-6 unified — now refuses, after the NUL-padding scan:

- **control bytes `0x01..=0x04`** at any name position (same low
  band the arg-word contract burns on the wire);
- **`/` and `:`** — the namespace grammar's separators (a name
  carrying them could mint a path fragment);
- **`..` as an exact name** — the traversal token;
- **leading or trailing whitespace** — matching the arg-split
  grammar (interior space stays admitted — unreachable through
  `args`/`resolve_ns` and not a sentinel class);
- **every packed name word aliasing a wire sentinel** — word0..3
  exact-compare against `D3_OP_DONE`/`D3_OP_ERR` and
  `crate::syscall_abi::is_lapse_word`, the band constants being the
  derivation source (no hand-listed literals).

A name minting `word0 == D3_OP_DONE` (`\x35` — including ASCII `'5'`)
or `word0 == D3_OP_ERR` (`\x37`/`'7'`) is unmintable; no dirent row
can mint the DONE/ERR/lapse alphabet that censors every bound
session's pull. Single-char `'5'`/`'7'` names refuse by design —
they *are* the sentinel words. `"file5.txt"` (mid-word `0x35` byte)
still mints: the check is word-exact, matching the pull legs'
`w == D3_OP_DONE`/`w == D3_OP_ERR` shape.

**Amendment check**: fail-closed hardening of an existing bound —
op alphabet and reply words untouched → no §8 escalation. The gate
never got stricter than the client's own mint path (bytes `'5'`/`'7'`
mid-name mint; only the refused classes above fail), and never
looser than the sentinel class (the refused set derives from the
constants — a band re-target propagates).

## F-VFS-1-3..8 — dispositions (notes; reach verified on this tree)

- **F-VFS-1-3 — fix-deferred** (unreachable-by-construction today):
  `fd_alloc`'s mark-before-`add_fd` order stands (`tmpfs` fd_alloc:
  `tfds[idx][h] = Some(TFd{` lands before `sess.add_fd(idx,
  h as u64 + 1)?`); the twin-first-free pairing is caller-side
  convention — the position-based OP_CLOSE clear and the reaper's
  all-clear rely on it; recorded as the latent API precondition.
- **F-VFS-1-4 — carried**: the failed-`reply_one` stale-`out` lap is
  in-entitlement (the stale `out` the `_` arm reads is always the
  failed-reply client's own message — the gate added this lane reads
  the same `out` consistently); recorded.
- **F-VFS-1-5 — fix-deferred** (crafted-input reach only):
  `d3_vfs_val`'s `payload << 32` stays unmasked (F-D3-A-6 codec
  shape); vfs SEEK's `ACK | new_off << 32` truncates only on a
  crafted D1 image (`byte_len ≥ 2³²`); blast = misreported cursor,
  follow-on reads fail typed `io`. tmpfs unreachable (≤8 KiB files).
- **F-VFS-1-6 — carried** (POSIX-adjacent posture): DELETE frees the
  file slot; the session token + TFDS binding + arena/name residue
  release on the holder's VFS_CLOSE or slot reuse — own-session
  capacity spend, no wire reach.
- **F-VFS-1-7 — fix-deferred** (client-shaped, not this surface):
  `fs_write_all`-loop verbs keep the partial-dst posture on mid-write
  ERR — the wire has no abort/commit op; the bug lands on the
  read-only shell verbs, not the provider.
- **F-VFS-1-8 — carried** (posture, not a class): every vfs
  transport fd shares `owner = ProcessId(7)` — cross-session
  isolation rests on the session token sets (verified unforgeable);
  per-session PIDs would be defense-in-depth only.

## Pins

`r_vfs_corr1.rs` (new, lib.rs END): the per-arm declared-length gate
census on both providers (13 rows each — loop pair + 11 serve_op
rows — plus `short_args`' shape and the `out[6] == 0` belt kept);
the `out[2]` consult census (≥13 reads per provider, every gate
strictly before its arm); the refused-class census on the gate body
plus the mint-attempt pins calling the real `d3_wire_name_ok` (each
class refused on crafted names; the sentinel-alias set derived from
constants); the no-over-refusal pin (sentinel bytes mid-word mint,
legit names pass); the six notes' reach anchors verified on this
tree; zero-wire-shape (op alphabet + encoder signatures + reply
shape unchanged); ledger-END row + sidecar + own-mod-LAST; the 15
union admissions; the `Re-aim (a-vfs-corr)` census; kernel/src
recount cells (246 / 147,636 / 570 / 135 — this lane moves ZERO
kernel/src bytes).

`r_vfs_audit1` re-aims at equal-or-greater (markers): the mod-LAST
and ledger-END admissions, the write-trio count (2 → 3 arm rows —
the gate rows are arms now), the F-VFS-1-1 pin flipped to the
positive `out[2]`-consult census, the F-VFS-1-2 pin flipped to the
refused-class census — every re-aimed anchor is at least as strong
as the original.

## Gates

- host suite `cargo test` (kernel/tests/r01a-host from /tmp,
  `RUST_MIN_STACK=16777216`): PASS — see sidecar tail.
- `tools/check-abi-freeze.sh`: **PASS, no re-baseline** — the
  manifest records `pub const` decls, struct layouts and match arms;
  `d3_wire_name_ok`'s body extension drifts none of them.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`:
  clean; `git status kernel/src` empty — ZERO kernel/src bytes moved.
- `cargo check` on the touched crates (shared, vfs_server, tmpfs,
  userland_rt, shell): clean — see sidecar.

[Written by Devin](https://app.devin.ai/sessions/b324cf28fb6e486c802b260ae294f648)
