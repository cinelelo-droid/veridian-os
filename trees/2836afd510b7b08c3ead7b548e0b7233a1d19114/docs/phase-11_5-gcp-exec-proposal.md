# Phase 11.5 — GCP-EXEC: Guest Exec Extension (DRAFT PROPOSAL)

Status: **PROPOSAL — NOT RATIFIED**. Wire shape and the HELLO/capability
negotiation seam are implemented. No execution path exists; the only
dispatch is a deterministic `NotImplemented`/`ENOSYS` stub. Everything in
this document is open for architect review and change.

Lane: 05 (linux-bridge). Code: `shared/src/gcp_exec.rs` (payload schemas),
`kernel/src/guest_control/exec.rs` (adapter glue + stub dispatch),
`kernel/src/guest_control/state.rs` + `adapter.rs` (negotiation seam),
`kernel/src/guest_control/wire.rs` (feature-bit table),
`kernel/src/guest_control/channel.rs` (transport-bound session pump —
StreamDecoder + Negotiation + TX queue, driven by the SVM COM1 UART in
`arch/x86_64/svm.rs`), host coverage in
`kernel/tests/r01a-host/src/gcp_exec_tests.rs` and
`gcp_channel_tests.rs`.

## Motivation

The linux-bridge needs a way for the supervisor (VeridianOS) to request that a
guest-side agent run a program inside the managed guest — the missing half of
"useful Linux guest": today the guest can boot to `/init` and speak GCP-1
telemetry, but no ratified message exists to launch a process and collect its
output. `StartComponent` is component lifecycle on the VeridianOS service
plane, not a guest process ABI.

GCP-EXEC is drafted as an **experimental extension family** rather than a
registry amendment: both message numbers live in `0x8000..` extension space,
every frame carries `Flags::EXTENSION`, and the whole feature sits behind a
default-off cargo feature (`gcp-exec` on `veridian-kernel` and
`veridian-shared`; same-named feature on the `r01a-host` harness). With the
feature off the extension is inert: unknown-kind frames must set `EXTENSION`
to decode at all, and `classify_inbound` then rejects them as
`UnsupportedMessageType` before dispatch — matching the registry's
`unknown_message = "reject-before-dispatch"` and
`extension_policy = "EXTENSION is currently rejected"` policy.

## Wire Items

### `EXEC_COMMAND` — message `0x8000` (request/response pair)

Request shape: `EXTENSION` only, `request_id != 0`, status `OK`.
Response shape: `EXTENSION | RESPONSE | ACK`, correlated by `request_id`.

Request payload (prefix 24 B + argv blob ≤ 4096 B):

| Offset | Size | Field |
|--------|------|-------|
| 0  | 8 | `exec_token` (non-zero, ≠ `u64::MAX`; correlates output + result) |
| 8  | 4 | `exec_flags` (`STDOUT=1`, `STDERR=2`; others reserved) |
| 12 | 4 | `timeout_ms` (0 = executor policy; max 3,600,000) |
| 16 | 2 | `arg_count` (1..=16; argv[0] is the program token) |
| 18 | 2 | reserved = 0 |
| 20 | 4 | `argv_len` (packed blob length ≤ 4096) |
| 24 | … | argv blob: `u16` len-prefixed entries, NUL-free, non-empty, ≤256 B each |

Response payload — fixed 32 B terminal result:

| Offset | Size | Field |
|--------|------|-------|
| 0  | 8 | `exec_token` (echoed) |
| 8  | 4 | `exit_code` (i32; 0..=255 only for `Exited`, else −1) |
| 12 | 2 | `term_reason`: 1 Exited · 2 Signalled · 3 LaunchDenied · 4 TimedOut · 5 ResourceExhausted · 6 NotImplemented |
| 14 | 2 | `signal` (non-zero only for `Signalled`, ≤64) |
| 16 | 4 | `errno` (Linux-style; `ENOSYS=38` for the stub) |
| 20 | 4 | `term_flags` (`STDOUT_TRUNCATED=1`, `STDERR_TRUNCATED=2`) |
| 24 | 4 | `stdout_total` (bytes produced before truncation) |
| 28 | 4 | `stderr_total` |

