# IPC_FASE5_CORR -- corrective for rev lane `ipc-fase5-rev`

Closes all **4** findings of hostile review `rev-ipc-fase5`
(`docs/reviews/REVIEW_IPC_FASE5.md` -- verdict **REVISE 1c/1M/0m/2n**,
review PR #164 of impl lane `ipc-fase5-absolute-deadline` PR #161
@`2769cf23d`, reviewed fused at merge-base `eca571290`).

- Branch: `corr/ipc-fase5` -- branched off the rev head
  `c4d6aa792`, fused with `origin/wave1/integration` (merge
  `a0363eefe`; OURS-additive conflicts in TRACK-U + lib.rs kept
  both sides, wave rows/decls first).
- Zero edits to `kernel/tests/r01a-host/src/r_rev_ipc_fase5.rs`;
  zero edits to the review doc's findings (append-only corrective
  addendum).
- Pins `kernel/tests/r01a-host/src/r_corr_ipc_fase5.rs` (+`pub mod
  r_corr_ipc_fase5;` at lib.rs END, sorted MODS/ROWS admits).
- Sidecar `kernel/logs/solo-integration/corr-ipc-fase5.cmd.txt`.

## Findings closed

| id | sev | defect pin | fix |
|----|-----|------------|-----|
| F-IPC5-REV-1 | c | `defect_c_ipc5_rev1_published_clock_address_must_be_0x48` | every live carrier of `0x7FFF_FF00_0056`/`offset 56`/`byte 56` re-aimed to `0x7FFF_FF00_0048`/offset 72 -- verified by `offset_of!(TelemetryData, sched_now_us) == 72` on the mounted repr(C) struct (all-AtomicU64, 80 bytes: ctx@0, syscall@8, pf@16, ticks@24, cores[4]@32..64, online@64, now@72); the contract now NAMES the address (sec.3.6 item 2 + Fase-5 dispositions). **Residual: the pin's MANIFEST leg stays expected-red by errata convention** -- ledger bytes immutable, live surface corrected (detail section) |
| F-IPC5-REV-2 | M | `defect_m_ipc5_rev2_lapsed_bail_must_revert_parked_state` | `take_ipc_timeout`'s timed-out consume reverts a `BlockedOn{Send,Receive}` stamp to `Running` (the door op parks before the arm gate; `reschedule_current_inner` otherwise refuses re-enqueue) and releases the donation edge via `pi_release_donation(idx)` (pi-inheritance feature) before `remove_thread_from_ipc_queues` -- same release-before-purge order as the mark-side purge; the arm's false "no wait is ever linked" comment corrected |
| F-IPC5-REV-3 | n | `defect_n_ipc5_rev3_sibling_pins_must_not_shell_git_diff` | `r_rev_w1_dma_unmap_tcg`, `r_rev_w1_linux_guest_kvm`, `r_rev_w3_linux_guest_r2` no longer shell `git diff <sha>` -- each re-pins on committed bytes: the lane's recorded range file set verbatim (12/34/17 paths, `anchor_path` existence + path-class asserts) plus a production-tree sweep asserting no lane-identifying marker ever reached kernel/src, shared/src, init/src, or bootloader/src |
| F-IPC5-REV-4 | n | `defect_n_ipc5_rev4_lane_test_count_drift` | `docs/tracku/IPC_FASE5.md` "11 testes"->"13 testes"; TRACK-U impl row "11 tests"->"13 tests" -- the pin's real `#[test]` count is 13 |

## F-IPC5-REV-1 detail -- carriers fixed

- `libveridian/src/syscalls.rs` (`sched_now_us`) -- literal + "byte
  offset 56" comment.
- `ipc_copyout/src/main.rs`, `ipc_timeout/src/main.rs` -- the two
  local shims' literals + comments.
- `docs/adr/IPC-FASE5.md` -- "offset 56" -> "offset 72".
- `docs/tracku/IPC_FASE5.md` -- `0x7FFF_FF00_0056` -> `0x7FFF_FF00_0048`
  and "byte 56" -> "byte 72".
- `docs/ring0/decisions/A-IPC5-1-ABSOLUTE-DEADLINE.md` -- the RO
  address literal.
