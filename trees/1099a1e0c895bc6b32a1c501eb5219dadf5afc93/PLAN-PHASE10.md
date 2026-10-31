# PLAN-PHASE10.md — Continuation: reply-fastpath copyout totality, C2 ratification verdict, D3 storage (multi-sector streaming + separate VFS server)

Planner: architect-of-record (solo continuation) · Base: `2ed6147` (`hoplite/parion-f1e092d0`, phase9 9.5 closure)
Status: RATIFIED by author · Convention: every step lands with its own commit, gate, and evidence artifact; no step starts before its predecessor's exit gate.

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `2ed6147de83b16971c98cce43aa63d37eea570c8` | phase9 9.5 closure commit; PLAN-PHASE9.md verdict CLOSED |
| Phase 9 state | 9.1–9.5 all DONE (C3 sender-context typed error; ipc_copyout fixture + two review-by-boot kernel fixes; VMX F-E3-1/2; D2 write-in-place per ADR-0008; closure) | PLAN-PHASE9.md sequencing |
| Gates at base | kernel checks ×4 profiles 0 errors; r01a-host 932/0/19; platform 1109/0; component 272+453/0; VFS host suite 1182/0; default TCG smoke full-payload PASS (zero forbidden markers); identity 2782/2782 zero delta | kernel/logs/solo-integration/phase9-closure.cmd.txt |
| Toolchain | pinned `nightly-2026-09-02` | rust-toolchain.toml — never change |
| Sandbox | provisioned (rustup pinned + QEMU 8.2.2 TCG + OVMF + mtools); provisioning recorded in `.hoplite/settings.json` (8.0) — carried unchanged | `.hoplite/settings.json` setup |
| Hypervisor in sandbox | QEMU/TCG ONLY. KVM gates stay HOST-GATED, no waiver. Storage-profile boot runtime is host-gated (ledger #5) | WORKORDER-PHASE7-5-6 landmines; 9.4 control-proof |

**Known-open ledger** (re-verified against `2ed6147` on 2026-09-07; none invented):

1. **Reply-fastpath copyout error-swallow** (9.2 finding, THREAT_MODEL known-open): the `frame.rax == 34` arm of `try_fastpath_lookup` (`kernel/src/arch/x86_64/syscall.rs`) ignores the reply-usercopy result (`let _ = write_recv_output(...)` at the `tx_frame.rsi` out-ptr reply site, ~492). **Plan-time finding (verified in code, same arm, same 9.2 class (a)):** the arm's top gates only `frame.r10`/`frame.r9` (extra words/caps) — a server whose own REPLY_RECV carries a receive out-ptr (`frame.r14 != 0`) takes the chained delivery, which writes the next client's message into CPU_LOCAL registers only ("NO usercopy for server! It's registers-only!") — the server's out-struct is silently unwritten. Both instances close in ONE step (A1).
2. **C2 priority inheritance** — design doc UNRATIFIED (`docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md`, PLAN-PHASE8 8.4); implementation FORBIDDEN until the architect ratifies the checklist. The author has delegated the verdict to the architect-of-record — Track B renders and commits it.
3. **D3 storage follow-ups** (ADR-0006/ADR-0008 consequences): multi-sector streaming and a separate VFS server remain D3+; the D1/D2 storage-profile boot runtime is host-gated-open (sandbox QEMU 8.2.2 cannot emulate the profile's VT-d level-4 context programming; control-proven pre-existing by stash in 9.4).
4. **F-E3-3/4/5** (8.7 INFO findings): cross-backend entry-state harmonization and configure-time host-state capture — R0.5-doc items, not code defects.
5. **Host-gated (owner-side, no waiver)**: I.3B multi-AP KVM matrix, PS1 twin native run, multi-AMD-unit flush runtime, multi-AP exercise of the AUD-055 gate, VT-x launch runtime, D1/D2 storage runtime (`[D2] write+readback: PASS` owner-side command recorded in the 9.4 sidecar).

## Principles (carried; not negotiable per step)

1. Evidence-first: kernel-side steps end with a gate run AND a QEMU boot artifact.
2. Fail-closed; no panic on syscall-reachable paths (TLB-1 rule).
3. Least-privilege by default (ADR-0005); no ABI/wire change without a policy note in `shared`.
4. Lock order is law; never hold THREADS/CORE_QUEUES across VMM edits.
5. Never weaken/skip/delete a test. Regressions are added, never loosened.

## Track A — Reply-fastpath copyout totality (close the 9.2-recorded residual)

**A1 (10.1) — Reply fastpath: copyout-free by construction (kernel fix).**
What: the `frame.rax == 34` arm of `try_fastpath_lookup` gains the two structural gates, mirroring the 9.2 CALL-arm shape (correctness over the same-CPU fastpath saving):
- (a) at the arm top, beside the existing `frame.r10`/`frame.r9` gate: `frame.r14 != 0 → return 0` — the server's own receive out-struct is only ever written by the complete path (both the chained registers-only delivery and any future delivery must honor it);
- (b) after the client frame is validated and before ANY state mutation: `tx_frame.rax != 33 && tx_frame.rsi != 0 → restore reply_thread; return 0` — out-struct replies take the complete slowpath, which already implements the 9.1 typed `SYS_ERR_IPC_COPYOUT` contract at its reply site.
The now-dead reply-usercopy block (`let _ = write_recv_output(...)`) is deleted: after gate (b) the block can never fire (a `tx_frame.rax != 33` client inside the fastpath has `rsi == 0`). The fastpath becomes copyout-free by construction; the complete path is the ONLY copyout authority for CALL/REPLY_RECV. No new ABI constant; the shared C3 policy note gains one clarifying line (both arch fastpaths are copyout-free by construction — any out-struct request is gated to the complete path). The init fastpath benchmark (register-only pair) keeps hitting the fastpath; its cycle count stays informational, no gate depends on it.
Exit gate: default check 0 errors; r01a-host / platform / component suites green; TCG default smoke unchanged (every IPC round-trip exercises the modified arm); default-identity fresh-vs-fresh zero new symbols.

**A2 (10.2) — `ipc_copyout` fixture: reply-side evidence.**
What: the pinned component (`ipc_copyout` crate + `kernel/payloads/ipc_copyout`) gains two scenarios: (a) a REPLY_RECV-based client whose reply out-ptr is deliberately unmapped observes the TYPED `SYS_ERR_IPC_COPYOUT` on the server's reply, and its next REPLY_RECV proves the chain survives; (b) a server whose REPLY_RECV carries a real receive out-ptr (a static `.data` buffer, mapped by the payload loader — no extra mapping authority needed), with a second client queued, observes that client's message WRITTEN in its out-struct — the pre-fix chained arm delivered it registers-only. Markers `[IC] reply-context copyout: PASS typed error observed` and `[IC] server recv out-struct written: PASS`. New sha pin + manifest; the host twin regression (`pinned_ipc_copyout_payload_resolves_end_to_end`) is extended, never loosened.
Exit gate: component builds; sha pin + manifest committed; the profile boot reaches both markers with zero forbidden markers; host suites unchanged-green.

## Track B — C2 priority inheritance: the architect verdict (doc-only)

**B1 (10.3) — C2 verdict: AMENDED (ratified with the phasing amendments).**
What: the architect-of-record renders the verdict the design doc requires, committed as a Ratification Record appended to `docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md` (status line UNRATIFIED → RATIFIED-AMENDED, 2026-09-07, PLAN-PHASE10 10.3):
1. Checklist 1 (D3 trigger set): CONFIRMED — donation is established/changed exactly at the publish/pop events and released in the same critical path on timeout wake and queue purge; C1 typed errors untouched.
2. Checklist 2 (D5 delivery-order change): RATIFIED AS END STATE, AMENDED IN LANDING — the delivery-order change splits into its own sub-feature gate (`pi-inheritance-order`) with a dedicated ordering fixture (three waiters at distinct effective priorities: highest-effective-first delivery proven, FIFO tie-break among equals proven), landing AFTER the donation core. Under the donation-only gate every existing FIFO-order fixture must pass unchanged — the first implementation step is provably non-semantic for observable IPC ordering.
3. Checklist 3: `MAX_DONATION_DEPTH = 4` CONFIRMED (bounded staleness on overflow, no panic — TLB-1).
4. Checklist 4 (D6 budget-exhaustion policy): CONFIRMED — priority-only donation; the SchedContext remains the sole CPU-time authority; an exhausted server is not runnable regardless of donation; budget borrowing/criticality inheritance stay OUT.
5. Checklist 5 (D2 single-donor record): CONFIRMED — head-waiter-only, no per-endpoint donor lists.
6. Checklist 6 (D9 observability): CONFIRMED — kernel-internal; any future exposure needs a policy note in `shared` and re-ratification of D9.
7. Checklist 7 (implementation phasing): AMENDED — the PI implementation is CONTRACTED TO PHASE 11 (not this phase): feature-gated `pi-inheritance` donation core first (bringup self-tests: donation established/removed, bounded chain depth, timeout purge, exit purge, migration carries the donation; host facade tests for the pure recompute function only), then the D5 ordering step under its own gate, then default-profile enablement as its own ratified step; the default binary gains zero symbols until enablement.
THREAT_MODEL known-open updated: C2 moves from "ratification pending" to "RATIFIED-AMENDED; implementation = phase-11 contract".
Exit gate: doc-only — review pass finds nothing; no build/boot impact; threat-model pointer updated in the same commit.

## Track C — D3 storage: multi-sector streaming + separate VFS server (design-first)

**C1 (10.4) — ADR-0009: the D3 contract (design commit, the 9.4 discipline).**
What: ADR first, committed before any implementation. The ADR must decide: (i) streaming bounds — sectors per request against the fixed T6 DMA window (bounded N, fail-closed beyond; used-len discipline 1 + 512·N; the window geometry change, if any, spelled out); (ii) transport evolution — `read_sectors`/`write_sectors` with count discipline, writes RMW only at the boundary sectors, beyond-image rejection; (iii) the server split — the virtio-blk driver becomes the block PROVIDER (raw sector ops under its own DMA grant), a new `vfs_server` ring-3 payload mounts the fixed-layout FS through the provider and exposes the vfs-core IPC protocol (`client.rs`/`ipc.rs` wire ABI, `VFS_ABI_VERSION`) to clients; (iv) the IPC mapping — how wire payloads map onto EXISTING kernel IPC (register words + out-struct copyout, or granted shared frames), respecting the C3 copyout policy and C1 timeouts — USERLAND-ONLY: no new kernel syscall/IPC primitive is in scope (a mapping that concludes one is required is a STOP-and-report, not an in-step invention); (v) the authority model per ADR-0005 (provider endpoint cap to the server; server endpoint cap to clients; no client holds block authority); (vi) failure/timeout policy per request; (vii) boot markers + host gates + the PRE-DECLARED host-gated runtime disposition (the storage profile needs VT-d level-4 this sandbox cannot emulate — WS4-CANON-1 precedent, control-proven 9.4; owner-side command recorded; no sandbox substitute claimed).
Exit gate: ADR committed; threat-model D3 row added; no build impact. STOP-and-report if any decision hits something this surface did not anticipate.

**C2 (10.5) — D3a: multi-sector streaming (transport + driver).**
What: bounded multi-sector read/write lands in `BlockVfsTransport` (+ vfs-core host suite: mock-transport streaming tests — boundary RMW, beyond-image rejection, count bounds); the virtio-blk driver submits N-sector requests through the T6 window (per-request status; used-len exactly 1 + 512·N); the existing `multisector.bin` (1.5 sectors — a partial-final-sector case by construction) becomes the streaming evidence file. Boot marker `[D3] multisector stream: PASS` (runtime verification host-gated per the pre-declared disposition; host suites + identity are the sandbox gates).
Exit gate: VFS host suite green with the new streaming tests; r01a + driver checks green; identity per the D1 precedent.

**C3 (10.6) — D3b: separate VFS server.**
What: the `vfs_server` ring-3 payload (the `provider_svc`/`ipc_copyout` payload pattern: minimal CSpace per ADR-0005, sha pin + manifest into `kernel/payloads`), the provider/client IPC wiring per ADR-0009, and the end-to-end boot scenario: a client opens/reads — and on the writable slot writes — through the SERVER, not the in-process mount. Markers `[D3] vfs server: mount ok`, `[D3] client read via server: PASS` (+ the write marker if ADR-0009 keeps D2 semantics server-side). The D1/D2 in-process mount path is NOT regressed (existing markers keep passing).
Exit gate: payload builds + pinned; host suites green; runtime markers host-gated per the pre-declared disposition; identity per profile.

## Track D — Closure

**D1 (10.7) — Phase-10 closure.**
Threat-model refresh (the reply-fastpath residual moves out — both instances fixed + fixture evidence; C2 RATIFIED-AMENDED with the phase-11 contract; D3 rows recorded with their host-gated runtime disposition); ledger complete; closing report with landed steps, deviations, host-gated opens, and the confirmed phase-11 PI scope.
Exit gate: final check set + full host suites + default TCG smoke; evidence sidecar for every step.

## Sequencing

```
10.0  plan (this document; provisioning carried unchanged from 8.0)
10.1  A1  reply fastpath copyout-free gates (kernel + shared policy note) ← DONE 2026-09-07
         Both gates landed per the 9.2 CALL-arm shape: `frame.r14 != 0 →
         slowpath` at the rax==34 arm top (the server's receive out-struct is
         never written by the chained registers-only delivery), and
         `tx_frame.rax != 33 && tx_frame.rsi != 0 → slowpath` (out-struct
         replies take the complete path with the 9.1 typed error). The
         `let _ = write_recv_output` block is deleted — both arch fastpaths
         are copyout-free by construction; the shared C3 policy note is
         extended one line; no new ABI constant. Review-by-boot (4 candidate
         smokes + 1 base control) found and fixed TWO further real defects:
         (a) SLOWPATH REPLY-CHAIN PAIRING ASYMMETRY — the slowpath SYS_CALL
         delivery and all five queued-collection is_syscall branches set only
         the receiver-side reply link (the arch fastpath pairs both), so a
         slowpath REPLY_RECV's T4c.3 revalidation could never validate a
         slowpath-delivered CALL client; masked until gate (a) routed the
         registry (an r14-server) to the slowpath — its reply failed
         ("reply target 11 not waiting"), the naming server died mid-boot;
         temporary-diagnostic boot observed `state=BlockedOnReceive
         reply=None` and all seven delivery sites now pair the caller-side
         link (fastpath parity); (b) libveridian's five IPC wrappers left R15
         uncontrolled — every blocking call armed a C1 deadline from stale
         user r15 (violates the C1 policy "0 blocks forever"); all five now
         pass `in("r15") 0u64` (control-proven not the operative cause of the
         registry death; a real hygiene defect, kept). Gates GREEN: default
         check 0 errors; r01a 932/0/19; platform 1109/0; component 272+453/0;
         TCG default smoke PASS — registry loop alive at kill (base behavior
         restored; 4209 vs base 5034 lookups/180s = the accepted latency
         tradeoff), zero forbidden markers; identity public_delta=0 (2782 →
         2786: +4 anonymous with_tcb_mut closure monomorphizations at the
         pairing sites — recorded deviation from the letter, none public).
         Evidence: kernel/logs/solo-integration/a1-reply-fastpath.cmd.txt.
10.2  A2  ipc_copyout reply-side fixture (boot evidence for 10.1) ← DONE 2026-09-07
         The pinned component extends 2→3 threads, keeping the 9.2 arm
         unchanged, and proves both 10.1 gates at boot: arm (a) — C2 (a
         plain SYS_SEND child) sends the unmapped address during the
         server's yield window; the arch CHAINED ARM pops it reply-blocked
         with frame RSI = the unmapped word; the server's reply (with a
         real receive out-ptr — gate (a)) finds a non-CALL out-ptr client —
         gate (b) routes the reply to the slowpath, whose copyout fails, and
         C2 wakes with the TYPED SYS_ERR_IPC_COPYOUT
         (`[IC] reply-context copyout: PASS typed error observed`); arm
         (b) — the server parks on a REPLY_RECV with R14 = a 0xDEAD-
         initialized .data buffer; the parent's final CALL is delivered
         through the 9.2-gated slowpath and the child verifies the FULL
         RecvOutput in the buffer, not just the registers (`[IC] server
         recv out-struct written: PASS`). New pin: ELF sha256 92f943eb…
         (17744 bytes, release); the host twin regression
         pinned_ipc_copyout_payload_resolves_end_to_end walks the new
         committed artifacts. Review-by-boot found and fixed ONE further
         kernel defect (the 9.2 #3 class on the send arm): the SYS_SEND
         `SendResult::Blocked` wake returned
         `pending_send_error.unwrap_or(0)`, discarding the frame-completed
         reply result written to a chained reply-blocked sender (first
         boot: `FAIL rc=0x0` with the kernel copyout-failure log present);
         fixed by the sibling-arm pattern — pre-write the default wake
         result (0 = delivered) into the frame before blocking, return
         pending_send_error first, else read_volatile(&frame.rax); plain
         deliveries and rejections unchanged. Gates GREEN: default +
         component-profile checks 0 errors; r01a 932/0/19; platform
         1109/0; component 272+453/0; fixture boot ALL markers, zero FAIL,
         zero forbidden (serial sha b79ff73b…); default TCG smoke PASS
         (registry alive at kill, 3544 lookups, zero forbidden; serial sha
         65a33e29…); identity 2786/2786 name_diff=0 (+328 bytes, zero new
         symbols). Evidence:
         kernel/logs/solo-integration/a2-ipc-copyout-reply-fixture.cmd.txt.
10.3  B1  C2 verdict: RATIFIED-AMENDED (docs; phase-11 contract) ← DONE 2026-09-07
         The architect-of-record rendered the verdict the design doc
         required, on the author's delegation: AMENDED — ratified as the
         end state, with the phasing amendments binding the
         implementation. Ratification Record appended to
         docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md (status line
         UNRATIFIED → RATIFIED-AMENDED): checklist 1 (trigger set)
         CONFIRMED; checklist 2 (D5 delivery-order) RATIFIED AS END STATE,
         AMENDED IN LANDING — own sub-gate `pi-inheritance-order` with a
         dedicated ordering fixture, after the donation core, with every
         existing FIFO-order fixture passing unchanged under the
         donation-only gate; checklist 3 (depth 4) CONFIRMED; checklist 4
         (D6 budget policy: priority-only, SC stays the CPU-time
         authority) CONFIRMED; checklist 5 (single-donor) CONFIRMED;
         checklist 6 (kernel-internal, D9) CONFIRMED; checklist 7
         AMENDED — the implementation is the PHASE-11 contract
         (feature-gated donation core + bringup self-tests + host facade
         recompute tests, then the ordering sub-gate, then default-profile
         enablement as its own ratified step; zero default symbols until
         then). THREAT_MODEL known-open updated to the ratified-amended
         state with the phase-11 contract. Doc-only step — no
         build/boot impact; review pass clean.
10.4  C1  ADR-0009 D3 design (design commit; STOP-and-report discipline) ← DONE 2026-09-07
         ADR-0009 committed before any implementation:
         docs/ring0/decisions/ADR-0009-D3-MULTISECTOR-STREAMING-AND-VFS-SERVER.md.
         (i) Streaming bounds: DATA_LEN_MAX = 2048 (N_MAX = 4), OFF_STATUS
         moved to OFF_DATA + DATA_LEN_MAX (0xB00) — a g3 wire change with
         its policy note in `shared` (the kernel consumes only
         VADDR_BASE/WINDOW_LEN; the layout is driver↔device wire); used-len
         exactly 512·N + 1 on reads, {1, 512·N + 1} on writes (the D2
         device-model quirk); count > 4 fails closed. (ii) Transport: the
         two generics become sector-RANGE closures (lba, count, buf) with
         buf.len() == count·512 enforced; read_file batches ≤ 4 sectors;
         write_file RMWs only the boundary sectors, full interiors
         direct. (iii) Server split: the driver keeps its D1/D2 in-process
         evidence (no marker regression) and adds the PROVIDER role
         (extra endpoint, registered as `blk`, a server thread in the
         ipc_copyout pattern); a new `vfs_server` payload looks up `blk`,
         mounts through the provider, registers `vfs`, and serves
         open/read/write/stat/close over existing IPC with ≤ 2048 B
         out-struct chunks; the evidence client is the driver's own main
         thread after launching the provider thread — markers
         `[D3] vfs server: mount ok`, `[D3] client read via server: PASS`
         (+ write). (iv) IPC mapping USERLAND-ONLY over the hardened
         C3 contract (a contrary conclusion = STOP-and-report). (v)
         Authority per ADR-0005: the driver alone holds the DMA grant; the
         vfs_server holds only the `blk` endpoint cap (registry lookup);
         clients hold only `vfs`. (vi) C1 timeouts explicit on every hop,
         fail-visible. (vii) Runtime markers HOST-GATED pre-declared (the
         D1/D2 VT-d disposition); host suites + identity are the sandbox
         gates. THREAT_MODEL gains the D3 known-open row.
10.5  C2  D3a multi-sector streaming (transport + driver + host suites) ← DONE 2026-09-07
         Implementation landed exactly per ADR-0009 §1–§3: the
         policy-noted g3 wire change (DATA_LEN_MAX=2048, OFF_STATUS →
         0xB00, D3_MAX_SECTORS=4; the kernel consumes only the unchanged
         VADDR_BASE/WINDOW_LEN); the transport's two generics became
         sector-RANGE closures with send_read batching (≤4 sectors per
         accessor call) and send_write taking the RMW path ONLY at span
         boundaries (splice_write_boundary) with full interiors written
         directly — an aligned whole-sector write is now direct, the
         recorded ADR-0009 §2 contract change; the driver grew
         read_sectors/write_sectors (ONE virtio-blk request per range,
         per-request data-desc length, used-len count*512+1 on reads and
         {1, count*512+1} on writes, per-request status, fail-closed
         InvalidRange at count 0/>4/length-mismatch) with read_sector
         kept as the single-sector wrapper (the G3-CANON and superblock
         paths unchanged) and a read_ops counter for the evidence. The
         dead write_sector wrapper was removed. Gates GREEN: VFS suite
         1186/0 (1182 existing with ZERO fallout + 4 new streaming tests:
         one-call 1.5-sector read, 4+4+2 bounded batching, boundary-RMW
         with exact call sequences and neighbor preservation, aligned
         full-sector direct write); shared 2/0 (the new layout asserts);
         driver builds release ×{default, storage-d1} 0 errors; kernel
         check 0 errors (NO kernel source change); r01a 932/0/19;
         platform 1109/0; component 272+453/0; default TCG smoke PASS
         (registry alive at kill, 4201 lookups, zero forbidden; serial
         sha d5d9403e…); identity 2786/2786 name_diff=0 (kernel ELF
         byte-delta = cross-directory debug noise only). RUNTIME MARKER
         HOST-GATED pre-declared (the D1/D2 VT-d disposition,
         control-proven pre-existing in 9.4; no waiver, no sandbox
         substitute): `[D3] multisector stream: PASS bytes=768 ops=1`
         verifies owner-side — the command recorded in the sidecar.
         Evidence: kernel/logs/solo-integration/c2-d3a-multisector-streaming.cmd.txt.
10.6  C3  D3b separate VFS server (payload + IPC wiring + boot scenario) ← DONE 2026-09-07
         Two ADR-0009 §4 imprecisions surfaced at implementation time and
         were corrected by an in-step ADDENDUM (commit e3281db) BEFORE any
         code, per the ADR's own STOP-and-report rule applied to the
         document: the vfs_server boots as an INITRAMFS AGENT (idx 4 — the
         CM path is inactive in the storage profile), and the IPC data
         channel is bounded 8-word register chunks (the receive
         out-struct is the FIXED 128-byte RecvOutput, not a 2048B buffer).
         Implementation: shared/src/d3_contract.rs (the wire ops + HELLO
         back-channel + chunk geometry); slot_layout gains the driver's
         provider-TCB (4) and client-endpoint (5) child slots
         (policy-noted — the driver's CSpace has no untyped, the loader
         provisions both; the client endpoint exists because the provider
         thread and the main thread are concurrent roles); init's loader
         provisions them + AgentKind::VfsServer; init/main gains the
         vfs_server.elf spawn site (graceful absent in non-storage
         images); the NEW vfs_server crate (lookup blk → HELLO → mount
         THROUGH the provider → register vfs → OPEN/READ/CLOSE serve
         loop, single-threaded phase-multiplexed); the driver's d3b
         module (register blk → spawn the provider thread → the evidence
         client chain: lookup vfs → HELLO → OPEN multisector.bin → READ
         768 through the SERVER → byte-verify vs its own D3a device
         truth). The provider is a PURE RECV+SEND loop — deliberately no
         reply-chain machinery (the reply-based alternative deadlocks:
         a failed T4c.3 reply blocks the provider's receive while the
         requester is mid-send-loop). The runner builds + stages
         vfs_server.elf under --storage-d1 only. Gates GREEN: vfs_server
         + driver ×2 profiles + init builds 0 errors; kernel check 0
         errors (no kernel source change); shared 2/0; r01a 932/0/19;
         platform 1109/0; component 272+453/0; default TCG smoke PASS
         (registry alive at kill, 5070 lookups, the graceful
         vfs_server-not-found line at 16673, zero forbidden; serial sha
         4ce46af0…); identity 2786/2786 name_diff=0 (the new shared
         constants compile out). RUNTIME MARKERS HOST-GATED pre-declared
         (the VT-d disposition): `[D3] vfs server: mount ok`,
         `[D3] client read via server: PASS bytes=768` + the provider/
         client chain — the owner-side command and the honest
         implementation notes (single-client discipline; cap-transfer
         copy semantics) recorded in the sidecar. Evidence:
         kernel/logs/solo-integration/c3-d3b-vfs-server.cmd.txt.
10.7  D1  closure: threat-model refresh, final gates, closing report ← DONE 2026-09-07
         Threat model: new "Phase 10 verified boundaries" table (the
         reply-fastpath copyout totality; the slowpath reply-chain pairing;
         the libveridian r15 discipline; the SYS_SEND wake fix; the
         three-thread ipc_copyout fixture; the C2 RATIFIED-AMENDED record;
         D3a streaming; D3b the server split with the authority held);
         known-open refreshed — the reply-fastpath item moved OUT (fixed +
         fixture-verified), the D3 line collapsed into the storage-runtime
         host-gated entry, and two honest new records: the registry
         payload's reply-failure fragility (pre-existing, exposed by
         10.1's latency change, trigger removed, hardening is its own
         userland step) and the D3 single-client/bulk-data discipline
         (with the cap-transfer copy-semantics inspection note for the
         owner-side run). Final gates GREEN at 4f1261f: default +
         component-profile checks 0 errors; r01a 932/0/19; platform
         1109/0; component 272+453/0; VFS 1186/0; default TCG smoke PASS
         (registry alive at kill, 4487 lookups, zero forbidden markers;
         serial sha 56283d2f…). Evidence sidecar per step.
         Evidence: kernel/logs/solo-integration/phase10-closure.cmd.txt.
```

## Phase 10 verdict

**PHASE 10 CLOSED at sandbox fidelity.** All seven steps landed with
their own commits and evidence: the copyout theme is CLOSED end-to-end
(both arch fastpaths copyout-free by construction, the fixture proving
every gate at boot), the C2 decision the ledger carried for two phases is
rendered (RATIFIED-AMENDED, implementation contracted to phase 11), and
the D3 storage track landed design-first (ADR-0009 + its honest in-step
addendum) through streaming (one device request per range) to the
authority split (the `blk` provider thread and the separate `vfs_server`,
userland-only over the hardened IPC). Review-by-boot yielded THREE real
kernel defects fixed honestly (the slowpath reply-chain pairing at seven
sites; the libveridian R15 hazard; the SYS_SEND wake discarding the
frame-completed result) plus one ADR corrected by its own addendum rule
before any code. The runtime items this sandbox cannot produce (the D1/
D2/D3a/D3b storage-profile markers, on a profile whose VT-d programming
this QEMU 8.2.2 cannot emulate) are pre-declared host-gated-open with the
owner-side commands recorded — the WS4-CANON-1 precedent, no waiver, no
sandbox substitute claimed. The remaining open surface is exactly: the
phase-11 PI implementation contract, the registry payload's
reply-failure hardening, the D3 multi-client/zero-copy open question, and
the standing host-gated matrix (I.3B multi-AP KVM, PS1 twin,
multi-AMD-unit flush, multi-AP AUD-055 exercise, VT-x launch runtime,
storage runtime).

Order rationale: A1/A2 close the copyout theme completely (with 9.1/9.2, both arch fastpaths become copyout-free by construction) with the smallest kernel diff while the sibling arm is fresh from 9.2, and the plan-time second defect rides the same step; B1 is doc-only and lands the architect decision the ledger has carried for two phases, unblocking phase 11 regardless of what follows; C is the large end-to-end track and lands design-first (the 9.4 discipline), streaming before the server split because the server consumes the streaming contract; D closes. Host-gated items are listed in every step report and never attempted in-sandbox.

## Forbidden before the corresponding exits

- No PI implementation in this phase — B1's verdict binds it to phase 11's gated steps.
- No new kernel syscall/IPC primitive in D3 — the mapping is userland-only over the existing ABI; a contrary conclusion is STOP-and-report.
- No ABI/wire change without a policy note in `shared`.
- No passthrough or active-IOMMU expansion without the R0.6/R0.7 gates.
- No I.3B start (E1 verdict HOLD, host-gated).
- Toolchain pin and `sha2` `force-soft` are never changed to clear a gate.
- Never weaken a test; a fixture that cannot be built honestly is a STOP-and-report, not a marker without evidence.
- No sandbox substitute for host-gated runtime markers (WS4-CANON-1 precedent; pre-declared in C1).

## Step protocol (carried; every step, no exceptions)

Implement → self-review → fix → re-review until a pass finds nothing; gates per kernel-touching step (default `cargo check`, step profile check, r01a-host from neutral CWD with `RUST_MIN_STACK=16777216 --test-threads=1`, component + platform suites, TCG boot smoke with fresh OVMF vars, default-identity sanity when default-reachable code changed); evidence sidecar `kernel/logs/solo-integration/<step>-<name>.cmd.txt`; PLAN-PHASE10.md sequencing ledger updated in the same commit; publish to the solo-integration line only (PR discipline unchanged; never touch `phase5-reconciled` or `main`).
