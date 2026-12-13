# Lane 7 (Security) — wave48 threat-model update, post-wave47

Analysis only. No code changed by this document, nothing merged or
pushed by the lane. Base for Lane 7 claims: `orch47/lane7` tip
`0813fd9d3` on wave46 base `b7e0cbf0c`. Cross-lane wave47 items are
named as integration inputs, not as facts of this branch: they become
part of the model only after the integrator merges them, flips the
census pins, runs the full gates, and re-runs a TCG boot on the
integrated tree.

Status discipline, unchanged: host-TESTED is not BOOTED, BOOTED is
not INTERACTIVELY VALIDATED, and a design is not an implementation.
Lane 6 reported the first real TCG boot on its lane tip
(bootloader → kernel → init spawn + scheduler, serial-observed),
with init IPC bootstrap then failing at `SYS_RETYPE`. That is a
major change in what can be observed next; it does not retroactively
validate any runtime leg in this document.

## 1. What wave47 changed in the model

Wave47's security centre of gravity moved. Before it, the dominant
known risk class was **ambient authority by inheritance**: long-lived
tasks configured with cspace `0` or otherwise inheriting a parent's
whole root, so compromise of one component silently became compromise
of everything the parent could name. F1 (wave46, VFS server dedicated
root 2103) proved the pattern; wave47 Lane 7 applied it to the
remaining known instances and then swept the two adjacent classes —
excess rights on mints, and identity confusion on shared endpoints.

Closed in this branch (evidence: wave47 security summary
`5ef54848d`, commits `5041e0574`, `42233cf7a`, `6d2b17731`,
`512f768c0`; independently verified by Lane 8):

1. **AI daemon** — dedicated root slot 87, local 1 = policy cap only.
   Was: policy authority plus every init cap.
2. **Keyboard driver** — dedicated root slot 94, locals 1/2/3 =
   IRQ-notif wait / IRQ ack / console-notif signal. Was: IoPort/IRQ
   authority, device-controlled scancode parsing, plus full init
   root. This was the worst parser-exposure × authority product in
   the system.
3. **LLM workers (×3)** — per-worker radix-6 roots (init slots
   3650–3652), local 1 = start READ, local 2 = done WRITE; agent
   holds each root READ-only. Was: whole `llm_agent` root for a
   matmul worker. After this, **zero known long-lived configures
   with root inheritance remain**.
4. **Grant excess** — scratch frame `0xFFFF_FFFF` →
   `RW|GRANT|REVOKE`; echo registry cap `WRITE|GRANT` → `WRITE`;
   VirtioDevice broker policy `RW+GRANT+REVOKE` → `RW`. GRANT is
   now present only where the holder must actually delegate, because
   IPC transfer requires GRANT on the source and deposits rights
   unchanged.
5. **Registry name hijack** — per-client badges (registry 1, llm 2,
   vision 3, virtio 4; echo 1 in the test namespace), owner-checked
   re-register in both registry implementations, ownership checked
   before capacity, `NOT_OWNER` status 5. Was: badge 0 for all,
   any client could rebind `llm_agent` to its own endpoint.
6. **Service-endpoint receive theft** — llm slot 3 is RW with no
   GRANT and never leaves the agent; new slot 4 send-only
   `WRITE|GRANT` is what gets registered. Was: lookup clients held
   READ on the llm endpoint and could steal requests and reply as
   llm.

Adjacent wave47 work that changes the model once integrated:

- **Lane 3**: six leak-on-refusal classes fixed in kernel admission
  paths (retype watermark rollback, `create_root_cspace` rollback,
  frame-map metadata registration, copy/mint/move/deposit CDT
  rollback, `SYS_VSPACE_MAP_ANON` partial rollback, TCB_CONFIGURE
  stack reconfigure). Resource-exhaustion-by-refusal is a security
  property: repeated refusals must not drain untyped/PMM/registry/
  CDT. Lane 8 confirmed all five second-commit classes, with one
  real ressalva (stack-reuse PTE check, §5 R2).
