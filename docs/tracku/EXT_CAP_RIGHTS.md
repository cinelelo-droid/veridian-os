# EXT-CAP-RIGHTS: CNode rights composition

## Final fused view (PR #554)

Integration fusion `666b1fc0e58be76fb897e399c5942f5fbae2e6b2` makes the PR
merge-base `01bb2e5c855add228839ad080673a5b9d49a52b1`. The three EOF
registration conflicts were unioned, keeping the incoming declarations/rows
and appending this lane at END. Assertions remain byte-identical to the
original b389b6fd9 source freeze (SHA256 f21bff138b4ac689611d71efda04c92d0d497494a3f55f72306dcb818ef93f9e).
Production cap/syscall bodies are unchanged; re-derived products remain
470/3810/0, 16768/16736/0 and 7/6/0. Own pins are again 8/0 on fused head,
7/1 on the candidate-overlaid new base (only the new UART hook is absent).
The paired retained foundation sweep is again head 1230/0/19 ignored versus
base 1229/1/19 ignored. No pre-existing retained failure is healed.

The final FEATURED union is **134+16+11=161 PT_LOAD pages +16 stack +1
DDENV=178** at both new base and fused head, three segments, lane delta zero.
The inherited **base3888/limit4066 capacity178 exactly fits**; no loader bytes
are authored by this lane. This supersedes the old-view inherited-stage
bound below. Base ELF SHA256:
`176742b73f319b750ca264e3023e91802b895e029759229c59ae0945eb4093aa`.
Fused-head ELF SHA256:
`4f9a61524c9133f0ea4948110b44f41d07672b7b9fcab5bc9719128247064125`.
The merged target check and default ABI gate pass. The current full-suite
attempts and red-set status are recorded in the final sidecar addendum.
Carrier remains unavailable without /dev/kvm; guest coverage remains not-run.

The earlier sections and evidence preserve the initial 62ef731dd view and
its bounds. They are historical where this fused-view addendum supersedes
the merge-base, ELF and stage_span measurements.

Branch `feat/ext-cap-rights`, forked from fetched integration tip
`62ef731dddd28c9dde3fce2bf470df8fe4653ab6`. Production edits are confined to
`vmm_smoke/src`. Kernel, shared, libveridian and loader bytes are read-only.

This lane proves the selected CNode COPY/MINT/REVOKE composition, not every
syscall or every capability family. Linux CAP_PRCTL capabilities are a
different security interface; their guest marks are not evidence for seL4
CSpace rights. Other door families are outside this product.

## Implementation and production contract

The VMM's existing payload-window CNode at CPtr 200 is GRANT-bearing and
reachable through the served `SYS_CNODE_MINT`, `SYS_CNODE_COPY`, and
`SYS_CNODE_REVOKE` doors. Init retypes that window from its bootstrap untyped
and moves the cap intact to the VMM (`loader.rs:3663`, `:3727`). The CNode
creation mask preserves GRANT; MOVE preserves that cap's rights. The VMM's
slot-0 self-cap is WRITE-only (`loader.rs:4106`), so it is a destination,
not a grantable source. No new authority, kernel object, ABI field, or guest
protocol is introduced.
`vmm_smoke/src/cap_rights.rs` executes this nine-call chain:

1. Mint a READ|WRITE|GRANT parent at slot 233 from the existing payload-window cap.
2. Derive a READ-only child at 234.
3. COPY from the child to 235: missing GRANT must refuse.
4. COPY from the parent through the child as destination: missing WRITE
   must refuse.
5. COPY through the permitted parent into 235 must succeed. This also
   checks that neither refusal occupied the destination.
6. Revoke the parent; its pre-existing child and copied descendant die.
7. COPY from the old child must refuse.
8. COPY from the old copied descendant must refuse.
9. MINT from the old parent must refuse.

The kernel's legacy refusal is exactly `u64::MAX`, signed -1 (-EPERM).
This is the existing CNode wire, not a newly introduced Linux errno API.
The success marker is behind all nine checks. Cleanup targets only a parent
whose mint succeeded, even when an intermediate check fails. An occupied
scratch slot produces an honest incomplete-coverage message; it never
authorizes revoking the prior occupant.

The hook runs after `uart_rx.reg_write` yields the first actual guest THR
byte. Linux guest output therefore drives the VMM door exercise. The guest
does not itself acquire host CPtrs. Slots 233..235 are below the watchdog
236/237 and consumer 240 bands; init's similarly numbered slots belong to
init's separate CSpace. The original self-cap and payload-window cap remain outside the revoked
subtree, so the root, payload window and hosting VM retain their authority.
A preliminary host fixture incorrectly gave userland slot 0 GRANT; the
read-only loader audit caught that auxiliary assumption before publication.
The final carrier fixture uses WRITE-only slot 0 and a separate CNode at 200.