- `docs/ring0/ABI-FREEZE-1.0.md` sec.13 `corr-ipc-fase5` record-class
  errata row adjoined, carrying the corrected byte-72 live surface --
  filed ahead of the `ipc-fase5` record, which stays verbatim
  (committed amendment rows are immutable under the gate);
  `conformance/abi-freeze-1.0.manifest.txt` rebaked via the gated
  `tools/freeze_manifest.py --amend` path under that row.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` -- sec.3.6 item 2 and the
  Fase-5 dispositions now name `0x7FFF_FF00_0048` (byte offset 72 of
  the 80-byte struct) -- the review's propagation channel closed by
  publication.
- `kernel/tests/r01a-host/src/r_ipc_fase5.rs` -- the impl pin's pinned
  literal + header/comment carriers re-aimed (the pin asserted the
  wrong literal verbatim).
- `kernel/tests/r01a-host/src/lib.rs` decl comment +
  TRACK-U `| ipc-fase5-absolute-deadline |` row.

Not carriers (verified): `kernel/src/**` reads the struct field, never
the raw address; the review doc/row and sidecar evidence quote the
wrong literal as defect evidence -- left verbatim.

**Residual -- expected-red by errata convention.** The defect pin's
MANIFEST leg (`flat(manifest)` lacks `offset56`) stays red: the
committed `ipc-fase5` amendment row's `offset 56` claim is ledger
history -- the gate refuses any committed-record rewrite (the
`--amend` path rejects it as a lost marker, and the replay walk
fails the transition either way). The review's pin conflates the
append-only ledger with the live surface; per the
w4-sharedframe-1gib-corr precedent the stale record stays verbatim
and the correction rides the new errata row. The integrator
classifies this residual leg on merge -- ledger bytes immutable,
live surface corrected.

## F-IPC5-REV-2 detail -- the revert's shape

`ep.send`/`ep.receive` stamp `tcb.state = BlockedOn{Send,Receive}` +
links + `blocked_on` *before* `arm_ipc_timeout_from_frame` runs
(endpoint.rs), so a LAPSED (or queue-full) arm bail left the caller
stamped parked with a linked wait the consume purged -- but state was
never reverted: `reschedule_current_inner`'s `state == Running` gate
refused re-enqueue and the caller was silently descheduled at the next
yield on every `deadline <= now` call. The consume now reverts the
parked-state stamp inside its locked `timed_out` block (gated to the
`BlockedOn{Send,Receive}` residue only -- a truly-fired wait is already
`Running` on its own frame), releases `pi_release_donation(idx)`
before `remove_thread_from_ipc_queues` (mirroring the mark-side
purge's release-before-purge order), and the LAPSED leg's comment now
says what it does -- the door-linked wait is unlinked and the stamp
reverted by the consume.

**ipc-model mirror leg: not required.** The work order conditions the
model leg on the model stamping Blocked before the arm gate -- it does
not: `bind`/`Call`'s reply spawn compute
`th.run = if lapsed { RunState::Ready } else { RunState::Blocked }`,
and a lapsed bind emits `Event::BindLapsed` with `armed: false`. The
model's shape already equals post-fix production (caller runnable, no
armed wait). Pinned by
`corr_rev2_model_never_stamps_blocked_before_gate` -- if the model's
bind leg changes, the pin fails and the mirror is re-evaluated. Model
and loom untouched -- the work order's model/loom re-run gate does not
fire.

## F-IPC5-REV-3 detail -- re-pin on tree bytes

The SHA-dependent `git diff <a>..<b>` enumeration is replaced by the
recorded range file set pinned verbatim (enumerated at the rev tip --
the union-faithful hunks are committed bytes): every admitted path
must exist (`anchor_path`) and satisfy the lane's path-class rule
(docs / committed logs / host pins / TRACK-U for the TCG lane;
non-production prefixes for the KVM/r2 lanes), and a production-tree
sweep asserts no lane-identifying tag (`dma-unmap-tcg`,
`linux-guest-kvm`, `w3-linux-guest-r2` + case/underscore variants)
ever reached `kernel/src`, `shared/src`, `init/src`, or
`bootloader/src` -- the union-faithful complement of "zero production
bytes". The `sha256sum`/`grep` shells elsewhere in those files are
unaffected: they read committed files, never git objects.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- serial; this lane's own pins green; `defect_m_ipc5_rev2`,
  `defect_n_ipc5_rev3`, and `defect_n_ipc5_rev4` flip green;
  `defect_c_ipc5_rev1` red on the MANIFEST leg only -- expected-red
  by errata convention (verbatim above); sibling census literals
  drift classified in the sidecar (integrator-owned expected-red, not
  chased).
- `bash tools/check-abi-freeze.sh` -- sec.13 record-class errata row
  `corr-ipc-fase5` names the touched watched files (decision sha256 +
  freeze-doc sec.13 rows/doc-hashes); manifest rebaked via `--amend`.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`.
- ipc-model + loom: not re-run -- model/loom untouched (F-2's
  conditional mirror evaluated false; documented above).
- rustfmt on touched .rs files.

## Census at corr tip

kernel/src / cap/space.rs / unsafe/asm/const rows re-derived in the
sidecar verbatim.