- **Lane 9**: evidence-forgery sweep. Serial-marker parsing and
  every `verify-*`/`validate_*`/matrix script now anchor positive
  markers to line start; a single `echo` line with all markers no
  longer passes as boot evidence. This protects the *evidence*
  boundary, which is what every other claim in this document rests
  on. `check-all.sh` 9/9 PASS on the Lane 9 tip.
- **Lane 1**: shell streaming loops bounded (`CAT_MAX_READS`,
  `LS_MAX_ENTRIES` = 2048) against a dishonest always-full server;
  control-byte paths refuse distinctly instead of collapsing into
  "VFS unavailable"; `ps`/`cap` no longer print invented live data.
- **Lane 2**: VFS serve-path semantics pinned at wire level
  (stale handles, traversal clamped at root, rename/unlink/capacity
  refusals atomic with zero mutation, malformed frames fail closed;
  harness pump `frame_count` bound mirroring guest
  `VFS_SERVER_MAX_FRAMES = 130`). vfs-core 1439/1439.
- **Lane 5**: bridge length validation composed
  (`check_op_frame_lengths`, cross-field tail fit) and every §6
  error mapping made a pure exhaustive function. No call site yet:
  codec ADR-0016 remains deferred, so this is preparation, not
  runtime behaviour.
- **Lane 4**: VMX/SVM PIC/PIT state unified (real 8259 ICW
  sequence, identical HLT timer-wake gates), exit/MSR/port
  reporting parity. KVM validation remains BLOCKED (no `/dev/kvm`;
  TCG does not expose VMX/SVM to the guest). Linux has not booted
  to `/init`; no compatibility is claimed.
- **Lane 6**: first TCG boot (above) plus the next blocker
  diagnosed: bootstrap endpoint retype refused because
  `is_address_in_usable_ram` consults BootInfo `Usable` regions
  only, while bootstrap Untyped is PMM-allocated including
  reclaimed bootloader frames. The fix must distinguish PMM-owned
  RAM from genuinely reserved/MMIO memory **without weakening the
  check** — this is the single most security-sensitive pending
  change in the tree (§5 R1).

## 2. Assets

Ranked by consequence of compromise, not by likelihood:

| # | Asset | Why it matters |
|---|---|---|
| A1 | Kernel authority itself: cap space, CDT, registries, PMM/untyped accounting | Everything else is derived. A leak, alias, or double-free here voids every userland boundary. |
| A2 | Init root and spawn/loader authority | Init mints every root, badge, and grant. Whoever inherits or reaches it owns the system — the wave47 inheritance class. |
| A3 | Policy authority (AI daemon policy cap: `SYS_TCB_MIGRATE`, `SYS_POLICY_INJECT`) | Scheduling/policy control over other tasks. Now isolated in root 87, local 1. |
| A4 | Device authority: IoPort/IRQ (KB), VirtioDevice broker cap, DMA/IOMMU mappings | Hardware reach; DMA is memory reach. INV-SYM broker interface is the control. |
| A5 | Service identity and request streams (registry bindings, service endpoints, reply paths) | Hijack/impersonation redirects work and data without touching the kernel. Wave47 closed the two known instances. |
| A6 | User data in VFS / future persistent storage | Today mock/tmpfs-class, empty at boot; persistence (wave48 Option B sector RPC) makes this a durable asset with crash-consistency requirements. |
| A7 | AI/LLM service surface: prompts, scratch frame, worker job pointers | Untrusted input into native inference; workers now least-privilege, agent remains a broad holder. |
| A8 | Boot chain and evidence: BootInfo, ESP/D1 images and pins, serial markers, gate scripts | Forged or stale evidence converts every other failure into a false green. Lane 9 anchoring + image pins defend this. |
| A9 | Availability: untyped/PMM/CDT/slot budgets, exit budget, bounded loops | Refusal-path leaks and unbounded loops are denial-of-service against spawn and shell. Lane 3 + Lane 1 work defends this. |
| A10 | Linux guest / driver domain (future) | A second kernel inside the trust boundary; bridge contract (Lane 5) and hypervisor exit handling (Lane 4) are its controls. Not yet running. |

