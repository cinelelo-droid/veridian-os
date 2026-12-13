# Lane 7 (Security) — wave48 design: registry attenuated-copy minting

Design only. No code changed, nothing BOOTED. Base: `orch47/lane7`
tip `5ef54848d` (wave47 freeze). This closes the wave47 residual:

> Send-access proliferation: lookup clients inherit GRANT on
> send-only service caps and can re-delegate SEND until the registry
> can mint attenuated copies. No receive/impersonation path.
> One shared send mint (badge 0) cannot distinguish lookup clients.

## 1. Current flow (evidence)

- Loader provisions each agent a send-only mint of its self endpoint,
  `WRITE|GRANT`, badge 0, child slot 4
  (`CHILD_CSPACE_SELF_ENDPOINT_SEND_SLOT`, `init/src/loader.rs`
  step 3b). The RW self endpoint (slot 3, no GRANT) never leaves
  the agent.
- The service registers slot 4 with the registry. IPC deposit
  clones rights unchanged (`deposit_ipc_caps_transactional`,
  `kernel/src/cap/space.rs`), so the registry holds `WRITE|GRANT`
  badge 0 on the service endpoint, in a deposited slot ≥16 of its
  radix-12 root.
- On `OP_LOOKUP` the registry replies transferring that same cap
  (`registry/src/main.rs`: `reply_cap`, rights field ignored on
  deposit — the deposited copy is a clone). The init test payload
  (`init/src/registry_srv.rs`) does the same via raw `SYS_SEND`.
- Result: every lookup client holds `WRITE|GRANT` badge 0. It can
  send, and it can re-delegate SEND to anyone, forever, with no
  revocation handle held by anyone except CDT ancestry to the
  service's slot 4. The service cannot distinguish callers
  (badge 0 for all).

## 2. The crux: GRANT-on-transfer

The obvious fix — registry mints a `WRITE`-only badged copy and
sends it — **does not work today**, and the design must not pretend
otherwise:

- `resolve_ipc_send_caps` refuses any transferred cap without
  GRANT, and `deposit_ipc_caps_transactional` re-checks it. A
  `WRITE`-only cap cannot be IPC-transferred at all. That check is
  the delegation gate; removing it would let any holder pass any
  cap it holds, including caps never meant to leave (the exact
  receive-theft class wave47 closed). **Do not weaken it.**
- `SYS_CNODE_MINT` requires: source cap with GRANT in the caller's
  cspace (`resolve_source_grantable`), and a destination CNode cap
  with WRITE in the caller's cspace (`resolve_dest_cnode` +
  `destination_cnode_allows_insert`). Minted rights are
  `source ∩ requested` (`Capability::mint`), badge is set freely,
  child is CDT-derived from the source.
- The registry today holds **no cap to its own root CNode**
  (child slots 0–4: self TCB WRITE, registry RW badge 1, scratch
  frame, self endpoint RW, send mint). It therefore cannot mint
  into its own cspace at all right now, attenuated or otherwise.

So attenuated lookup needs two new pieces, neither of which is a
rights increase for anyone:

1. **Mint-on-transfer attenuation in the kernel** (the load-bearing
   piece): a transfer descriptor that says "deposit a derived copy
   with rights ∩ mask and this badge" instead of "deposit a clone".
   The GRANT check stays on the *source* cap the sender holds;
   the *deposited* copy may drop GRANT (and anything else).
2. **A retained per-(service, client) mint slot in the registry**
   (for per-client revocation), which requires provisioning the
   registry a WRITE cap to its own root CNode.

## 3. Options considered

### A. Registry mints WRITE-only, sends it — impossible (§2)
Rejected: fails the GRANT-on-transfer gate; "fixing" the gate
weakens the capability model.

### B. Registry mints directly into each client's cspace — rejected
Requires the registry to hold a WRITE cap to every client's root
CNode. That is insert-anything authority over every agent —
strictly worse than the residual it closes. Never.