Read-only production anchors:

- `cap/capability.rs`: CapRights mask/contains/from_bits and Capability::mint.
- `cap/space.rs`: source GRANT, destination CNode WRITE, source/destination
  lookup, CDT derivation, insert funnel, public root-liveness wrappers, and
  revoke plus its cross-CSpace sweep.
- `cap/cdt.rs`: generation-exact derivation and subtree revocation.
- `cap/transfer_policy.rs`: destination insertion predicate.
- `syscall/mod.rs`: complete COPY/MINT arms and row-23 result mapping.
- `syscall/helpers.rs`: the current-thread root/liveness gate.

Two specification distinctions are necessary. Revoke row 23 requires any
valid target CPtr in the caller root, **not a REVOKE rights bit** (the frozen
ABI table explicitly says this). It removes the named cap and descendants,
not every unrelated cap naming the same object. Retype/creation may grant
family-defined REVOKE/EXECUTE rights; it is not a mint/derive operation and
is outside the minted-root monotonicity invariant here.

## Production-executed products and proof limits

The existing `pm_tests/virtq_graph_products.rs` BFS is reused unchanged.
`cap_rights_dispatch.rs` compiles exact production COPY/MINT dispatch arms,
the exact current-root helper, and the exact row-23 result mapping. The host
crate already mounts the complete kernel Capability, CNode, CDT, CSpace,
transfer-policy and ABI modules with `#[path]`. Transitions call those real
bodies; rights enforcement, derivation, insertion and revocation are not
reimplemented in an oracle. Every invariant pin compares the extracted
compiled body text byte-for-byte with the current production source. The
copied dispatch text retains original production comments and UTF-8 bytes;
rustfmt skips those exact excerpts.

Fixtures supply the scheduler's two current-thread roots, clean initial
registry state and allocation storage. CSpace/CDT resets happen only before
replay, not as modeled authority operations. No modelled access reaches
device bindings, IoPorts, IRQs, VM objects or ambient reclaim work. Row 23's
ambient pending-reclaim and IRQ-reap hooks are explicitly outside this
CNode-only composition; an IoPort recompute in the projected result mapping
panics as STOP (d) instead of silently fabricating the unrelated operation.

The rights algebra enumerates all 32 minted-root masks and all 32 requests
at each derivation, with the production COPY-shaped mint between them.
Its keys include every Capability field, root rights and phase. Equivalent
masked requests may merge only when the complete future-relevant state is
identical. Each operation is executed twice to test deterministic results.

The door composition has two CSpaces and all 32 minted-root masks. Derive A,
explicit grant into B, and derive B use masks 0/READ/READ|GRANT/ALL. Ancestor
revoke is inserted at every boundary, including before any work and after
both descendants exist. Each reachable prefix also branches to nine real
COPY/MINT probes, including missing destination WRITE, pre-grant B access,
post-revoke calls, attempted widening, and the 32-bit rights-width boundary.
Probe edges are terminal; repeated mint cycles and allocator exhaustion are
not claimed. Keys retain the **entire action prefix**, so different hidden
registry/CDT histories are never merged using a lossy slot census.

The fixture grants A explicit management authority to deposit into B.
B's root never acquires an A-view implicitly. Isolation requires a successful
COPY grant edge; a rejected grant attempt is not sufficient. Rights refusal
checks compare all scoped CNode slots, object/edge generations and CDT
occupancy. Source-body pins additionally establish that both read-only rights
gates precede CDT allocation and insertion; this covers hidden allocator
mutation that a slot census alone would miss.

The actual VMM carrier function is also host-executed against these kernel
doors with the production 4096-slot root shape. Its marker is captured,
never printed as a guest mark. Nine receipts must exactly match the expected
wire values, the three scratch slots must be empty afterward, and the
original self-cap and source window must remain live. The fixture checks
the real loader slot/creation/MOVE wiring. It contains no staged Linux
frames; live preservation of those frames remains part of the carrier bound.

## Re-derived census and invariant verdicts

Counts below are actual BFS output, not predicted counts. Zero violation
counts mean finite proofs for the stated products and bounds. The unchanged
BFS records shortest parents and prints `WITNESS` before excluding a violating
edge; none of these re-derived products reached a violation.

| Product | States | Transitions | Violations | Terminals | Progress failures |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rights derive/COPY-shaped mint/derive algebra | 470 | 3810 | 0 | 194 | 0 |
| Each CNode composition root mask, 0..31 | 524 | 523 | 0 | 478 | 0 |
| CNode composition aggregate, 32 disjoint roots | 16768 | 16736 | 0 | 15296 | 0 |
| Retained-root/CDT-generation epoch | 7 | 6 | 0 | 1 | 0 |