## 3. Trust boundaries after wave47

```
                    ┌─────────────────────────────────────────┐
                    │ Kernel (A1)                             │
                    │ cap/CDT/registry/PMM, syscall gates,    │
                    │ IPC deposit, revoke sweep               │
                    └───────────────▲─────────────────────────┘
                                    │ syscalls only
        ┌───────────────────────────┴───────────────────────────┐
        │ Init / loader (A2) — mints all roots, badges, grants  │
        │ Trusted computing base with the kernel.               │
        └──┬────────┬────────┬────────┬────────┬────────┬───────┘
   dedicated roots, least-privilege locals, fail-closed spawn chains:
   ┌───────▼──┐ ┌───▼────┐ ┌─▼──────┐ ┌▼───────┐ ┌▼──────┐ ┌▼────────┐
   │ VFS srv  │ │ AI     │ │ KB drv │ │ Shell  │ │Console│ │ Registry│
   │ root2103 │ │ root87 │ │ root94 │ │ own    │ │ own   │ │ radix12 │
   │ loc 1/2  │ │ loc 1  │ │ loc1-3 │ │ root   │ │ root  │ │ own     │
   └──────────┘ └────────┘ └────────┘ └───▲────┘ └───────┘ └──▲──────┘
                                          │ WRITE req /       │ badged
                                          │ READ reply,       │ WRITE
                                          │ badge 0, sole     │ (RW self)
                                          │ holder            │
   ┌──────────────────────────────────────┴───────────────────┴──────┐
   │ Agents (fresh radix-12 root each): llm / vision / virtio-blk    │
   │ slot3 RW self (no GRANT) · slot4 WRITE|GRANT send-only (reg.)   │
   │ llm workers: own radix-6 roots, locals 1/2 only                 │
   └─────────────────────────────────────────────────────────────────┘
   roottask / provider_svc: minimal root ADR-0005, brokered extras
   Validation threads: 8 sites / 5 TCBs zero-root, short-lived,
   deleted in scope, no untrusted input — the only remaining
   inheritance, safe by construction and pinned.
```

Boundary rules now in force, each pinned or gate-checked:

- **No long-lived task inherits a parent root.** Every persistent
  component runs in a dedicated cspace containing only the caps it
  uses, renumbered to small locals. Spawn chains are short-circuit
  fail-closed: any refusal aborts before configure/start, never a
  half-built task.
- **GRANT means "may delegate" and appears only there.** IPC
  transfer requires GRANT on the source and deposits rights
  unchanged (cross-CSpace frames also REVOKE). Receive authority
  (READ on a service endpoint) is never in a delegable cap.
- **Identity is in the cap, not the message.** Registry clients are
  distinguished by loader-minted badge (unforgeable without GRANT);
  owner-checked re-register; service callers today still share
  badge 0 on the send mint (residual R3).
- **Sole-holder identity where badge is 0.** Shell↔VFS rests on the
  shell being the only holder of the WRITE request cap (no GRANT)
  and READ reply cap. A second VFS client breaks that assumption
  and must get a distinct badge + per-client reply endpoint first.
- **Refusals are atomic and leak-free** (Lane 3, pending
  integration): no watermark, registry entry, CDT node, PTE, or
  partial mapping survives a refused operation; success paths
  unchanged.
- **Evidence is anchored.** Positive boot/serial markers count only
  at line start; forbidden markers remain substring (fail-closed);
  image pins verified by gate; INCOMPLETE is never PASS
  (`MISSING-NEGATIVE-CONTROL` rc=2 until the assist crate lands).