### C. Introducer pattern: service mints per-client on demand — viable, not recommended first
Registry forwards the lookup to the service; the service (holding
RW slot 3, no GRANT — would need a GRANT-bearing master) mints a
badged copy and returns it for relay. Still needs mint-on-transfer
to drop GRANT on the relay leg, adds a round trip, couples lookup
availability to service liveness, and every service must implement
the introducer protocol correctly. It does keep mint authority
with the service rather than the registry (see §7). Keep as the
fallback if registry mint authority is judged unacceptable.

### D. Kernel mint-on-transfer + registry-retained mint slot — **recommended**
Registry keeps the registered `WRITE|GRANT` master. Per lookup it
mints (or reuses) a per-client child in its own cspace, then
transfers it with an attenuation descriptor dropping GRANT.
Client receives `WRITE`-only, badged. Registry retains the child
slot as the revocation handle. Details in §4–§6.

### E. Do nothing / accept proliferation — rejected
Send-only proliferation has no receive/impersonation path, but it
is unbounded, irrevocable per-client, and anonymous (badge 0).
Native Alpha services (LLM/OCR) should not ship that as the
steady state.

## 4. Recommended design (option D)

### 4.1 Kernel: attenuation descriptor on cap transfer

Extend the IPC cap-transfer path with an optional per-cap
attenuation: `{rights_mask: u32, badge: u64}` alongside each
transferred cptr (send and reply paths; raw `SYS_SEND` caps array
and `MessageRegisters.cap_transfer` both need the shape — exact
ABI encoding is an implementation decision, §9).

Semantics, all fail-closed:

- Source cap must still carry GRANT (unchanged gate, both in
  `resolve_ipc_send_caps` and deposit).
- Deposited copy = `source.mint(mask, badge)` semantics: rights
  `source ∩ mask`, badge replaced, CDT-derived from the source
  node. No descriptor ⇒ today's clone behaviour, byte-identical
  for existing callers.
- Attenuation may only *reduce*: mask bits outside the source are
  intersected away, never granted. Badge is sender-chosen (as in
  `SYS_CNODE_MINT` today).
- Transactional deposit is preserved: descriptor validation joins
  the existing pre-commit checks; a refused transfer deposits
  nothing and derives no CDT nodes.
- Frame/SharedFrame rules unchanged (REVOKE requirement, separate
  transaction). Attenuation is specified for Endpoint first;
  other types may refuse a descriptor until audited.

This is a general mechanism, not registry-specific: any delegator
can finally hand out a non-redelegable copy. That generality is
the point — the echo pattern, VFS grants, and future services all
want it.

### 4.2 Registry: retained mint slot per (service, client)

