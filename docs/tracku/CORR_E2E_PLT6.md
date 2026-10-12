# CORR-E2E-PLT6 -- corrective leg

Lane `corr-e2e-plt6` (branch `corr/e2e-plt6`), forked at
`wave1-integration` tip `eb58579ff` and rebased onto `34fbad1e8`
(PR #894 `e2e-vfs-storage`), closing F-E2E-PLT-6 (M) -- the
late-boot IPC livelock documented by `e2e-platform`
(`docs/tracku/E2E_PLATFORM.md`, evidence
`kernel/logs/e2e-platform/{manual-boot-livelock,post-claim-stall}.log`).
PR base `wave1-integration`.

## The defect

During the domain spawn sweep near/after the console claim the serial
log storms:

```
[SCHED] IPC_TIMEOUT_LAPSED idx=9 ... deadline==now door=SYS_CALL ep=16
SYS_REPLY_RECV: reply target 9 not waiting for server
[D3] ERR op=0xffffffffffffffff reason=unknown-op
```

in an unbounded retry storm that starves the single vCPU -- the boot
stalls and `veridian> ` may never print. The stall position wanders
inside the sweep (pre-console vs post-claim); the signature is
identical on the unmodified baseline, i.e. pre-existing at tip, NOT
caused by the e2e-platform heals. Interleaved bounded-then-park
`[VFS] FAIL reason=mount`.

## Root cause

`libveridian::syscalls::ipc_deadline_after(budget_us)` derived
`sched_now_us().saturating_add(budget_us)` for every budget -- so
`budget_us == 0`, which every caller documents as "unarmed / block on
reply" (`PULL_TIMEOUT_US: u64 = 0` in `vfs_server` and `assistant`;
every door serve loop's `recv_out(door, out, 0)`), produced
`sched_now_us() + 0 == now`: a nonzero, already-lapsed absolute
deadline riding r15. The kernel's arm gate (`arm_ipc_timeout` /
`arm_ipc_timeout_from_frame` -- whose `frame.r15 == 0` short-circuit
is the ABI's real forever encoding) sees a deadline at-and-past now
and fails the arm with `SYS_ERR_IPC_TIMEOUT` after the send leg has
already committed the request.

Each such call therefore tears a request at the peer: the caller
abandons instantly and retries while the server still holds (and
answers) the request. The refused answer surfaces at the server's
`SYS_REPLY_RECV` as `u64::MAX`; the blk provider's reply-bound door
loop dispatched `MAX` straight into the op match -- `op=-1
unknown-op` ERR, re-queued for the next torn request. Per-call storm
generator, not a race: every `timeout_us == 0` call/recv was a
born-expired wait. idx=9 = vfs_server (0xfe0f000), ep=16 = the blk
provider's resolved door slot.

## Heals

Two layers -- every frozen literal stands verbatim:

1. `libveridian/src/syscalls.rs` -- `ipc_deadline_after` returns the
   `0` forever sentinel when `budget_us == 0`, matching the ABI row
   (`sched_now_us` doc: "0 = forever") and the kernel's
   `frame.r15 == 0` arm bypass; every
   `inout("r15") libveridian::syscalls::ipc_deadline_after(timeout_us)`
   asm literal is byte-identical. One edit heals all four pull sites
   (`PULL_TIMEOUT_US` in vfs_server + assistant) and every serve
   loop's `recv_out(..., 0)` initial block -- the storm generator is
   dead at the derivation point. A caller that truly wants
   "fail unless instant" derives `sched_now_us()` itself; `0` only
   ever meant unarmed. EFFECTIVE HEAL LANDED UPSTREAM: this lane
   isolated the identical root cause pre-merge; it shipped as
   F-E2E-VFS-3 via `e2e-vfs-storage` (PR #894) and was adopted
   verbatim at this lane's rebase to `34fbad1e8`.
2. `crates/virtio-blk-driver/src/main.rs` -- `reply_recv_word`
   (THIS lane's residual hardening; upstream does not touch the
   reply-bound loop)
   consumes lapse-band returns (`is_lapse_word(ret)`) and empty
   landings (`out[2] == 0`, a bare scheduler wake) by re-blocking on
   the plain `recv_words` leg -- the exact non-delivery filter
   `recv_msg` already applies to the queue-pop path. A refused or
   torn wake can no longer reach the op dispatch, so
   `op=-1 unknown-op` ERR traffic is impossible; the reply side has
   already settled by construction. `w0 = reply_recv_word(door,
   reply, &mut out);` stands verbatim (r27_4).
3. `vfs_server/src/main.rs` -- `reply_one` (the client-facing
   reply-bound loop; idx=9 was the storm's `reply target`) gets the
   same consume via `userland_rt::recv_out`: lapse-band returns and
   empty landings re-block on the plain recv leg instead of reaching
   the op dispatch, so a torn wake can no longer mint `unknown-op`
   ERR traffic on this door either. Its frozen SYS_REPLY_RECV asm
   block stands byte-identical.

Bounded retries were already the caller-side contract
(`PROVIDER_RETRIES`, `IPC_REPLY_TIMEOUT_US` armed legs); the heal
closes the *generator* (born-expired waits) and the *amplifier*
(unknown-op dispatch of torn wakes). Real armed waits can still
lapse under TCG slowness -- each now costs one torn request consumed
server-side, not a storm.

## Verification

- `tools/run-userland-tcg.sh --log kernel/logs/corr-e2e-plt6/pre-heal-boot.log
  --esp <dir>` -- the defect's signature captured on this tip before
  the heal (reference-era evidence stands in
  `kernel/logs/e2e-platform/`).
- Post-heal, three consecutive scripted boots
  (`kernel/logs/corr-e2e-plt6/post-heal-boot.r{1,2,3}.log`) each cross
  the domain spawn sweep (`[D3] vfs registered` -- the storm's kill
  zone) with ZERO `IPC_TIMEOUT_LAPSED` / `not waiting for server` /
  `op=0xffffffffffffffff` / `op=-1` / `FAIL reason=mount` lines. (The
  scripted typed-refusal `[D3] ERR op=0x7f reason=unknown-op` PASS leg
  is a deliberate test, not the storm.)
- Residual wedge hand-off: at a653081bc every boot -- lane image and
  PRISTINE upstream-only image alike -- dies inside init's Phase 7
  Part 4: the guest halts idle (QEMU 0% CPU) between the final RETYPE
  guard test and `Phase 7 Part 4 successful!`, after
  `[D3] vfs registered`, with zero signature lines. Receipt:
  `kernel/logs/corr-e2e-plt6/upstream-a653081bc.r1.log`. The wedge is
  upstream (reproduced byte-for-byte on unmodified a653081bc) and
  matches the post-claim IRQ4-never-delivers class filed as
  F-E2E-SVC-3 (sibling corr lane) -- `veridian> ` arrival is gated on
  that heal, not this one.

## Closures

| id | severity | closure |
|----|----------|---------|
| F-E2E-PLT-6 | M | CLOSED -- budget-0 IPC waits derive the `0` forever sentinel (`ipc_deadline_after`; the generator heal shipped upstream as F-E2E-VFS-3 / PR #894, adopted at this lane's rebase); this lane's residual hardening makes the blk provider's reply-bound loop AND the vfs server's client-facing `reply_one` consume lapse-band/empty wakes instead of dispatching them as ops, so `op=-1 unknown-op` ERR traffic is impossible on either door. `| F-E2E-PLT-6 |` flipped `| corr-e2e-plt6 | MERGED |` in AUDIT_FINDINGS. |

## Discipline kept

- Minimal production heals: two consume blocks, one file each; no
  speculative refactors.
- Frozen surfaces verbatim: the r15 asm literals
  (`call_deadline_us`, `recv_out`, `send_words`, `send_one`,
  `reply_recv_word`'s own asm), the serve-loop call sites
  (`w0 = reply_recv_word(...)`, `w0 = recv_out(...)`,
  `w0 = reply_one(...)`) and every prior pin's asserted needles are
  untouched. Sanctioned re-aims: the r_audit_door2 scope census cell
  `libveridian/src/syscalls.rs` 2261 -> 2331 (two arms, live recount
  at the merged tip -- the cell had already drifted +57 pre-window
  and the upstream expression-form heal is -2 vs the lane draft).
- Ledger: `| F-E2E-PLT-6 |` flipped
  `| fix lane pending | OPEN |` -> `| corr-e2e-plt6 | MERGED |`
  (assignee + status cells only).
- Host pin `kernel/tests/r01a-host/src/r_corr_e2e_plt6.rs`; lib.rs
  sorted MODS seat `r_corr_deep_audit2` < it <
  `r_corr_echo_gate_defaults`, sorted ROWS seat `| corr-deep-audit-2 |`
  < it < `| corr-echo-gate-defaults |`, END decl.
- US-ASCII on every authored surface; `--` for dashes.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=/tmp/cargo-target-corr-plt6 cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_e2e_plt6` -- own pin green.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` and
  the userland crates' build via the runner -- clean.
- `rustfmt --edition 2021` on authored Rust files only.
- TCG boot evidence under `kernel/logs/corr-e2e-plt6/`; verbatim gate
  tails in `kernel/logs/solo-integration/corr-e2e-plt6.cmd.txt`.
