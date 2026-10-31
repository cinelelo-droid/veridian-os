# VBRIDGE-CONTRACT — the `vbridge` guest↔`vmm` wire (v1)

Status: **RATIFIED** — architect-signed at merge `e1887bf` (PROPOSED at
`4daad66`; PLAN-PHASE30 step 30.4, ruling P30-R8). This wire
is **frozen at R0.12** and versioned from v1 — DQ-LDD-1's recorded
disposition: a contract that crosses a trust boundary, never a
`vmm`-private protocol.

DQ dispositions (architect): DQ-VB-1 FUNC envelope (one fh-routed
dispatch; class >=2 reservable). DQ-VB-2 permit-but-refusable
(parallel ATTACH unless FUNCTION_BUSY). DQ-VB-3 PING/PONG kept in v1
(the K-exit evidence line depends on it). DQ-VB-4 epoch rides the wire
in HELLO_ACK. DQ-VB-5 asymmetry ratified — reserved fields hard-fail,
teardown reason tolerated-but-reserved.

Normative anchors: ARCH-DECISION-3 — R-LDD-3 (`vbridge` is the only
project-authored guest code), R-LDD-4 (the guest is hostile input —
EN-03), §3 (this wire is not kernel contract surface; the kernel gains
nothing for it); roadmap R-31-1/R-31-2 (the virtio-vsock binding and the
one-daemon ruling stand); R0_8 §7.2 (the EN-03 consumer obligations the
`vmm` side already owes). `shared/src/vbridge_contract.rs` is the single
source of truth for every constant this document cites: the `vmm` crate
and the in-guest `vbridge` crate (x86_64-unknown-linux-musl) include the
same file verbatim, so the two ends can never drift on a value.

## 1. Position and scope

The wire connects exactly two peers:

- **`vbridge`** — the guest-side userland daemon, the *connector*
  (below: **C**). It exports the device functions Linux drives and
  serves requests on them.
- **`vmm`** — the Ring-3 VMM driver domain, the *accepter* (below:
  **A**). It attaches to exported functions and issues requests; it is
  the only domain the guest can reach.

Hostility is symmetric by construction (R-LDD-4 applied in both
directions): the `vmm` validates every inbound guest frame as hostile,
and `vbridge` validates every inbound `vmm` frame identically — a
compromised or buggy `vmm` must not corrupt the daemon. This is what
makes the wire a *contract* and not a convention.

The wire carries function-export and function-request traffic only.
It is not kernel contract surface and allocates no `SYS_*` doors: the
`vmm` reaches the guest through its existing mechanism family
(`SYS_GMEM_MAP`, `SYS_VM_INJECT_INTERRUPT` and friends, per AD3 §3
mechanism-not-model). Nothing in this document authorizes a kernel
change.

## 2. Transport binding and framing

**Stream abstraction (what the contract requires):** a reliable,
ordered, full-duplex byte stream whose teardown is observable at both
ends. The contract never depends on message boundaries the transport
does not provide.

**Binding v1:** AF_VSOCK `SOCK_STREAM` over virtio-vsock (roadmap
R-31-1/R-31-2). `vbridge` connects guest→host to
`VB_VSOCK_HOST_CID` (2) port `VB_VSOCK_PORT` (1024); the guest's own CID
is `VB_VSOCK_GUEST_CID` (3). Stream sockets only — no datagram,
no SEQPACKET.

**Frame.** Every message is a 16-byte little-endian header followed by
`len` payload bytes:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `magic` | u32 | `VB_MAGIC` — the wire bytes `b"VB1\0"` |
| 4 | `len` | u32 | payload byte count, header excluded; ≤ `VB_MAX_PAYLOAD` |
| 8 | `class` | u16 | `VB_CLASS_CTL` (0) or `VB_CLASS_FUNC` (1); all others reserved |
| 10 | `op` | u16 | per-class opcode (§5) |
| 12 | `tag` | u32 | request correlation (§5.2); `VB_TAG_NONE` (0) when unattributable |

