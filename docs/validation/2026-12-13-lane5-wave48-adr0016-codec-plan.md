# ADR-0016 codec implementation plan (Lane 5, wave 48 prep)

Design only. No code in this change; nothing here lifts the ADR-0016
deferral by itself. This plan is written so that, once the wire
decision is taken, the codec can be implemented in small,
individually reviewable steps against surfaces that already exist
and are already pinned host-side.

Grounding: every wire fact below is taken from the frozen contract
constants and layout docs in `shared/src/vbridge_contract.rs`, the
pure decision core in `shared/src/vb_decide.rs`, and the pure length
validators in `shared/src/vb_frame_bounds.rs` as of `orch47/lane5`
tip `f0093a3b8` (wave 47 frozen: vb_decide 168 tests,
vb_frame_bounds 17, shared 224). Anything the contract does not
state is listed under "Decisions needed", not invented here.

## 0. Preconditions and non-goals

- ADR-0016 (Wave-2 ruling) defers the LDD guest daemon and the
  vbridge wire until the Native Alpha path boots. The codec is the
  first wire item; landing it requires that ruling to be revisited,
  not just this plan to be followed.
- The five deferred items are pinned by name in
  `kernel/tests/r01a-host/src/r_l5_bridge.rs`
  (`vb1_deferred_codec_inventory_is_pinned_by_name`): the header
  type, header encode, header decode, the closed op-table constant,
  and the header-typed frame validator. Landing any one must update
  that pin in the same change — by design, so drift fails loudly.
- Non-goals for the codec step: the vsock transport itself, the
  guest daemon, the `vmm` accepter session loop, and the PROC
  application family (`shared/src/ldd_app_contract.rs`, PROPOSED v2,
  not servable at v1). The codec is bytes ↔ typed values only.
- The frozen v1 contract is not edited by codec work. Version
  window stays `[1,1]`, `VB_FEATURES_V1 = 0`, ERR space stays the
  closed `1..=11`. Any change there is a contract revision.

## 1. Frozen wire facts the codec must honour

Binding (§2): AF_VSOCK-over-virtio-vsock, host (`vmm`, accepter
**A**) CID 2, guest (`vbridge`, connector **C**) CID 3, port 1024
(`VB_VSOCK_HOST_CID` / `VB_VSOCK_GUEST_CID` / `VB_VSOCK_PORT`).

Frame (§2): 16-byte little-endian header + `len` payload bytes.
`len` counts payload only. `VB_MAX_PAYLOAD = 64 * 1024`,
`VB_MAX_FRAME = VB_HDR_LEN + VB_MAX_PAYLOAD = 65552`. No stream
resync is defined: oversize is `VB_ERR_OVERSIZE` then close.

Header layout (`VB_HDR_LEN = 16`):

| Offset | Size | Field   | Notes                                        |
|--------|------|---------|----------------------------------------------|
| 0      | 4    | `magic` | `VB_MAGIC = u32::from_le_bytes(*b"VB1\0")`; mismatch is `VB_ERR_MALFORMED` then close |
| 4      | 4    | `len`   | payload byte count, `<= VB_MAX_PAYLOAD`      |
| 8      | 2    | `class` | `VB_CLASS_CTL = 0`, `VB_CLASS_FUNC = 1`      |
| 10     | 2    | `op`    | per-class op space; numerics overlap by design (`(FUNC,0x0001)` FUNC_REQ vs `(CTL,0x0001)` HELLO) |
| 12     | 4    | `tag`   | correlation tag; `VB_TAG_NONE = 0` reserved for unattributable ERR, request ops never carry it |

Classes and ops (§5): CTL `0x0001..=0x000D` closed block
(HELLO, HELLO_ACK, EXPORT, EXPORT_ACK, ATTACH, ATTACH_ACK, DETACH,
DETACH_ACK, BYE, BYE_ACK, ERR, PING, PONG); FUNC `0x0001..=0x0002`
(FUNC_REQ, FUNC_RESP). Function classes (§4): BLK = 1, NET = 2,
reserved allocations; payload specs are family-owned. BYE reasons
(§5.1): SHUTDOWN = 0, RESET = 1; unknown reasons are not errors.

Payload layouts (§5 docs on each op constant) and the fixed-prefix
minima already pinned in `vb_decide::op_min_payload`:

| Op | Dir | Payload | Min | Tail |
|----|-----|---------|-----|------|
| HELLO | C→A | `{version_min:u16, version_max:u16, features:u32}` | 8 | — |
| HELLO_ACK | A→C | `{version:u16, reserved:u16=0, features:u32, epoch:u32}` | 12 | — |
| EXPORT | C→A | `{func_class:u16, name_len:u16, name[name_len]}` | 4 (`VB_EXPORT_PREFIX_LEN`) | name, cap `VB_NAME_MAX = 32` |
| EXPORT_ACK | A→C | `{export_id:u32}` nonzero | 4 | — |
| ATTACH | A→C | `{export_id:u32}` | 4 | — |
| ATTACH_ACK | C→A | `{fh:u32}` nonzero | 4 | — |
| DETACH | either | `{fh:u32}` | 4 | — |
| DETACH_ACK | either | `{}` (tag confirms) | 0 | — |
| BYE | either | `{reason:u32}` | 4 | — |
| BYE_ACK | either | `{}` | 0 | — |
| ERR | either | `{code:u32, orig_class:u16, orig_op:u16, detail[..]}` | 8 (`VB_ERR_PREFIX_LEN`) | detail, cap `VB_ERR_DETAIL_MAX = 256` |
| PING | either | `{nonce:u64}` | 8 | — |
| PONG | either | `{nonce:u64}` echoes PING tag + nonce | 8 | — |
| FUNC_REQ | A→C | `{fh:u32, func_op:u32, args…}` opaque | 8 | args (opaque) |
| FUNC_RESP | C→A | `{fh:u32, status:u32, body…}` status mandatory | 8 | body (opaque) |

ERR taxonomy (§6), closed `1..=VB_ERR_COUNT (11)`: MALFORMED 1,
UNSUPPORTED_VERSION 2, UNKNOWN_CLASS 3, UNKNOWN_OP 4, BAD_STATE 5,
OVERSIZE 6, FUNCTION_UNKNOWN 7, FUNCTION_BUSY 8, REQ_UNKNOWN 9,
INFLIGHT_FULL 10, FAULT 11. MALFORMED explicitly covers bad magic,
`len` below the op minimum, field past its bound, nonzero
reserved, and bad echo. BAD_STATE explicitly covers pre-HELLO
traffic, second HELLO, post-BYE ops, FUNC_REQ before ATTACH_ACK,
direction violation, and tag reuse. ERR header tag echoes the
offending frame's tag or `VB_TAG_NONE`.

Inflight ceiling (§2): `VB_MAX_INFLIGHT = 64` outstanding
request-tags per sender; past it `VB_ERR_INFLIGHT_FULL`, never a
drop. Note the decision core's own FUNC table cap is stricter
(`VB_FUNC_OUTSTANDING_CAP = 8`); see Decisions.

## 2. Where the codec lives

- New module `shared/src/vb_codec.rs`, registered in
  `shared/src/lib.rs` beside `vb_decide` / `vb_frame_bounds` /
  `vbridge_contract`. Same rules as its siblings: `no_std`-clean,
  dependency-free, allocation-free, total over its input space,
  consumes contract constants, never magic numbers.
- It must not duplicate decisions that already exist. Constants
  stay in `vbridge_contract`; op-space and session/dispatch
  decisions stay in `vb_decide`; length validation stays in
  `vb_frame_bounds`. The codec owns only: header encode/decode,
  payload field encode/decode, the closed op table if one is
  wanted, and the header-typed frame validator as a thin composition
  over `check_op_frame_lengths`.
- Naming: the deferred pin already reserves the expected shapes
  (header type, `encode_header`, `decode_header`, op-table
  constant, `validate_frame`). Use those names so the pin update is
  a removal, not a rename hunt. Exact signatures are an
  implementation choice; the plan-level shape is:

  - header value type: `{ len: u32, class: u16, op: u16, tag: u32 }`
    (magic is a constant, not a field a caller can vary);
  - decode: `&[u8]` of at least `VB_HDR_LEN` → header or typed
    refusal; never reads past the slice, never allocates;
  - encode: header + payload slice → caller-provided `&mut [u8]`
    (sized by `VB_MAX_FRAME` at most), returning bytes written or
    typed refusal; encode must refuse to emit anything the decoder
    would refuse (oversize, unknown class/op, reserved tag on a
    request op) so both ends share one truth, mirroring the
    `ldd_app_contract` both-ends principle;
  - payload codecs per op: typed structs/enums mirroring the §5
    layouts, with variable tails as borrowed slices
    (`name: &[u8]`, `detail: &[u8]`, FUNC `args`/`body: &[u8]`
    opaque). No `String`, no owned buffers in `shared`.