- **Guest/host and native/Linux remain separate claims.** TCG boot
  evidence is for the lane tip that produced it; KVM, SMP remote
  legs, and Linux `/init` are unobserved and must not be inferred.

## 4. Attacker model

In scope, in rough order of realism for Native Alpha:

1. **Compromised userland component** (agent, driver, service)
   trying to escalate beyond its root: mint/retype/configure
   others, steal requests, hijack names, proliferate send access,
   exhaust shared budgets. This is the model wave47 was built
   against; assume any single component can be fully hostile.
2. **Hostile input parsers**: scancodes (KB), shell line input,
   VFS wire frames, bridge frames (future codec), ELF loading,
   BootInfo/metadata sizes. Assume crafted bytes at every parser.
3. **Dishonest server / peer**: always-full VFS replies, malformed
   frames, lying length fields, duplicate/stale correlation —
   bounded loops and fail-closed decode are the controls.
4. **Resource exhaustion**: repeated refusals, lookup spam,
   mint/CDT/slot consumption, exit-budget burn. Budgets are finite
   and shared (`MAX_CDT_NODES = 2048`, radix-12 agent roots,
   4 MiB bootstrap untyped); exhaustion must refuse cleanly, never
   corrupt or silently evict.
5. **Evidence forgery / false green**: crafted logs, stale pins,
   substring markers, expected-red gates drifting into ignored
   red. Treated as a security failure, not a process nit.
6. **Linux guest as attacker** (future): unknown exits/MSRs/ports,
   PIC/PIT programming, DMA via virtio. Currently contained by
   not running; Lane 4 reporting parity is preparation.

Out of scope for Alpha, recorded so nobody overclaims: physical
attacker, firmware/UEFI compromise below OVMF, side channels
(timing/cache) between tasks, speculative execution, and a
compromised kernel or init (TCB — see §6). Badge is identification,
not authentication for destructive operations, until the registry
mint-authority residual (R3) is revisited.

## 5. Remaining residuals, ranked

**R1 — Boot retype RAM check (pending fix, highest sensitivity).**
Init IPC bootstrap fails because `is_address_in_usable_ram` trusts
BootInfo `Usable` only while bootstrap Untyped is PMM-owned
including reclaimed bootloader frames. The fix touches the line
between "RAM the PMM owns" and "reserved/MMIO that must never be
retyped into normal objects". A careless widening (e.g. trusting
PMM allocation alone, or treating reclaimable regions as usable
before ownership is proven) reopens device-memory aliasing.
Requirement: security review of the exact predicate, negative pins
for MMIO/reserved frames, and serial evidence that bootstrap
proceeds. Owner: Lane 6 fix, Lane 7/8 review.

**R2 — Lane 8 ressalvas not yet fixed.** (a) TCB_CONFIGURE stack
reuse does not verify `translate(stack_va) == Some(old_phys)`
before zeroing — reconfigure after a manual remap could zero a
foreign frame (fix assigned to Lane 3). (b) ICW1 mask-reset
diverges from the 8259 datasheet (code `0xff`, spec clears IMR) —
conservative, comment wrong; decide consciously. (c) VMX PIT latch
reset missing vs SVM. (d) Stale VM-entry injection if RIP advance
fails after injection vmwrite. (e) Stale `UntypedMemory::watermark`
doc (now decreases on refusal). None is a known exploit today;
(a) is the only one with a memory-corruption shape.

**R3 — Send-access proliferation + anonymous callers.** Lookup
clients hold `WRITE|GRANT` badge 0 on service endpoints: they can
re-delegate SEND forever, irrevocably per-client, and services
cannot distinguish callers. No receive/impersonation path.
Designed fix exists (`0813fd9d3`: kernel mint-on-transfer
attenuation + registry-retained per-client mint slots, WRITE-only
badged client copies, per-client/per-service revocation). Until
it lands: do not authorize sensitive operations by badge, and
treat any looked-up cap as public send access. Registry compromise
under the design buys caller impersonation toward services, never
READ — accepted for Alpha, revisit with introducer pattern before
badge-based authorization.