Header size is `VB_HDR_LEN` (16); the largest accepted frame is
`VB_MAX_FRAME` (65 552). Framing failures (§6) close the stream after
one typed ERR — a peer that cannot be re-synchronized is never trusted
with a second frame.

## 3. Session lifecycle — HELLO, epoch, BYE

Session states per endpoint: `CLOSED → HELLO → OPEN → CLOSING → CLOSED`
(connector side `CONNECTING → HELLO_SENT`).

1. C connects and sends `VB_OP_HELLO` `{version_min:u16,
   version_max:u16, features:u32}` — the inclusive version range it
   implements and the feature bits it requests.
2. A answers `VB_OP_HELLO_ACK` `{version:u16, reserved:u16,
   features:u32, epoch:u32}` or `VB_OP_ERR{VB_ERR_UNSUPPORTED_VERSION}`
   and closes. `version` is the greatest version inside both windows
   (`negotiate_version` in the consts file — v1's window is exactly
   `VB_VERSION_MIN..=VB_VERSION_MAX` = {1}); `features` is the
   request ∩ the responder's supported mask (`VB_FEATURES_V1` = 0 —
   unknown bits are masked, never granted and never fatal). An
   unsupported or unknown version is a typed ERR plus close — never a
   silent fallback.
3. `epoch` is A's monotonic session counter, bumped per accepted HELLO
   (DQ-VB-4: it rides the wire for reconnect observability). Every
   export-id, function-handle and request-tag minted in a session is
   **epoch-scoped**: the instant the stream ends they are all dead.
4. Only `VB_OP_HELLO` is legal before OPEN. Anything else pre-HELLO,
   and a second HELLO inside OPEN, is `VB_ERR_BAD_STATE`.
5. Orderly teardown: either end sends `VB_OP_BYE {reason:u32}`
   (`VB_BYE_SHUTDOWN`/`VB_BYE_RESET`); the peer replies `VB_OP_BYE_ACK`
   and both close. A BYE sender emits no further ops; the peer answers
   any post-BYE op with `VB_ERR_BAD_STATE` until the stream dies.
6. Reconnect: a new stream begins at step 1 — nothing carries over.
   Every exported function MUST re-`VB_OP_EXPORT`; every prior
   attachment is gone. An in-flight request abandoned by epoch death
   is surfaced to its local consumer as a typed failure
   (`VB_ERR_FAULT` class), never silently: the no-silent-success rule
   binds the local surface too.

## 4. Function export and attach

C announces each function it serves; A attaches to acquire a handle:

- `VB_OP_EXPORT` `{func_class:u16, name_len:u16, name[name_len]}` —
  `name_len ≤ VB_NAME_MAX` (32). `func_class` names the function family:
  `VB_FUNC_CLASS_BLK` (1, payload spec lands Phase 33),
  `VB_FUNC_CLASS_NET` (2, Phase 34); all other values reserved — an
  export in a reserved class is `VB_ERR_UNKNOWN_OP`. A duplicate live
  `name` is `VB_ERR_BAD_STATE`. Reply: `VB_OP_EXPORT_ACK {export_id:u32}`
  (export-id 0 is never allocated).
- `VB_OP_ATTACH` `{export_id:u32}` → `VB_OP_ATTACH_ACK {fh:u32}` or ERR:
  `VB_ERR_FUNCTION_UNKNOWN` for an export-id unknown to the epoch,
  `VB_ERR_FUNCTION_BUSY` when the function declines another attachment
  (v1 permits parallel attachments unless the function refuses —
  DQ-VB-2).
- `VB_OP_DETACH` `{fh:u32}` → `VB_OP_DETACH_ACK` — either direction; the
  fh dies on the wire. Further `VB_OP_FUNC_REQ`/`VB_OP_DETACH` naming a
  dead fh is `VB_ERR_FUNCTION_UNKNOWN`. Epoch close kills every fh.