A non-`OK` header status on the response is a transport-level refusal and
carries an **empty** payload (`classify_exec` reports `result: None`).

### `EXEC_OUTPUT` — message `0x8001` (unilateral event)

Shape: `EXTENSION | EVENT`, `request_id = 0`. Payload (prefix 16 B + chunk
≤ 4096 B):

| Offset | Size | Field |
|--------|------|-------|
| 0  | 8 | `exec_token` (correlates to the originating command) |
| 8  | 1 | `stream`: 1 stdout, 2 stderr |
| 9  | 1 | `chunk_flags` (`FINAL=1`, `TRUNCATED=2`) |
| 10 | 2 | `seq` (per-stream sequence; gaps detectable) |
| 12 | 4 | `chunk_len` (≤4096; 0 allowed only with `FINAL`) |
| 16 | … | chunk bytes |

## Decoder Properties

- Fixed-capacity and allocation-free on both sides: `decode` borrows the
  argv/chunk region from the frame payload; `encode` writes caller storage.
- The argv blob is fully walked (every entry bounds- and content-checked)
  before `ExecCommand` is returned — iteration can never yield OOB slices.
- `StreamDecoder` resync semantics hold unchanged for extension frames:
  malformed candidates are skipped on the `VGCP` marker and counted.
- The shipped registry classifier stays closed under the feature:
  `classify_inbound` still returns `UnsupportedMessageType` for `0x8000`/
  `0x8001`; dispatch is only reachable through the opt-in
  `exec::classify_exec` seam, and only after the HELLO negotiation has
  committed the `guest_exec` feature bit (see Negotiation Seam).

## Current Dispatch Semantics (stub)

`dispatch_exec_command`/`exec_not_implemented_response` answer every
well-formed `EXEC_COMMAND` request with
`ExecResultPayload::not_implemented` — `term_reason = NotImplemented`,
`errno = ENOSYS`, `exit_code = −1`, zero counters. Deterministic, token-
echoing, side-effect free. This exists so the wire contract is testable
end-to-end without pretending an executor.

## Negotiation Seam (implemented)

`state.rs` adds `Negotiation`: an allocation-free, fixed-storage HELLO/
capability state machine with the states
`Init → HelloSent → CapsExchanged → Ready` bounded by a caller-supplied
deadline (`tick` past the deadline → terminal `Failed`). A byte-identical
repeat HELLO is refused (`DuplicateHello`); a *different* second HELLO
contradicts the accepted peer and fails the session closed
(`ConflictingHello`). `adapter::negotiation_send_hello` /
`negotiation_receive_frame` glue the machine to the same bounded,
resyncing `StreamDecoder` stream the ratified frames use.

Feature bits are a table, not a hard-coded mask:
`NEGOTIABLE_FEATURE_TABLE` (the ratified registry rows, bits 0..=4) plus
`EXTENSION_FEATURE_TABLE` (compiled drafts) fold to `NEGOTIABLE_FEATURES`
via `feature_table_mask`. Bits 32..=63 are the **extension feature
space** — the feature-bit analogue of the `0x8000..` extension message
space — so draft bits can never alias ratified or future registry
features. `guest_exec` is `FEATURE_GUEST_EXEC = 1 << 32` and is only a
*known* bit when the `gcp-exec` cargo feature (still default-off) is
compiled in; otherwise it is an unknown bit and fails HELLO validation
like any other. Unknown advertised bits never reach a negotiated set:
HELLO validation rejects them outright, and the committed result is the
masked intersection of both advertisements.

Exec admission is fail-closed on the negotiated bit. `classify_exec`,
`dispatch_exec_command`, and `exec_not_implemented_response` each take a
`&Negotiation` and return `ExecAdapterError::FeatureNotNegotiated`
unless the machine is `Ready` **and** `FEATURE_GUEST_EXEC` is committed.
Compile-time `gcp-exec` alone admits nothing; an unready or `Failed`
session admits nothing; `fail()` closes a session retroactively. The
negotiated bit is the only key that can later unlock real dispatch — the
stub still answers `ENOSYS` once admitted.