**R4 — Runtime legs are code-proven, not observed.** AI/KB root
headroom, KB console-signal copy, LLM worker locals, badge
delivery, owner replace on restart, send-only lookup behaviour,
Lane 3 rollbacks under real spawn pressure: all host-pinned,
none guest-observed, because boot stopped at init IPC bootstrap.
Wave48's first security deliverable is observation: integrated
tree → TCG boot past bootstrap → serial markers for each leg.
Until then every runtime claim in this document is provisional.

**R5 — Vspace 0 sharing (AI/KB, F1 precedent).** Dedicated cspace
roots still run in vspace 0 (init image/shmem/telemetry). Cap
isolation is real; memory isolation is not claimed. A memory bug
in AI/KB is bounded by caps it can invoke, not by address space.
Decide explicitly whether Alpha accepts this or funds per-task
vspace for device/policy holders; do not let "dedicated root"
be misread as full isolation.

**R6 — F-GC-2 remote leg OPEN; SMP/KVM unvalidated.** Local IoPort
revoke healed, remote disarm is a host-tested protocol with no
kick wiring; F-IRQ-11 healed on the local disposition. Multi-AP,
TLB shootdown under concurrency, and nested VMX/SVM need a KVM
host this environment does not have (`/dev/kvm` absent). Any SMP
or Linux-guest claim before that campaign is unfounded.

**R7 — Persistence arrives in wave48 (new asset, new boundary).**
Option B sector RPC (architect decision): virtio-blk driver as
sector service, DMA authority stays in the driver, VFS server
gets WRITE-send/READ-recv locals 3/4 in root 2103, request badge
`SECTOR_RPC_BADGE_VFS = 1`, superblock-last write-back, poisoned
sink on driver death, fail-closed seed (never silent
empty-writable over a data disk). Threats to design against from
the start: torn superblock (accepted until D2 generation/checksum
+ shadow superblock), driver compromise = disk contents (but not
DMA beyond its mappings), shell `write` verb as the first durable
user-data path, two-boot proof with anchored markers and host-side
image parse. No persistence claim before that proof runs.

**R8 — Bridge codec is the next parser.** ADR-0016 codec will read
hostile frames (magic/len/class/op/tag, tails) before dispatch.
Wave47 prepared composed length validation and exhaustive §6
mappings; 7 of 14 design decisions resolved by evidence, 7 open
(close disposition, direction enforcement home, tag allocation,
epoch minting, EXPORT name semantics, ERR detail policy, stream
EOF). Golden vectors exist for HELLO/EXPORT/ERR/FUNC. Risk is
implementing decode that buffers on declared length, resyncs, or
re-derives precedence at the call site — all explicitly designed
against; keep it that way.

**R9 — Budget exhaustion as a shared fate.** CDT 2048, mint pools,
slot budgets, lookup-spam deposits, exit budget 100k. Refusals
are now clean (Lane 3), but quotas/rate limits mostly do not
exist; one hostile component can still deny service to others by
consuming shared pools legitimately. Alpha-acceptable if refusal
is clean and attributable (badges help); revisit before
multi-tenant claims.

**R10 — Evidence debt.** Parity self-test `MISSING-NEGATIVE-CONTROL`
rc=2 (assist crate absent; tables must not be fabricated), ESP pin
drift expected at integration (re-pin deliberately, never train
ignoring the gate), census flips owed (vb 155→168, vfs 1430→1439,
serial 69→76, first-boot 62→66, cat-breaks 4→5, wave30
shown-token), clippy component damage in the shared toolchain.
Each is small; collectively they are how false greens start.

## 6. Trusted computing base