- The codec does not own a stream buffer. Framing over a byte
  stream (partial header, partial payload, EOF mid-frame) belongs
  to the transport/session layer that owns the socket; the codec
  exposes "need N more bytes" vs "refused" distinctly so that
  layer never guesses. Buffer sizing there is bounded by
  `VB_MAX_FRAME`; a declared `len > VB_MAX_PAYLOAD` must be refused
  from the header alone, before buffering the payload.

## 3. Decode pipeline (call order)

For each complete frame (header + `len` payload bytes present):

1. **Header decode.** Fewer than `VB_HDR_LEN` bytes available is
   "incomplete", not a refusal. Magic mismatch →
   `VB_ERR_MALFORMED`, then close (contract-explicit). Extract
   `len`, `class`, `op`, `tag` as little-endian.
2. **Declared-length gate before payload trust.** If the stream
   layer has only the header so far, `len > VB_MAX_PAYLOAD` is
   already decidable — but note the pinned precedence in
   `check_op_frame_lengths`: op-space refusal (unknown class/op,
   below-minimum) is reported before oversize. The codec must not
   silently reorder this; if early oversize-close is wanted before
   op-space checks, that is a contract revision (recorded in both
   module headers in wave 47), to be decided explicitly.
3. **Read the declared tail length** from the payload prefix where
   the layout has one: EXPORT `name_len` (u16 at payload offset 2),
   ERR detail length is `payload_len - VB_ERR_PREFIX_LEN` (no
   declared field), FUNC args/body length is
   `payload_len - 8` (opaque). Fixed-layout ops pass `tail_len = 0`.
   Reading `name_len` requires the 4-byte prefix to be present;
   a shorter EXPORT payload is refused by the composed validator
   as below-minimum, so the codec must order prefix reads after,
   or guard them by, the minimum check — never slice first.
4. **One composed length validation.** Call
   `vb_frame_bounds::check_op_frame_lengths(class, op, payload_len,
   tail_len)` exactly once, before dispatch. Do not re-compose the
   individual checks at the call site. Precedence (pinned):
   §5 op-space → §2 oversize → EXPORT/ERR tail cap → cross-field
   fit (`prefix + tail_len <= payload_len`, trailing slack
   allowed).
5. **Map refusal to §6** through `vb_frame_len_err_code` (which
   composes `vb_op_error_code` / `vb_bound_err_code`). Answer ERR
   with `orig_class`/`orig_op` from the offending header and header
   tag echoing the offending tag (or `VB_TAG_NONE` when the frame
   cannot be attributed, e.g. bad magic). Close after ERR where
   the contract says so: bad magic, oversize, unsupported version.
   Whether other MALFORMED/BAD_STATE refusals close is a decision
   (see §7); the codec returns the code plus a close/no-close
   disposition so the session layer does not re-derive it.
6. **Payload field decode** (only after lengths validate):
   fixed fields per §5 layout, reserved-field check
   (HELLO_ACK `reserved == 0`; nonzero is MALFORMED), nonzero
   checks (`export_id`, `fh`), echo checks where the codec can see
   both sides (PONG nonce vs outstanding PING is session state,
   not codec). Exact-length vs slack for fixed-layout ops is a
   decision (§7): the composed validator deliberately allows
   payloads above the minimum.
7. **Hand a typed op to the session layer** (§5 below). The codec
   never mutates session state itself.

Encode pipeline is the mirror: typed op → length validation via
the same composed entry (with the tail length the encoder is about
to declare) → header encode (magic written from `VB_MAGIC`) →
payload encode. An encode refusal is a local programming error
surface, never a wire ERR.

## 4. §6 mapping summary (already implemented, do not re-derive)

- Length/op-space refusals: `vb_frame_len_err_code` —
  UnknownClass → 3, UnknownOp → 4, PayloadBelowMin → 1,
  PayloadOversize/FrameOversize → 6 (then close),
  NameOversize/ErrDetailOversize/TailExceedsPayload → 1,
  InflightFull → 10.
- Version refusal: `vb_version_error_code` → 2 for every
  `VbVersionError` variant (ERR then close).
- Routing refusal: `vb_route_error_code` — UnknownClass → 3,
  UnknownFamily/FamilyNotInClass → 4 (a reserved `func_class`
  EXPORT is UNKNOWN_OP, not FUNCTION_UNKNOWN/BAD_STATE).