Provisioning change (loader, `spawn_agent` for `is_registry` only,
plus the echo test payload's cspace): mint a cap to the registry's
own root CNode, **WRITE only, no GRANT**, at a new canon slot
(proposed `CHILD_CSPACE_SELF_CNODE_SLOT = 5`; slot canon gate
`tools/check-cspace-slots.sh` updated first, per its own rule).
Authority analysis in §7 — WRITE on its own root is insert/delete
within a cspace it already fully inhabits via deposit; it cannot
reach any other agent's cspace (no cap to them exists in it).

Lookup flow becomes:

1. Resolve name → master slot (registered `WRITE|GRANT` cap),
   owner badge, generation (§4.4).
2. Requester identity = badge on the registry endpoint the lookup
   arrived on (per-client mint, wave47: registry 1, llm 2,
   vision 3, virtio 4; echo 1 in the test namespace). Badge 0
   lookups (legacy/unprovisioned) are refused or served the old
   clone — decision §9; recommendation: refuse with a new status,
   fail-closed, once all clients are provisioned.
3. Cache key `(service entry, requester badge, generation)`. On
   miss: `SYS_CNODE_MINT` master → retained slot, rights
   `WRITE|GRANT`, badge per §4.3. (The retained child keeps GRANT
   so it can be transferred; the client copy drops it via §4.1.)
4. Reply-transfer the retained slot with attenuation
   `{mask: WRITE, badge: same}`. Client deposits `WRITE`-only.
5. On hit: re-transfer the same retained slot (each transfer
   deposits a fresh CDT-derived copy in the client; same badge,
   same rights — idempotent for the client).

Slot budget: registry root is radix 12 (4096 slots); deposits land
≥16; services ≤32 (`MAX_SERVICES`; test payload 16). Retained
mints are bounded by `services × distinct requester badges`.
With today's 4 provisioned clients that is ≤128 slots worst case.
The table must bound it explicitly: fixed mint-slot pool region
(e.g. slots 1024..2048) with a hard cap; pool exhaustion refuses
the lookup with a distinct status (`REGISTRY_FULL` reuse or new
`MINT_EXHAUSTED`) and changes nothing — never evict a live mint
silently (eviction = revocation of a client that did nothing
wrong; if eviction is ever wanted it is a policy decision, §9).
CDT budget: `MAX_CDT_NODES = 2048` system-wide; each retained
mint + each deposited client copy consumes a node. Repeated
lookups by the same client consume one node per transfer in the
client's cspace — a lookup-spam DoS against CDT/slots exists
today already (clone deposit per lookup) and is not worsened in
kind; the retained-mint cache at least bounds the registry side.
Rate/quota policy is §9, not silently assumed.

### 4.3 Rights and badge per lookup client

- **Rights: exactly `WRITE`.** No READ (receive theft), no GRANT
  (proliferation closed: client can neither IPC-transfer the cap
  nor mint from it — both gates require GRANT), no REVOKE, no
  EXECUTE, no undefined bits (mask is exact, intersection makes
  excess impossible anyway).
- **Badge: `(generation << 32) | requester_badge`.** The service
  sees who is calling (requester badge, unforgeable — assigned by
  the loader mint, not chosen by the client) and which
  registration epoch the cap came from. Badge 0 remains reserved
  for direct/legacy caps the service itself minted, so
  registry-mediated callers are distinguishable from direct ones.
  Generation starts at 1 and increments on every owner
  re-registration of that name (restart), so stale caps from a
  previous incarnation are recognisable — and revocable (§5)
  rather than silently still-valid against the new endpoint
  object. (Note: re-registration replaces the endpoint cap; the
  endpoint object may be the same or a new one. Generation in the
  badge lets the service refuse old-epoch callers even when the
  object is reused.)

### 4.4 Registration changes

- Table entry grows: `{name, master slot, owner badge,
  generation, mint cache}`. `registry/src/table.rs` stays pure
  logic: generation bump and cache keying are host-testable
  there; slot allocation/revocation lives in the server loop.
- Owner re-register: bump generation, revoke all retained mint
  slots of the old generation (§5), replace master. The old
  master slot itself: revoke it too (its subtree is exactly the
  old retained mints + deposited client copies) — order matters,
  §5.
- Foreign re-register: still `NOT_OWNER`, checked before
  capacity, unchanged. Lookup by a badge with no provisioned
  identity: §4.2 step 2.
- Wire protocol: register/lookup messages unchanged. New lookup
  refusal statuses are additive. Clients need no change to
  *receive* the attenuated cap — it arrives in the same reply
  slot; they only lose the ability to re-delegate, which is the
  point. Any client currently re-delegating a looked-up cap will
  break loudly (transfer refused), which is the desired audit.

### 4.5 Echo test payload parity

`init/src/registry_srv.rs` must implement the same flow with raw
syscalls (it cannot link libveridian): own-cnode WRITE cap in its
cspace, mint + attenuated send, generation/owner rules mirroring
`registry.elf`. Divergence between the two registries is how the
wave47 hijack survived in both; the design treats parity as a
requirement, with the table logic shared or mirrored and pinned.

## 5. Revocation

CDT ancestry after the change:

```
service slot 4 (WRITE|GRANT, badge 0)
 └─ registry master (deposited clone, WRITE|GRANT)
     └─ retained mint (WRITE|GRANT, badge=(gen,client))   [registry slot]
         └─ client copy (WRITE, badge=(gen,client))       [client slot]
             └─ (nothing: no GRANT, cannot derive further)
```

- **Per-client revocation:** registry `SYS_CNODE_REVOKE` on the
  retained mint slot. CDT revoke + sweep removes the retained
  mint and every deposited copy derived from it, in every cspace.
  The client keeps a slot that is now empty/invalid; its next
  send fails. Other clients of the same service are untouched
  (sibling subtrees).
- **Per-service / restart:** owner re-register (or explicit
  unregister, if added) revokes the old master slot: the whole
  subtree — retained mints and all client copies of that
  generation — dies in one operation. New generation mints fresh.
- **Service-side kill switch:** service revokes its own slot 4;
  every registry master, retained mint and client copy derived
  from it dies, registry cooperation not required. (Slot 3 RW
  receive authority is a sibling mint, unaffected.)
- **What revocation does not do:** in-flight IPC already queued
  on the endpoint is not recalled (endpoint queue semantics are
  orthogonal); a client mid-request may still get its reply via
  the reply path. Document, don't overclaim.
- **Slot hygiene:** there is no `SYS_CNODE_DELETE`; revoke is the
  slot-reclaim operation (sweep removes invalid caps). Retained
  slot reuse only after revoke completes; cache entry removed in
  the same server-loop step (single-threaded loop = linearization
  point, as today). Mint-then-reply failure: if the reply transfer
  fails after a fresh mint, keep the retained mint cached (it is
  valid and reusable) or revoke it — either is safe; keeping it
  is simpler and bounded by the pool cap. Never leak an untracked
  mint slot: every mint is recorded in the cache before transfer.

## 6. Failure modes

| Failure | Behaviour |
|---|---|
| Mint pool exhausted | Lookup refused, distinct status, no state change, existing clients unaffected. |
| CDT exhausted (2048) | Mint/transfer refused by kernel; lookup refused, no partial deposit (transactional), cache unchanged. |
| Master cap invalid (service revoked slot 4) | Mint fails; lookup refused; entry should be dropped/reaped on next owner re-register. Registry must not fall back to cloning anything. |
| Reply transfer fails | Client gets error/no cap; retained mint stays cached and valid for retry (§5). |
| Registry crash/restart | All retained mints and masters die with its cspace; client copies are CDT-derived from masters, so they die too — services must re-register, clients re-lookup. Fail-closed, if disruptive; same as today's registry-death semantics for bindings, now also for issued caps. |
| Compromised lookup client | Holds WRITE-only badged cap: can spam the service as itself (badge identifies it), cannot re-delegate, cannot receive, cannot impersonate another client (badge is in the cap, not the message), cannot mint. Revocable per-client. |
| Compromised registry | See §7 — bounded but real: can mint WRITE|GRANT copies of any registered service endpoint with any badge, i.e. impersonate any caller *to a service* and proliferate send access. Cannot gain READ on service endpoints (intersection with WRITE|GRANT master), cannot receive service requests, cannot touch caps never registered. |
| Compromised service | Own endpoint only; slot 4 revoke kills its whole issued subtree. Cannot mint badges on other services (no master for them). |
| Lookup spam | Bounded registry-side by mint cache + pool cap; client-side deposit/CDT consumption per lookup is pre-existing. Quota policy §9. |
| Generation overflow | u32 generation; at 2^32 re-registrations the name must refuse further re-register rather than wrap into a live badge space. Practically unreachable; specify fail-closed anyway. |

## 7. Authority analysis

**Who holds mint authority:** the registry, by possession of the
registered `WRITE|GRANT` master — the same possession that today
lets it hand out clones. The design does not create a new
authority holder; it makes the existing holder's delegation
attenuated, badged, cached and revocable instead of cloned,
anonymous and permanent. Minted rights are intersection-bounded
by the master (`WRITE|GRANT`), so registry compromise cannot
escalate to READ/receive/impersonate-the-service — the wave47
receive-theft fix survives registry compromise. What registry
compromise *does* buy is caller impersonation toward services
(forged badge) and send proliferation. That is inherent to any
naming service that mediates introduction; option C (introducer)
moves badge-minting to the service and is the alternative if
that residual is judged too large. Recommendation: accept for
Native Alpha (registry is small, single-threaded, no untrusted
input beyond name words + one cap), record explicitly, revisit
with option C if services start authorizing by badge for
sensitive operations. **Corollary: services must not treat badge
as authentication for destructive operations until that revisit;
badge is identification/attribution and rate-limiting input.**

**Own-cnode WRITE cap for the registry:** insert authority into a
cspace whose contents the registry already controls by deposit
and revoke. It cannot name any other agent's cnode (no such cap
is provisioned), cannot mint from caps it does not hold, and the
cap itself is WRITE-only/no-GRANT so it cannot be delegated.
Net new authority: mint/copy/move *within* its own root from caps
it already holds with GRANT. That is precisely the retained-mint
operation and nothing beyond its own walls.