Kernel + init/loader + registry (naming) + the evidence chain
(gates, pins, anchored markers). Wave47 shrank what sits *outside*
the TCB with ambient authority; it did not shrink the TCB itself.
Registry compromise is bounded (R3) but real. Init remains the
single minter of roots/badges: a bug in spawn provisioning is a
system bug, which is why fail-closed chains and slot-canon gates
(`check-cspace-slots.sh`) are security controls, not bookkeeping.
Any wave48 feature that adds a minter (registry attenuated mint,
sector RPC, thread-query grants for live `ps`) must state its
authority delta in exactly those terms before implementation.

## 7. Wave48 security priorities

In order; each with its evidence requirement:

1. **Land R1 correctly.** Review the usable-RAM predicate fix,
   negative pins for reserved/MMIO, boot past init IPC bootstrap
   on the integrated tree, serial evidence. No weakening to get
   green.
2. **Observe the wave47 runtime legs (R4).** Integrated TCG boot
   with anchored markers per leg (roots, badges, owner replace,
   send-only lookup, worker locals). Convert code-proven to
   observed, or record the failure honestly.
3. **Fix R2(a) stack-reuse PTE check** and close R2(b)–(e)
   consciously (fix or documented divergence).
4. **Implement attenuated lookup (R3)** in the designed order:
   kernel mint-on-transfer → registry own-cnode slot → attenuated
   lookup + generation/revocation → badge-0 refusal. Endpoint-only
   v1. Pins for rights-exactness, badge shape, pool bound, revoke
   subtree; echo payload parity.
5. **Persistence boundary review (R7)** before the first durable
   write: sector RPC caps/badges as designed, seed fail-closed,
   write-back order, two-boot proof. D2 generation/checksum
   immediately after the first slice, not indefinitely deferred.
6. **Codec implementation under the frozen contract (R8)**:
   header → validator → fixed payloads → tails → session →
   stream adapter; golden vectors become tests; open decisions
   closed explicitly, precedence never re-derived at call sites.
7. **Live `ps`/`cap` without ambient disclosure**: curated READ
   TCB grants + `SYS_TCB_QUERY` as designed by Lane 3; telemetry
   thread table rejected (world-readable state + covert channel).
   Negative pins: snapshot/control still refuse cross-root.
8. **Shell write door + typed guest errors** (Lane 1 plans):
   write verb born typed, conditional notice only when no Decoded
   answer was obtained, census pins flipped deliberately.
   Rights review for the shell pid before the arm ships.
9. **Budget/DoS hardening where cheap (R9)**: mint pool caps,
   lookup quotas if spam is observed, exit-budget reporting
   already landed (Lane 4) — measure before adding policy.
10. **KVM/SMP campaign when hardware exists (R6)**: F-GC-2 remote
    leg, multi-AP, Linux guest to `/init` with first-unsupported
    exit logging. Until then, keep claims at TCG/TESTED level.
11. **Evidence hygiene (R10)**: assist crate or explicit
    expected-red disposition, ESP re-pin discipline, pre-push
    gate (Lane 9 plan) so check-all + suites + bare-metal builds
    run cheapest-first before any push.

## 8. Non-claims

- Nothing in wave47 was BOOTED on the integrated line at freeze
  time; Lane 6's boot is lane-tip evidence, init bootstrap
  incomplete, shell not interactively validated.
- Linux compatibility, SMP correctness, DMA/IOMMU isolation on
  hardware, and persistence are **not** claimed.
- Badge is identification/attribution, not authentication.
- Dedicated cspace root ≠ memory isolation while vspace 0 is
  shared (R5).
- Designs (attenuated mint, sector RPC, codec, thread query,
  write door) are reviewed plans, not running code.

The wave47 result, stated plainly: the known ambient-authority and
impersonation classes are closed and pinned, refusals no longer
leak, and evidence can no longer be forged with an `echo` line.
What remains is observation (boot past bootstrap), one sensitive
predicate fix (R1), revocation-grade delegation (R3), and the new
boundaries wave48 deliberately creates (persistence, codec, live
introspection) — each of which must arrive with its authority
analysis and its proof, or not arrive.