The aggregate has **800 revoke edges and 13888 rejection edges**. The reused
BFS calls the revoke tally `reset edges`; it does not mean CSpace fixture
reset. Completion/fire/suppression counters are all zero and have no cap
meaning. `products.log` records all 32 per-root lines verbatim, including
their different rejection counts. Pins assert the exact aggregate counts,
zero violations and zero progress failures, as well as source-body identity.

The epoch product retains both the ancestor and descendant capabilities,
revokes their subtree, then remints through a management grant outside that
subtree. It checks that both freed CDT node IDs are really reused with larger
generations. Old retained caps and a stale TCB root stay unusable. The public
CSpace wrapper rejects a root cached before revoke at point of use. Fresh
hierarchical CPtrs through the surviving grant succeed. Six phase edges
include a final group of three checks (cached-root refusal, TCB-root refusal,
fresh-authority control), rather than counting fixture replay calls as graph
transitions. Each phase is reconstructed twice and its scoped state compared;
all required verdicts are checked on both executions. Root attachment in the
scheduler facade is fixture context, not proof of the TCB_CONFIGURE door.
Generation wrap, allocator exhaustion, arbitrary chain length, IPC transfer,
MOVE, and the other syscall/capability families are outside this finite proof.

| Invariant | Production-executed evidence | Verdict |
| --- | --- | --- |
| I1 derived rights subset of immediate parent | Algebra 470/3810 plus door composition 16768/16736; successful doors also conserve type/object/generation | Proven within bounds |
| I2 revoked ancestor and all pre-existing descendants refuse | Composition 16768/16736 plus retained-root epoch 7/6, including a child in B | Proven within bounds; unrelated live branches survive |
| I3 derive/grant/derive cannot launder rights | Algebra 470/3810 plus composition 16768/16736 checks every scoped cap against minted-root rights | Proven within bounds |
| I4 rights gate before authority mutation | Composition 16768/16736 plus epoch 7/6; refusal snapshots and exact source gate-before-allocation/insertion ordering | Proven for COPY/MINT rights refusals; REVOKE has the valid-CPtr contract |
| I5 B gains no A-view without an explicit successful grant | Composition 16768/16736, including probes before grant and after rejected grants | Proven within bounds |
| I6 identical state/call yields identical verdict | Exact-prefix double replay in algebra, composition and epoch, with observable state/generation comparisons | Proven within bounds |

No production violation was found in scope: **0 F-CAP findings, no defect_*
pins**. No kernel fix or scope expansion is required. Eight own pins comprise
six invariant/body-identity pins, the checked carrier/wiring pin and one
successor-admit bookkeeping pin. The existing kernel rights enforcement is
already correct for these products; Part A adds the previously absent VMM
exercise and checks rather than changing that enforcement.

## Gates and named bounds

The requested toolchain exists and was used:
`rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`, `nightly-2026-09-02`.
All commands, hashes and verbatim tails are in
`kernel/logs/ext-cap-rights/cmd.txt`.

- ABI freeze: **PASS**, including the default provenance gate. No kernel/src,
  shared, libveridian or init/loader bytes changed in this branch.
- Requested freestanding `cargo +nightly-2026-09-02 check -p vmm_smoke
  --target x86_64-unknown-none`: **PASS**, with three existing VMM warnings.
- Focused production host own pins: **8 passed / 0 failed** at head.
  Against merge-base 62ef731dd, the identical candidate pin/harness file
  overlays give **7 passed / 1 failed**: only the new UART-wiring assertion
  fails because the base lacks that hook. All six production invariants are
  green at both views. This is an added implementation assertion, not a
  healed pre-existing red. Candidate assertion bytes are unchanged between
  paired views and freeze at the first source commit.
- The focused runner preserves the existing host foundation and production
  mounts, omits **1080 unrelated lane declarations**, and runs the original
  own pin file. Its input hashes and omission census are recorded. It is not
  a full-suite result. A broader run of all 1249 compiled foundation/own
  tests gives head **1230 passed / 0 failed / 19 ignored**, base **1229 passed
  / 1 failed / 19 ignored**. The only differential failure is the same new
  wiring pin; **0 newly red among these retained tests**.