- `VB_OP_FUNC_REQ` `{fh:u32, func_op:u32, args…}` — A→C only; `func_op`
  and `args` are owned by the function family's own spec, opaque to
  this contract.
- `VB_OP_FUNC_RESP` `{fh:u32, status:u32, body…}` — C→A only; echoes the
  REQ's tag. `status` is family-owned, but the field is mandatory — a
  RESP that cannot state its outcome violates the no-silent-success
  rule.

## 5. Op set v1

`class`/`op` pairs are the closed v1 table (`VB_OPS_V1`); op spaces are
per-class. Direction column: **C→A** connector→accepter, **A→C**
accepter→connector, **↔** both.

| class | op | name | dir | min payload | answered by |
|---|---|---|---|---|---|
| `VB_CLASS_CTL` | `VB_OP_HELLO` (0x0001) | version negotiate | C→A | 8 | `VB_OP_HELLO_ACK` / `VB_OP_ERR` |
| `VB_CLASS_CTL` | `VB_OP_HELLO_ACK` (0x0002) | session open | A→C | 12 | — |
| `VB_CLASS_CTL` | `VB_OP_EXPORT` (0x0003) | export function | C→A | 4 | `VB_OP_EXPORT_ACK` / `VB_OP_ERR` |
| `VB_CLASS_CTL` | `VB_OP_EXPORT_ACK` (0x0004) | export id | A→C | 4 | — |
| `VB_CLASS_CTL` | `VB_OP_ATTACH` (0x0005) | attach function | A→C | 4 | `VB_OP_ATTACH_ACK` / `VB_OP_ERR` |
| `VB_CLASS_CTL` | `VB_OP_ATTACH_ACK` (0x0006) | function handle | C→A | 4 | — |
| `VB_CLASS_CTL` | `VB_OP_DETACH` (0x0007) | close attachment | ↔ | 4 | `VB_OP_DETACH_ACK` / `VB_OP_ERR` |
| `VB_CLASS_CTL` | `VB_OP_DETACH_ACK` (0x0008) | detach confirm | ↔ | 0 | — |
| `VB_CLASS_CTL` | `VB_OP_BYE` (0x0009) | teardown | ↔ | 4 | `VB_OP_BYE_ACK` / `VB_OP_ERR` |
| `VB_CLASS_CTL` | `VB_OP_BYE_ACK` (0x000A) | teardown confirm | ↔ | 0 | — |
| `VB_CLASS_CTL` | `VB_OP_ERR` (0x000B) | typed error | ↔ | 8 | — |
| `VB_CLASS_CTL` | `VB_OP_PING` (0x000C) | liveness | ↔ | 8 | `VB_OP_PONG` / `VB_OP_ERR` |
| `VB_CLASS_CTL` | `VB_OP_PONG` (0x000D) | liveness echo | ↔ | 8 | — |
| `VB_CLASS_FUNC` | `VB_OP_FUNC_REQ` (0x0001) | function request | A→C | 8 | `VB_OP_FUNC_RESP` / `VB_OP_ERR` |
| `VB_CLASS_FUNC` | `VB_OP_FUNC_RESP` (0x0002) | function response | C→A | 8 | — |

Every request-class row must produce exactly one response (the named
ACK/RESP/PONG, or ERR). A direction violation is `VB_ERR_BAD_STATE`.

### 5.1 Payloads (little-endian, all fields validated scalar bounds)

- HELLO `{version_min:u16, version_max:u16, features:u32}`
- HELLO_ACK `{version:u16, reserved:u16, features:u32, epoch:u32}` —
  `reserved` must be 0 (nonzero is `VB_ERR_MALFORMED`)
- EXPORT `{func_class:u16, name_len:u16, name[name_len]}` — `name_len ≤
  VB_NAME_MAX` and must consume the payload exactly
- EXPORT_ACK `{export_id:u32}` (nonzero on success)
- ATTACH `{export_id:u32}`; ATTACH_ACK `{fh:u32}` (nonzero on success)
- DETACH `{fh:u32}`; DETACH_ACK `{}` — the tag confirms
- BYE `{reason:u32}` — `VB_BYE_SHUTDOWN` (0) / `VB_BYE_RESET` (1);
  unknown reasons are not errors (the close is identical), but they are
  reserved — emitters MUST use the named set