- Dispatch/session refusals already carry their code in
  `VbDispatchError` / `VbSessionEvent` (BAD_STATE 5,
  REQ_UNKNOWN 9, INFLIGHT_FULL 10, duplicate/invalid request id);
  the codec/session layer forwards `code`, never recomputes it.
- All mapping functions are exhaustive without wildcard arms: a
  new refusal variant fails compilation until its §6 code is
  decided. Keep that property in codec error types.

## 5. Session integration points

Existing pure surface the codec feeds:

- HELLO: decoded HELLO payload → `VbHello { peer_min, peer_max,
  offered_features }` → `VbSession::on_hello`. `HelloAccepted`
  carries the negotiated version/features; the session layer then
  encodes HELLO_ACK (A side) — but `epoch` has no source in the
  decision core (decision, §7). `HelloRefused` → ERR code 2 + close.
  A second HELLO in Ready, or HELLO after BYE/Closed, is refused
  by the session/dispatch layer as BAD_STATE/terminal; the codec
  must route HELLO frames to `on_hello` in every state, never to
  `dispatch` (HELLO is absent from `VbDispatchOp` by construction).
- Non-HELLO pre-HELLO: `VbSession::on_non_hello` /
  `dispatch` in `AwaitingHello` refuse BAD_STATE. The codec still
  length-validates first (pipeline order above), so a malformed
  pre-HELLO frame reports its length refusal, not BAD_STATE —
  confirm this ordering is intended (decision, §7).
- Ready ops: decoded frame → `VbDispatchOp`. Mapping is mostly
  kind-only today: `Ping { tag, nonce }`, `Pong { tag, nonce }`,
  `FuncReq { request_id: tag }`, `FuncResp { request_id: tag }`
  carry values; Export/ExportAck/Attach/AttachAck/Detach/
  DetachAck/Bye/ByeAck/Err/HelloAck carry none at skeleton level.
  The codec therefore decodes and retains the payload fields
  (`func_class`, `name`, `export_id`, `fh`, `reason`, ERR
  `code`/`orig_*`/`detail`, FUNC `fh`/`func_op`/`status`/opaque
  tail) for the session/transport layer even though `dispatch`
  does not consume them yet. Widening `VbDispatchOp` to carry
  values is a separate, later decision; do not widen it as a side
  effect of codec work.