**Kernel attenuation descriptor:** sender-side only, reduction
only, GRANT gate unchanged. No caller gains rights it did not
hold; deposited copies are strictly weaker than or equal to
today's clones. CDT derivation keeps every copy revocable by
ancestors — attenuation does not create unrevocable caps.

**Client authority strictly decreases** (`WRITE|GRANT` badge 0 →
`WRITE` badged). **Service authority unchanged**, plus caller
identification it did not have. Capability model not weakened
anywhere; one kernel mechanism added, reduction-only.

## 8. Migration / staging

1. Kernel attenuation descriptor + host tests (deposit rights/
   badge, GRANT gate intact, transactional refusal, clone path
   unchanged). No userland change; nothing uses it yet.
2. Loader provisions registry own-cnode WRITE slot 5 (canon gate
   first); registry mints retained children but still transfers
   clones — proves mint/slot/cache machinery with zero client
   visible change. (Optional staging; may fold into 3.)
3. Registry + echo payload switch lookup to attenuated transfer,
   generation + revocation on re-register, new statuses.
   Clients unchanged. Audit: grep for re-delegation of looked-up
   caps before flipping.
4. Badge-0 lookup refusal once every client is provisioned with a
   registry badge; remove any clone fallback.
5. Pins: table generation/cache host tests; kernel deposit
   attenuation tests; sec pins for rights-exactness (WRITE only),
   badge shape, pool bound, revoke subtree; serial fixture for
   register→lookup→send→revoke→send-fails when boot evidence
   exists. Runtime legs remain code-proven until then — TESTED
   at most, not BOOTED.