- **BOUND-CAP-SUITE: full paired-suite/red-set gate unavailable: rustc
  SIGKILL (8 GiB cgroup)**. Full base compilation with two jobs and the
  one-job/no-debug retry were killed. Full head compilation also SIGKILLed,
  including the final one-job/no-debug full `--lib` sweep. Filtering own
  tests in the complete crate did not avoid compilation of sibling modules
  and also SIGKILLed. No full baseline/head red sets exist for this lane;
  full newly-red/healed counts and classification are **not-run/unknown**,
  not zero. Sibling ambient bookkeeping/census effects are not claimed
  classified without execution. The mandatory full gate remains pending on
  a larger runner, and the PR remains draft for that reason.
- **carrier unavailable: no /dev/kvm**. One real carrier command was attempted;
  it also stopped at `[ERROR] qemu-system-x86_64 not found`. **guest-mark
  coverage: not-run**. The production-executed graphs and host execution of
  the VMM function are the accepted substitute. The `HOST` receipt line is
  evidence of nine production door checks, not a fabricated guest marker.

FEATURED union measurement on the lane's 62ef731dd-base view used the exact
lane flags and `--features w22-virtio-console`:

```text
RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
PT_LOAD pages, base: 133 + 15 + 11 = 159; +16 stack +1 DDENV = 176
PT_LOAD pages, head: 133 + 15 + 11 = 159; +16 stack +1 DDENV = 176
Lane page delta: 0; three PT_LOAD segments at both views
Base ELF SHA256: 57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c
Head ELF SHA256: febce7bf7edbbc8e366ca4c34eae67d9264f0ecff664c858573e40fc4c68d8f4
```

**BOUND-CAP-INHERITED-STAGE**: base 3888 / armed limit 4063 has capacity
175 while the freshly rebuilt base already demands 176. The lane adds zero
pages and leaves the armed literal and all loader clauses untouched, as
required. An older 175-page ELF was not the correct 62ef731dd comparator;
the fresh base/head measurement above supersedes that preliminary comparison.
The final head ELF was rebuilt after cleaning the VMM package's release
artifacts, avoiding stale Cargo artifacts across the two checkout paths.

A final fetch observed integration advancing to
`3979ed0d132cdec300c824550514714c9f3136d3` (w25-itimer/EPT fixes). The lane's
merge-base remains 62ef731dd. Cap and syscall production bodies are unchanged
across that upstream range; upstream Linux-leg/loader changes are not this
lane's bytes. The counts and ELF hashes here name the measured lane/base
views, not an unbuilt future merge. Integration must re-run its full suite
and union measurement after fusing the branch.

Source/assertion freeze: `b389b6fd9a080586c9910f0617b9cd4813f3ad12`.
The own pin file SHA256 is
`f21bff138b4ac689611d71efda04c92d0d497494a3f55f72306dcb818ef93f9e`;
the later evidence commit does not edit those assertions.
The committed production-executed carrier substitute is
`kernel/logs/ext-cap-rights/products.log`, SHA256
`eb10c863898a1630e4e484d7fe6a937fa945e221276110062bb0b2ac84130cbc`.
Its key receipt is:

```text
HOST production VMM exercise: 9 kernel calls checked; signed refusals=-1; marker captured after checks; guest-mark coverage: not-run
```

The final full-head compilation attempt preceded the auxiliary epoch
replay-twice addition; it had the final production and assertion bytes.
The final graph source subsequently passed both the own-pin and all retained
foundation sweeps. The raw SIGKILL evidence is a compilation/environment
bound, not a claim that a full suite executed on the source-freeze commit.


The final **default ABI gate passes after publication**, recorded in
`abi-final-tracking.log`. This checkout initially fetched only
solo-integration and wave1/integration; after integration advanced, the
tracked integration tip was no longer an ancestor. Even `git push -u` could
not resolve the new feature upstream without a matching fetch refspec.
Fetching the actual pushed feature branch and adding its ordinary fetch
mapping restored the gate's verified integration bound. Intermediate
fallback-to-history failures (five old manifest transitions), the CI-style
merge-base PASS and the final default PASS are all preserved. No checker,
manifest, amendment or frozen-source bytes were changed to obtain the PASS.


Final full-suite status at the fused view: the one-job/no-debug head compile
was SIGKILLed. The pristine new-base compile was attempted with one job,
no debug info and incremental compilation, then explicitly SIGTERMed after
4m18s because the failed head compile already blocked the paired gate.
**That baseline termination was deliberate, not an OOM claim.** Original
62ef731dd baseline attempts did SIGKILL. Full fused newly-red/healed sets
remain not-run/unknown. Own and retained-foundation results above executed
on both fused views; the larger-runner full gate is the remaining draft bound.
A CPtr names its current slot binding: a fresh cap minted under surviving
explicit authority may reuse that slot without reviving a revoked cap.
The epoch checks retained generation-stamped caps and uses a fresh-authority
positive control; it does not claim permanent denial for future new grants.