## Open Security Questions (blockers for real dispatch)

These must be resolved before any non-stub executor lands:

1. **Who may exec.** Which GCP role/direction may send `EXEC_COMMAND`
   (presumably `Supervisor → GuestAgent`, but should the guest agent be
   allowed to refuse per-identity)? Does the sender need a VeridianOS
   capability (e.g. a per-VM exec right minted at guest creation), checked
   where — kernel adapter, bridge service, or agent? Is exec limited to
   guest types on a per-policy basis (Linux bridge yes, arbitrary VM no)?
2. **Namespace and target binding.** The frame binds to a session via
   `epoch`; should commands additionally name a guest instance ID /
   container / namespace (cgroup, mount ns, chroot) inside the guest?
   What stops a command issued for guest A's session being honored by a
   confused deputy for guest B — is `exec_token` + `epoch` + channel
   binding sufficient, or is a per-guest key needed?
3. **Capability scoping of the child.** What ambient authority does the
   executed process get: uid, fs root/view, env block (none carried today —
   add one or keep env policy-fixed?), rlimits. Is argv[0] resolved against
   a server-side allowlist (safer) or free-form path (flexible)? Should
   `exec_flags` grow a "no-new-privileges / drop-all" bit? Is the exec'd
   tree reaped on guest reset, and what is the cancellation story
   (`CANCEL_REQUEST` targeting the exec `request_id`, or a dedicated
   `EXEC_KILL`)?
4. **Resource containment.** `timeout_ms` is caller-supplied and bounded
   on the wire — but is the *enforced* bound server-side (never trust the
   requester), and what are the per-session caps: max concurrent execs,
   max total output bytes before `TRUNCATED`/drop, max pending
   `EXEC_OUTPUT` queue, rate limits? Output events are unacknowledged —
   what backpressure exists?
5. **Audit.** Every exec is a privileged cross-boundary action: should
   admission emit an immutable audit record (who/what/when/token/outcome)
   before dispatch, where does it live, and does capture of stdout/stderr
   (which can carry secrets from the guest) need its own audit or
   redaction policy? Should the `NotImplemented` stub itself audit so a
   half-deployed feature can't silently absorb exec requests?
6. **Negotiation (resolved).** Resolved: executability *is* gated on a
   negotiated feature bit — `guest_exec` (bit 32, extension feature
   space) must be advertised by both HELLOs and committed by the
   `Negotiation` machine before any exec frame classifies; building with
   `gcp-exec` alone admits nothing. See "Negotiation Seam" above. The
   on-wire refusal question is decided: the transport-bound channel
   (`guest_control::channel`, driven by the SVM COM1 binding) answers a
   well-formed `EXEC_COMMAND` *request* that arrives without the
   committed bit with `EXTENSION|RESPONSE|ACK` + echoed `request_id` +
   `StatusCode::INVALID_STATE` + empty payload — a deterministic refusal
   a supervised bring-up can distinguish from transport loss. All other
   unadmitted extension shapes (`EXEC_OUTPUT` events, malformed flags)
   stay silent adapter-side refusals (`FeatureNotNegotiated` → counted),
   since no response shape exists for them. Still open only whether
   `guest_exec` needs a `feature_dependencies` row when ratified.
7. **Error disclosure.** `errno` leaks guest-side failure detail to the
   supervisor — acceptable for the managed-guest model, but the errno
   vocabulary should be pinned so neither side over-discloses (e.g.
   paths in argv echo? currently only counts + reason codes return).

## Enabling (for reviewers)

```powershell
cargo check -p veridian-kernel --target x86_64-unknown-none --features gcp-exec
cargo test --manifest-path kernel\tests\r01a-host\Cargo.toml --features gcp-exec -- --test-threads=1
```

Default builds are byte-identical to before this proposal: the feature is
off, the modules are uncompiled, and the wire surface is unchanged.