## 9. Decisions for the architect

1. **ABI encoding** of the attenuation descriptor (per-cap struct
   in the caps array vs new syscall variant). Recommendation:
   extend the existing transfer descriptor; no new syscall number
   if encoding allows.
2. **Badge-0 lookup**: refuse immediately vs temporary clone
   fallback. Recommendation: refuse, fail-closed, after auditing
   provisioned clients (all four current clients have badges).
3. **Mint pool size / quota**: fixed pool (proposed 1024 slots)
   and whether per-requester lookup rate limiting is in scope.
   Recommendation: fixed pool, no rate limit in v1, status on
   exhaustion.
4. **Registry mint authority residual** (§7): accept for Alpha vs
   require introducer (option C) before badge-based authorization.
   Recommendation: accept + document badge as identification, not
   authentication, until revisited.
5. **Unregister op**: add explicit owner unregister (revoke master
   + drop entry) alongside re-register replacement.
   Recommendation: yes, small, completes revocation story.
6. **Attenuation for non-Endpoint types**: refuse descriptor
   initially (Endpoint only) vs general. Recommendation:
   Endpoint only in v1.

## 10. What this does not claim

- No implementation exists; all runtime behaviour above is
  designed, not observed. Nothing BOOTED.
- Badge identifies the *provisioned client*, not a human, process
  instance, or intent; a compromised client sends as itself.
- Revocation does not recall queued IPC or replies in flight.
- Registry compromise residual (§7) is accepted-by-design in this
  proposal, not solved.