- BYE_ACK `{}`
- ERR `{code:u32, orig_class:u16, orig_op:u16, detail[≤VB_ERR_DETAIL_MAX]}` —
  the header `tag` echoes the offending frame's tag when one is
  attributable, else `VB_TAG_NONE`; `code` is the closed §6 space
- PING `{nonce:u64}`; PONG `{nonce:u64}` — PONG echoes the REQ tag and
  the nonce verbatim (mismatched echo is `VB_ERR_MALFORMED` at the
  requester)
- FUNC_REQ `{fh:u32, func_op:u32, args…}`; FUNC_RESP `{fh:u32,
  status:u32, body…}` — family-owned tails bounded only by
  `VB_MAX_PAYLOAD`

### 5.2 Tags (the request-id)

The `tag` field is the request-id: each direction owns an independent
space, and a request-class op carries a nonzero request-id unique among
that sender's in-flight requests;
the response echoes it. Rules: tag 0 on a request, a reused in-flight
tag, or a response whose tag matches nothing in flight all fail typed —
`VB_ERR_MALFORMED`, `VB_ERR_BAD_STATE`, `VB_ERR_REQ_UNKNOWN`
respectively. The outstanding-request window is bounded by
`VB_MAX_INFLIGHT` (64); a request arriving past the window is
`VB_ERR_INFLIGHT_FULL`, never a dropped frame.

## 6. ERR taxonomy

The `code` space is closed at v1 (`VB_ERR_COUNT` = 11; codes are
contiguous 1..=11 so a decoder can be total). Every refusal condition in
this document names exactly one code.

| code | name | Raised when |
|---|---|---|
| 1 | `VB_ERR_MALFORMED` | header/payload fails parse: bad `magic`, `len` below the op's minimum, `name_len`/`detail` past bounds, nonzero `reserved`, echoed nonce mismatch — any byte pattern that does not decode |
| 2 | `VB_ERR_UNSUPPORTED_VERSION` | HELLO windows admit no common version (`negotiate_version` = None) — ERR then close; unknown/higher versions are never silently absorbed |
| 3 | `VB_ERR_UNKNOWN_CLASS` | `class` outside {`VB_CLASS_CTL`, `VB_CLASS_FUNC`} for the negotiated version |
| 4 | `VB_ERR_UNKNOWN_OP` | `op` undefined for the (class, version) pair — includes reserved `func_class` EXPORT |
| 5 | `VB_ERR_BAD_STATE` | legal op, illegal session/attach state: pre-HELLO traffic, second HELLO, ops after BYE, FUNC_REQ before ATTACH_ACK, direction violation, in-flight tag reuse |
| 6 | `VB_ERR_OVERSIZE` | declared `len > VB_MAX_PAYLOAD` — ERR then close; the payload is never consumed as a frame (stream resync is undefined) |
| 7 | `VB_ERR_FUNCTION_UNKNOWN` | ATTACH to an unknown export-id; FUNC_REQ/DETACH naming an fh unknown or dead (detached or killed by epoch close) |
| 8 | `VB_ERR_FUNCTION_BUSY` | the function declines a new attachment |
| 9 | `VB_ERR_REQ_UNKNOWN` | response-class frame whose tag matches no in-flight request |
| 10 | `VB_ERR_INFLIGHT_FULL` | request arriving with `VB_MAX_INFLIGHT` already outstanding |
| 11 | `VB_ERR_FAULT` | internal peer fault surfaced as a typed error — the catch-all so nothing has to be silent; also the local-surface code for requests abandoned by epoch death |

Framing-level failures (bad magic, oversize) get one ERR on the wire
then the stream closes. Violations on response-class frames (ACK/RESP/
PONG/ERR) get at most one ERR, then close — ERRs never answer ERRs.