- Direction: contract layouts state a direction per op, and §6
  BAD_STATE includes direction violation, but `dispatch`
  deliberately does not enforce direction ("direction is not
  enforced" at skeleton level). The codec/session layer is where
  direction becomes knowable (which side of the vsock we are).
  Decide whether direction checks live in the codec (needs a
  role parameter) or the session layer (decision, §7); either way
  refusal is BAD_STATE and must not mutate session state.
- BYE/BYE_ACK: `dispatch` moves Ready → AwaitingByeAck on BYE and
  only BYE_ACK closes terminally; BYE reason is decoded by the
  codec, unknown reasons are not errors
  (`bye_reason_known` is recognition only). Who sends BYE_ACK and
  when the socket closes after it is session-layer behaviour.
- ERR frames inbound: decoded and surfaced; `dispatch` accepts
  `Err` kind in Ready. An inbound ERR must never be answered with
  another ERR (loop prevention) — state this in the session layer
  even though the codec cannot enforce it alone.
- Tags: request ops never carry `VB_TAG_NONE`; dispatch refuses
  the reserved id for Ping/FuncReq (`InvalidRequestId`). Tag
  allocation, reuse windows, and which ops are "requests" for the
  `VB_MAX_INFLIGHT = 64` ceiling vs the core's FUNC cap of 8 are
  session-layer decisions (§7). Tag identity in the core is per
  pair kind (same tag may be outstanding as Ping and FuncReq);
  on the wire both share the header tag space — confirm that is
  intended before allocating from one counter.
- Export/attach values: the core mints a skeleton-local
  `export_id` (u64, from 1, stable per Ready epoch); the wire
  `export_id`/`fh` are u32 epoch-scoped values minted by A/C
  respectively. Reconciling skeleton mint vs wire values (who is
  authoritative, truncation, fh table) is session-layer work the
  codec must not pre-decide.

## 6. Test strategy

- Golden vectors: one canonical encoded frame per op (15 ops),
  byte-exact, derived from the §5 layouts; decode(encode(x)) == x
  and encode(decode(bytes)) == bytes for every vector. Vectors are
  the contract made executable — review them as contract, not as
  snapshots.
- Boundary matrix per op: payload at min−1 / min / min+slack,
  tail at cap / cap+1, `len` at `VB_MAX_PAYLOAD` / +1, name_len
  declared larger than payload (cross-field), each asserting the
  exact §6 code via the existing mapping functions.
- Malformed matrix: bad magic, truncated header (incomplete, not
  refused), truncated payload, unknown class, CTL numeric under
  FUNC and vice versa, nonzero reserved, zero export_id/fh,
  reserved tag on request ops, ERR detail over cap.
- Precedence pins: combined violations (oversize + unknown op,
  over-cap + not-fitting tail) assert the pinned first-refusal
  order end-to-end through the codec, not only in
  `vb_frame_bounds`.
- Session composition: scripted frame sequences through
  codec + `VbSession`/`dispatch` — HELLO accept/refuse, pre-HELLO
  refusal, export→attach→FUNC round trip, BYE/BYE_ACK close,
  late FuncResp after detach/BYE — asserting wire ERR codes and
  zero state mutation on refusals (snapshot style, as wave 20/47
  pins already do for dispatch).
- Host mounting: codec tests live in-module under `#[cfg(test)]`
  like siblings, and the module is mounted host-side through
  `r01a-host` the same way `vb_decide`/`vb_frame_bounds` are
  (`#[path]` includes in `kernel/tests/r01a-host/src/lib.rs`), so
  census deltas are visible. Update the deferred-inventory pin and
  any census pins in the same change as each landing step.
- Fuzz-shaped totality check: decode over arbitrary byte strings
  (deterministic PRNG in-test, no new dependencies) must never
  panic and must refuse or accept with a typed outcome; encode
  must never emit a frame decode refuses.
- No runtime claim: codec tests are host-TESTED. BOOTED /
  INTERACTIVELY VALIDATED require the guest path and are out of
  scope until ADR-0016's precondition (Native Alpha boot) holds.

## 7. Decisions needed before or during implementation

Contract does not state these; each needs an explicit ruling, not
a silent codec choice:

1. Payload field endianness. Header is LE; payload layouts give
   types but no byte order. Presumably LE throughout — confirm.
2. Exact length vs slack for fixed-layout ops (HELLO 8,
   HELLO_ACK 12, EXPORT_ACK/ATTACH/ATTACH_ACK/DETACH/BYE 4,
   DETACH_ACK/BYE_ACK 0, PING/PONG 8). The composed validator
   allows above-minimum payloads; is trailing slack on a fixed
   layout MALFORMED, ignored, or reserved for extension?
3. Reserved fields beyond HELLO_ACK `reserved`: are there others,
   and is nonzero always MALFORMED (per §6 wording) even where a
   future version might allocate the field?
4. Close disposition per refusal: contract states close for bad
   magic, oversize, unsupported version. Do other MALFORMED or
   BAD_STATE refusals close, or does the session continue? Is an
   ERR always sent before close, and what if the frame is too
   malformed to attribute (tag `VB_TAG_NONE`, orig_class/op
   values)?
5. Validation-vs-state ordering: length validation before session
   state checks (pipeline §3) means malformed pre-HELLO traffic
   reports MALFORMED/UNKNOWN_* rather than BAD_STATE. Confirm.
6. Direction enforcement: codec (role parameter) or session
   layer; and how "either direction" ops interact with the
   A/C roles in practice (who may PING, who may BYE first).
7. Tag allocation: counter ownership per side, starting value,
   reuse after completion, whether Ping and FuncReq share one
   tag space on the wire, and which ops count against
   `VB_MAX_INFLIGHT = 64` given the core FUNC cap is 8 — is the
   sender ceiling 64 with receiver refusal at 8 acceptable, or
   must they converge?
8. Epoch source for HELLO_ACK, and export_id/fh minting authority
   vs the core's skeleton-local mint; fh table ownership and
   lifetime across detach/BYE.
9. EXPORT name semantics: charset/encoding, empty name, duplicate
   export of same name/func_class, name matching for ATTACH
   (by export_id only, per layout — confirm).
10. ERR detail content policy: free-form bytes, UTF-8, or empty
    always at v1; and whether inbound ERR detail is surfaced,
    logged, or dropped.
11. FUNC envelope checks at codec level: fh nonzero is stated;
    is an unknown/dead fh FUNCTION_UNKNOWN at codec, dispatch, or
    family layer? `func_op`/`status` are family-owned — codec
    passes through, confirm no v1 validation.
12. Stream behaviour: EOF mid-header/mid-payload disposition,
    half-close, write-side backpressure, and maximum buffered
    bytes before refusal (bounded by `VB_MAX_FRAME` if the
    header-first oversize refusal is adopted).
13. Timeouts: dispatch defines none (outstanding FuncReq never
    expires in the core). Any wire/session timeout is new
    behaviour needing its own ruling; epoch-abandoned
    `VB_ERR_FAULT` is a local-surface code, not a wire refusal.
14. Op table: land the closed op-table constant as data, or keep
    membership as the existing `op_known`/`op_min_payload` match
    functions? The deferred pin names a table; the pure validators
    may have made it unnecessary.

## 8. Staged implementation order (each step independently green)

1. Header type + encode/decode + golden header vectors; update
   deferred pin for those two/three items only.
2. Header-typed frame validator composing
   `check_op_frame_lengths` + §6 mapping + close disposition;
   precedence pins end-to-end.
3. Payload codecs for fixed-layout ops (HELLO/HELLO_ACK first —
   they unblock session composition tests), then EXPORT/ERR
   tails, then FUNC envelope pass-through.
4. Session composition tests (codec + `VbSession`/`dispatch`)
   with scripted sequences; direction checks wherever §7.6
   places them.
5. Stream framing adapter in the transport layer (partial reads,
   header-first oversize refusal, EOF disposition) — separate
   lane/decision from the codec proper.
6. Only then: guest daemon / accepter wiring under a revisited
   ADR-0016, with BOOTED evidence judged by anchored serial
   markers, never by compilation or host tests.

## 9. Risks

- Precedence lock-in: op-space-before-oversize is already pinned;
  a codec that buffers payload before validating can be forced to
  hold `VB_MAX_FRAME` per connection by a hostile header. Mitigate
  by header-first refusal within the pinned order, or explicitly
  revise the contract.
- Skeleton/wire value drift: export_id (u64 skeleton vs u32 wire),
  fh absence in the core, epoch absence. Codec work that quietly
  picks values will bake in semantics the session layer then
  cannot change.
- Direction and role confusion: both ends share the codec; a
  direction check placed in the codec without a role parameter
  will refuse legitimate either-direction ops or accept
  violations.
- Census/pin churn: every landing step moves r01a totals and the
  deferred-inventory pin; batching steps makes review harder.
  Keep steps small and flips exact, as in wave 47.
- Hostile-input surface: the guest is hostile in both directions
  (per `ldd_app_contract` §7 note). Decode must be total,
  allocation-free, and panic-free on arbitrary bytes; length
  fields must never size an allocation before validation.
- False confidence: a green codec is host-TESTED only. Nothing in
  this plan makes Linux boot, a guest daemon run, or an
  application execute; those remain ADR-0016-gated runtime legs.

## 10. Decision resolution pass (wave48 prep 2, evidence only)

Each §7 decision checked against the contract
(`shared/src/vbridge_contract.rs`), the session core
(`shared/src/vb_decide.rs`), the length validators
(`shared/src/vb_frame_bounds.rs`) and repo precedents
(`shared/src/ldd_app_contract.rs`, VFS wire codec). No code
changed; citations are file + symbol/line region at lane tip
`a4db713b8`.

**Count: 7 RESOLVED-BY-EVIDENCE, 7 STILL-OPEN** (several of the
open ones have resolved sub-parts, noted per item).

### Resolved

1. **Payload endianness — RESOLVED: little-endian throughout.**
   Header is explicitly "16-byte LE header"
   (`vbridge_contract.rs` §2), `VB_MAGIC` is
   `u32::from_le_bytes(*b"VB1\0")`, and every payload codec in
   the repo is LE: `ldd_app_contract.rs` (`r16`/`r32`,
   `to_le_bytes` throughout) and the VFS wire codec
   (`crates/veridian-vfs-core/src/wire_codec.rs`). The only
   big-endian code in tree is DTB parsing
   (`kernel/src/platform/adapters/dtb*.rs`), an external spec.
   No payload field needs a byte-order ruling.
2. **Exact length vs slack — RESOLVED: exact consumption at
   the codec; slack is MALFORMED.** The family codec precedent
   is explicit: `decode_exec_req` in `ldd_app_contract.rs`
   requires the payload "consumed **exactly** — trailing bytes
   are `LDA_ST_MALFORMED`, never ignored (the §4 `EXPORT`
   exact-consumption rule, applied here)", and fixed layouts
   there decode with `p.len() != N` refusals (EXEC resp 8,
   STATUS req 4, STATUS resp 12). The wave-47 length
   validator allowing trailing slack is a lengths-only
   pre-check, not acceptance: the contract header itself
   reserves "exact fixed-layout lengths, reserved fields and
   echo checks" as codec work. So fixed-layout ops require
   exactly their layout size, EXPORT/ERR require
   `prefix + tail == payload_len`, and the validator's slack
   window must not be read as wire legality.
3. **Reserved fields — RESOLVED: nonzero is MALFORMED; only
   one exists.** §6 defines `VB_ERR_MALFORMED` to include
   "nonzero reserved", and the sole reserved field in the
   §5 layouts is HELLO_ACK `reserved:u16=0`. Repo precedent
   agrees: VFS `InvalidReservedField` ("reserved field is
   non-zero", `crates/veridian-vfs-core/src/error.rs`) with
   validate-rejects-nonzero pins in `ipc.rs`. Unknown HELLO
   feature bits are a different mechanism — masked, never
   granted (`VB_FEATURES_V1`) — not a reserved-field case.
   Allocating the HELLO_ACK field later is a version-window
   revision, not a v1 tolerance.
5. **Validation-vs-state ordering — RESOLVED: length/op-space
   validation first.** The composed precedence (§5 op-space →
   §2 oversize → tail cap → fit) is pinned in
   `vb_frame_bounds.rs` and documented in the contract header
   as first-refusal-wins, with reversing it named a contract
   revision. Dispatch state checks (`AwaitingHello` →
   `BadState`) only see frames that already passed length
   validation, so malformed pre-HELLO traffic reports
   MALFORMED/UNKNOWN_* by construction. This is existing
   pinned behaviour, not a new choice.
11. **FUNC envelope checks — RESOLVED: codec checks shape,
    session/family judges values.** `fh` nonzero is stated in
    the ATTACH_ACK layout (codec-level, like the nonzero
    `export_id` in EXPORT_ACK). Dead-`fh`
    `VB_ERR_FUNCTION_UNKNOWN` is explicitly a value judgement
    the skeleton cannot make ("a value judgement needing the
    handle this skeleton does not hold", detach note in
    `vb_decide.rs`; handle values deferred with the
    transport), so it belongs to the session/family layer
    that owns the fh table, never the pure codec. `func_op`/
    `status`/`args`/`body` are contract-stated family-owned
    and opaque — codec pass-through, no v1 validation.
13. **Timeouts — RESOLVED: none at v1.** Dispatch defines no
    timeout or abandonment; an outstanding FuncReq never
    expires across unrelated ops (module header and
    `func_request_never_expires_across_unrelated_ops` pin,
    wave 47), forgotten only at epoch end
    (detach/BYE/close). `VB_ERR_FAULT` epoch-abandoned is a
    local-surface code. Any wire/session timeout would be new
    behaviour requiring its own ruling; the codec must not
    invent one.
14. **Op table — RESOLVED: keep the match validators, no
    table constant.** Membership and minima already exist as
    total `const fn`s (`class_known`/`op_known`/
    `op_min_payload`/`check_op_payload` in `vb_decide.rs`,
    exhaustively pinned), and the composed validator builds
    on them. A closed op-table constant would duplicate that
    truth and invite drift; the deferred-inventory pin naming
    a table should be updated to name the validators when the
    codec lands, in the same change.

### Still open (with resolved sub-parts and recommendations)

4. **Close disposition — PARTIALLY RESOLVED.** Resolved:
   close is stated only for bad magic, oversize and
   unsupported version, each "ERR then close"
   (`vbridge_contract.rs` VB_MAGIC, VB_MAX_PAYLOAD,
   VB_ERR_UNSUPPORTED_VERSION); dispatch refusals in `Ready`
   leave state unchanged and the session continues (pinned
   refusal table in `vb_decide.rs`), and a refused second
   HELLO cannot renegotiate or close a Ready session. Open:
   whether codec-level MALFORMED (exact-length, reserved,
   echo) closes or continues, and the `orig_class`/`orig_op`
   values in an ERR for an unattributable frame (tag is
   resolved: `VB_TAG_NONE`). Recommendation: MALFORMED
   continues with ERR (only the three stated closes close —
   no resync exists, but frame boundaries survive a
   well-framed bad payload); unattributable ERR carries
   `orig_class`/`orig_op` as received, zero if unparseable.
6. **Direction enforcement — OPEN.** Resolved: per-op
   directions are contract-stated (§5 C→A/A→C/either) and
   direction violation is a `VB_ERR_BAD_STATE` case (§6);
   either-direction ops (DETACH/BYE/PING/PONG/ERR and acks)
   may be initiated by both roles. Open: enforcement home.
   The skeleton explicitly does not enforce direction
   ("direction is not enforced", deferred with the
   transport). Recommendation: session/transport layer with
   an explicit role parameter, not the pure codec — the
   codec stays role-agnostic and total, mirroring how handle
   values are deferred.
7. **Tag allocation — PARTIALLY RESOLVED.** Resolved: tag 0
   is reserved (`VB_TAG_NONE`, request ops never carry it);
   duplicate outstanding tag refuses (tag-reuse
   `VB_ERR_BAD_STATE`); Ping and FuncReq tag identity is
   per-pair, same tag completes independently (wave-47 pin);
   sender ceiling `VB_MAX_INFLIGHT = 64` vs receiver FUNC
   cap `VB_FUNC_OUTSTANDING_CAP = 8` is documented in
   `vb_decide.rs` as deliberately stricter receiver-side,
   refusal typed `VB_ERR_INFLIGHT_FULL` without eviction.
   Open: counter ownership/starting value and reuse policy
   after completion. Recommendation: per-sender monotonic
   counter starting at 1, wrap skipping 0 and outstanding
   tags; reuse after completion allowed (only outstanding
   duplicates refuse, as pinned). Whether 64/8 converge is a
   contract question — current evidence says the asymmetry
   is intentional and safe (typed refusal, never a drop).
8. **Epoch and minting authority — PARTIALLY RESOLVED.**
   Resolved: epoch is A's (HELLO_ACK A→C carries "A's session
   epoch"); `export_id` is minted by A at EXPORT_ACK,
   epoch-scoped, nonzero; `fh` is minted by C in ATTACH_ACK,
   epoch-scoped, nonzero; skeleton export counter starts at
   1, stable per epoch, re-armed on fresh session (wave-16
   pins) — but explicitly skeleton-local `u64`, not the
   wire `u32`. Open: epoch value source (per-boot counter,
   random, persistent), fh table ownership/lifetime across
   detach/BYE, and reconciling skeleton mint with wire mint
   so exactly one authority mints. Recommendation: epoch =
   A-side monotonic session counter (never reused within a
   boot; persistence is a separate ruling), fh table owned
   by C's session layer, cleared at epoch end like the
   correlation tables.
9. **EXPORT name semantics — PARTIALLY RESOLVED.** Resolved:
   ATTACH names `export_id` only (layout), never the name;
   empty name is syntactically admissible (validator pins
   zero-name exact fit; `name_len` cap 32 is the only stated
   bound); a second EXPORT announcement is accepted in
   Ready ("a second announcement names a second function",
   wave-13 note) though the skeleton holds one export_id.
   Open: charset/encoding, NUL bytes, duplicate name +
   func_class semantics at the registry layer.
   Recommendation: treat name as opaque bytes at codec
   level (length only), reject embedded NUL at session
   layer following `ldd_app_contract` path/arg precedent
   (NUL-bearing → malformed), duplicate handling decided by
   the registry owner, not the codec.
10. **ERR detail policy — OPEN.** Resolved: detail is
    optional, capped at `VB_ERR_DETAIL_MAX = 256`, tail-fit
    validated; inbound ERR is a dispatchable op in Ready and
    refused BadState pre-HELLO like everything else. Open:
    content policy and inbound surfacing. Recommendation:
    send empty detail always at v1 (no information leak to a
    hostile peer, per the `ldd_app_contract` hostile-guest
    note); inbound detail dropped after length validation,
    code + orig_class/op surfaced/logged — never parsed as
    UTF-8, never echoed.
12. **Stream behaviour — PARTIALLY RESOLVED.** Resolved: no
    stream resync is defined; oversize declared `len` is
    ERR-then-close from the header alone, bounding buffered
    bytes by `VB_MAX_FRAME` if header-first refusal is
    adopted; bad magic closes. Open: EOF mid-header/
    mid-payload, half-close, write backpressure.
    Recommendation: EOF at a frame boundary is orderly close
    (equivalent to BYE without confirm); EOF mid-frame is
    abrupt close with no ERR (peer is gone; nothing to
    attribute), outstanding requests surface as
    epoch-abandoned `VB_ERR_FAULT` locally; half-close
    treated as EOF; backpressure is transport-owned, codec
    remains allocation-free and stateless per frame.