## 7. EN-03 obligations — both directions

EN-03 binds this wire in full — typed errors, no silent success,
no raw pointers — and binds it identically in both directions. Every
endpoint MUST, per inbound frame and before any payload byte is
consumed semantically:

1. Validate `magic` and `len` bounds (parse = `decode_header`, total).
2. Validate `class`/`op` membership at the negotiated version
   (`op_known`/`op_min_payload`, total over the u16² space).
3. Validate session-state legality (§3–§5) and direction.
4. Validate every payload field against its bound — `name_len ≤
   VB_NAME_MAX`, `detail ≤ VB_ERR_DETAIL_MAX`, `len` consistent with
   bytes received.

Every failure is the named ERR of §6 — never a panic, never a partial
apply, never a silent drop. **No silent success:** every request-class
op terminates in exactly one response; work abandoned by teardown is
surfaced as `VB_ERR_FAULT`. **No raw pointers:** the wire defines no
shared address space — fields are ids, offsets, lengths and scalar
values only; there is nothing a pointer could legitimately mean, so any
address-shaped field is a malformed encoding by construction.
**Bounded everything:** `VB_MAX_PAYLOAD`, `VB_NAME_MAX`,
`VB_ERR_DETAIL_MAX`, `VB_MAX_INFLIGHT`, the closed code spaces.

## 8. Versioning and freeze policy

Frozen at R0.12 on ratification; versioned from v1. The v1 tables above
(op space, ERR space, header layout, direction rules) are closed — an
additive change is a negotiated minor version inside this document's
successor, never an edit here (the roadmap's Phase-40 wire-freeze row
already names this protocol). Negotiation is the compatibility policy:
a peer offering only unknown versions is refused with
`VB_ERR_UNSUPPORTED_VERSION`, so a v2 can never be mistaken for a
working v1.

## 9. Open design sub-questions (architect)

| DQ | Question | Lane recommendation |
|---|---|---|
| DQ-VB-1 | Unified `VB_CLASS_FUNC` envelope routed by `fh` (adopted here) vs the roadmap sketch's per-family class allocation (`class` per blk/net family)? | FUNC envelope — one fh-routed dispatch path, family `func_op` spaces stay independent inside the payload; class values ≥2 stay reservable for a family that needs non-envelope traffic |
| DQ-VB-2 | Attachment cardinality: v1 permits parallel ATTACHments per export unless the function returns `VB_ERR_FUNCTION_BUSY`; alternative is the D3 single-opener discipline at wire level | Permit-but-refusable — mirrors the D3 outcome without forcing it on functions that can multiplex |
| DQ-VB-3 | PING/PONG in v1 — carried from the roadmap branch's P31-R7 sketch (its 31.4 K-exit needs a timed round trip); confirm v1 membership or defer the pair | Keep in v1 — the K-exit evidence line depends on it |
| DQ-VB-4 | `epoch` on the wire in HELLO_ACK (adopted — reconnect observability, honest epoch accounting) vs keeping the epoch counter `vmm`-local | Keep on the wire — a guest-visible epoch makes reconnect/re-export auditable from both ends |
| DQ-VB-5 | `reserved`/reason strictness: HELLO_ACK reserved-nonzero is `VB_ERR_MALFORMED` but unknown BYE reasons are tolerated-but-reserved — asymmetric on purpose (future fields need a hard fail; teardown reason never changes the teardown) | Ratify the asymmetry, or rule both strict |

## 10. Freeze execution record (Phase 40.2)

The R0.12 freeze declared above executed at Phase 40.2: VB1 is recorded
in `docs/ring0/ABI-FREEZE-1.0.md` §7 **frozen at v1, window [1,1]** —
the v1 tables (op space, ERR space, header layout, direction rules)
are the served set verbatim. Growth inside the pinned window rides
this document's minor-version negotiation (`VB_ERR_UNSUPPORTED_VERSION`
refusal); a new window or a reshape of the pinned set is a major ABI
amendment through the freeze's gate.
