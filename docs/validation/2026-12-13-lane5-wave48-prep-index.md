# Lane 5 (Bridge) wave48 prep — freeze index and architect decisions

Freeze point: `orch47/lane5` at `5dd6e1757`, on top of the wave47
freeze `f0093a3b8`; this index itself landed at `f22483061`.
Doc-only; no code changed in any prep task.
Status honest: host-TESTED at most, nothing BOOTED, no Linux app
executed, codec still deferred under ADR-0016 (precondition in the
plan §0: deferral stands until Native Alpha boots). This index is
the single entry point for the architect; detail lives in the docs
below, which remain the evidence.

**Architect ruling recorded (2026-12-13):** the architect accepted
the lane recommendations for D4, D6–D10 and D12, plus the
ERR-correlation smaller item. Section 3 records each decision as
ruled, not merely recommended. **Stage 1 of plan §8 (header type +
golden header vectors) is UNBLOCKED** as a design matter — no open
decision gates it; the ADR-0016 boot precondition in plan §0 still
governs when codec code may land.

## 1. Prep document index

Wave47 closing docs (context the prep builds on):

| Doc | Commit | Contents |
|---|---|---|
| `2026-12-13-lane5-wave47-census-audit.md` | `68a5a3a58`, updated through `c082dafec` | Integrator flip list: vb_decide pins 155→168 (3 sites) + derivations `168 - 44 == 124` (2 sites); vb_frame_bounds 17 and shared 224 have no census pins; r01a delta from Lane 5 is +24 |
| `2026-12-13-lane5-wave47-summary.md` | `f0093a3b8` | Wave47 freeze: 13 commits classified (5 production-additive, 5 test-only, 3 doc-only), final census vb_decide 168 / vb_frame_bounds 17 / shared 224, deferred codec registered |

Wave48 prep docs (this freeze):

| Doc | Commits | Contents |
|---|---|---|
| `2026-12-13-lane5-wave48-adr0016-codec-plan.md` (615 lines) | `a4db713b8` (plan), `c9c77444f` (§10 decision-resolution pass) | §0 preconditions/non-goals; §1 frozen wire facts (vsock CID 2/3 port 1024, 16-byte LE header, `VB_MAX_PAYLOAD` 64 KiB / `VB_MAX_FRAME` 65552, 15 ops, closed §6 ERR space 1..=11); §2 codec home (`shared/src/vb_codec.rs`, `no_std`, allocation-free, total); §3 decode pipeline/call order composing `check_op_frame_lengths`; §4 §6 mappings already implemented; §5 session integration points; §6 test strategy; §7 the 14 decisions; §8 staged order (header → validator → fixed payloads HELLO-first → tails/FUNC → session composition → stream adapter → guest wiring last); §9 risks; §10 resolution pass: 7 of 14 decisions resolved by repo evidence, 7 then open with recommendations (since ruled by the architect — §3 below) |
| `2026-12-13-lane5-wave48-hello-golden-vectors.md` (818 lines) | `e2841e6ba` (prep 3), `db411ecb4` (prep 4), `f51ea400d` (prep 5), `5dd6e1757` (prep 6) | Byte-exact vectors, hand-checked and recomputed with independent `struct.pack`; ready-to-paste Rust constants throughout. Prep 3: HELLO/HELLO_ACK accept A1–A4 + refusals R1–R12 with refusing layer and §6 code. Prep 4: EXPORT/ERR/FUNC_REQ accept + refusals incl. tail-fit, cap-beats-fit precedence, payload-ceiling construction. Prep 5: scripted session S1–S10 (226 bytes, HELLO→BYE_ACK) with per-step transitions + negative permutations N1–N7. Prep 6: second script T1–T21 (470 bytes, DETACH/PING/PONG/ERR, ERR no-consume pinned) + negatives M1–M10 + byte refusals MR1–MR4 |

Reading order for the architect: this index → plan §7+§10
(decisions) → plan §8 (staged order) → vectors as needed when
each stage lands. The vectors deliberately pin codes and bytes;
the dispositions they left open are now ruled in §3 below.

## 2. Resolved by evidence (no ruling needed)

From plan §10, each with file/symbol citations there:

1. **Payload endianness: LE throughout** (header LE, `VB_MAGIC`
   via `from_le_bytes`, LDD and VFS codecs all LE; BE only in
   external-spec DTB).
2. **Exact consumption at the codec; trailing slack is
   MALFORMED** (`decode_exec_req` precedent; the wave47
   validator's slack window is a lengths pre-check, not wire
   legality). EXPORT/ERR require `prefix + tail == payload_len`.
3. **Nonzero reserved is MALFORMED; only one reserved field
   exists** (HELLO_ACK `reserved:u16`). Unknown HELLO feature
   bits are masked, a distinct mechanism.
5. **Validation before state**: composed precedence (§5 op-space
   → §2 oversize → tail cap → cross-field fit) is pinned;
   reversing it is a contract revision.
11. **FUNC envelope: codec checks shape** (`fh`/`export_id`
    nonzero), **session/family judges values** (dead-fh
    `FUNCTION_UNKNOWN`, `func_op`/`status` opaque pass-through).
13. **No timeout at v1**; abandonment is epoch-end only,
    `VB_ERR_FAULT` is a local-surface code.
14. **No op-table constant**; keep `op_known`/`op_min_payload`
    match validators as the single truth; update the
    deferred-inventory pin wording in the same change that lands
    the codec.

## 3. Architect decisions (consolidated, ruled 2026-12-13)

Seven of the plan's fourteen were open at freeze, plus smaller
items surfaced by the vector work. **The architect accepted the
lane recommendation in every case below** (D4, D6–D10, D12 and the
ERR-correlation item); each entry now records the ruling, with the
original recommendation text retained as its rationale. "Blocks"
names the earliest implementation stage (plan §8) that needed the
ruling — with all rulings recorded, no stage is decision-blocked;
stage 1 is unblocked (ADR-0016 boot precondition aside, plan §0).

### D4. Close disposition per refusal — DECIDED (was: blocks stage 2)

Resolved sub-parts: close is contract-stated only for bad magic,
oversize, unsupported version (each ERR-then-close); `Ready`
dispatch refusals continue the session; refused second HELLO
cannot renegotiate or close. Open: whether codec-level MALFORMED
(exact-length, reserved, echo) closes or continues, and
`orig_class`/`orig_op` in an ERR for an unattributable frame
(tag is resolved: `VB_TAG_NONE`).
**Decision:** MALFORMED continues with ERR — only the three
contractual closes (bad magic, oversize, unsupported version)
close the session. Rationale as recommended: frame boundaries
survive a well-framed bad payload, and there is no resync to
protect. Unattributable ERR carries `orig_class`/`orig_op` as
received, zero if unparseable. Vectors R3–R8/R11/R12, ER/XR/FR
refusals and MR1–MR4 pinned the code only; their disposition is
now: ERR reply, session continues.

### D6. Direction enforcement home — DECIDED (was: blocks stage 4)

Resolved: per-op directions are contract-stated, violation is
`VB_ERR_BAD_STATE`, either-direction ops may be initiated by
both roles, skeleton does not enforce. Open: codec (role
parameter) vs session/transport.
**Decision:** direction is enforced in the session/transport
layer with an explicit role; the codec stays role-agnostic and
total, mirroring deferred handle values. Both session scripts are
direction-legal under this placement.

### D7. Tag allocation — DECIDED (was: blocks stage 4)

Resolved: tag 0 reserved (`VB_TAG_NONE`, request ops never carry
it); duplicate outstanding tag refuses; Ping/FuncReq tag identity
is per-pair; sender ceiling `VB_MAX_INFLIGHT = 64` vs receiver
FUNC cap 8 is documented deliberate asymmetry with typed
`INFLIGHT_FULL` refusal, never a drop. Open: counter
ownership/starting value, reuse after completion, ACK tag echo
for EXPORT_ACK/ATTACH_ACK/BYE_ACK/DETACH_ACK (contract-explicit
only for HELLO_ACK/FUNC_RESP/PONG/ERR; scripts assume echo as
convention), and whether `tag = 0` on HELLO is codec MALFORMED
or session-judged (no vector yet).
**Decision:** per-sender monotonic counter from 1, wrap skipping
0 and outstanding tags, reuse after completion allowed; ACKs echo
the request tag uniformly (including EXPORT_ACK/ATTACH_ACK/
BYE_ACK/DETACH_ACK, settling the script convention as contract);
`tag = 0` on any request op including HELLO is codec MALFORMED
under D4's disposition (ERR reply, session continues). The 64/8
inflight asymmetry stands unless the contract is revised.

### D8. Epoch and minting authority — DECIDED (was: blocks stage 4)

Resolved: epoch is A's; `export_id` minted by A at EXPORT_ACK,
`fh` minted by C at ATTACH_ACK, both epoch-scoped nonzero;
skeleton export counter is skeleton-local `u64`, not wire `u32`.
Open: epoch value source, fh table ownership/lifetime across
detach/BYE, reconciling skeleton mint with wire mint so exactly
one authority mints. Script values (epoch/export_id/fh = 1) are
examples, not contract.
**Decision:** epoch is an A-side monotonic session counter, never
reused within a boot (persistence across boots remains a separate
ruling); the fh table is owned by C's session layer and cleared at
epoch end like the correlation tables. Exactly one authority mints
each value: A mints epoch and `export_id`, C mints `fh`.

### D9. EXPORT name semantics — DECIDED (was: blocks stage 3, tails)

Resolved: ATTACH names `export_id` only; empty name admissible;
second EXPORT announcement accepted in Ready. Open:
charset/encoding, NUL bytes, duplicate name + func_class at the
registry layer; also `func_class=3` (PROC) refusal code at v1 is
accepter layering (`export_permitted` judges
UNSUPPORTED_VERSION, v1 accepter refuses UNKNOWN_OP) — frame
decodes cleanly either way.
**Decision:** the EXPORT name is opaque bytes at codec level
(length only, cap 32); embedded NUL is refused at the session
layer per the LDD path/arg precedent; duplicate name+func_class
handling is decided by the registry owner, not the codec.

### D10. ERR detail policy — DECIDED (was: blocks stage 3, tails)

Resolved: detail optional, cap 256, tail-fit validated; inbound
ERR dispatchable in Ready, BadState pre-HELLO. Open: content
policy and inbound surfacing; disposition of unparseable inbound
ERR (XR3/XR4) rides on D4.
**Decision:** send empty ERR detail always at v1 (no leak to a
hostile peer; vector X2 is that shape); inbound detail is dropped
after length validation — code + orig_class/op surfaced/logged,
never parsed as UTF-8, never echoed.

### D12. Stream behaviour — DECIDED (was: blocks stage 5)

Resolved: no resync; oversize declared `len` is ERR-then-close
from the header alone, bounding buffering by `VB_MAX_FRAME`
under header-first refusal; bad magic closes. Open: EOF
mid-header/mid-payload, half-close, write backpressure.
**Decision:** EOF at a frame boundary is an orderly close
(BYE-equivalent without confirm); EOF mid-frame is an abrupt
close with no ERR, outstanding requests surfacing locally as
epoch-abandoned `VB_ERR_FAULT`; half-close is treated as EOF;
backpressure is transport-owned, codec allocation-free per
frame.

### Smaller items from the vector work

- **ERR correlation consumption: DECIDED — ERR does not consume
  correlation.** The skeleton pins ERR does not complete the
  correlation it answers (script T10/T11), and the architect
  ruled that stands at v1: zero-mutation ERR is the safer
  hostile-peer behaviour. Stage 4 session composition tests may
  freeze on no-consume.
- **DETACH on dead/unknown fh, `fh = 0` on DETACH:** contract
  names dead-fh DETACH `FUNCTION_UNKNOWN = 7`, a value judgement
  the value-free skeleton cannot make (accepts DETACH
  unconditionally in Ready). No byte vector pins either until
  the session layer holds fh values (rides on D8).
  **Recommendation:** `fh = 0` is codec MALFORMED (shape, like
  FUNC_REQ); dead-fh is session `FUNCTION_UNKNOWN` once the fh
  table exists.
- **DETACH_ACK without attachment** is accepted as idempotent
  clear in the skeleton (M-series); confirm that stays legal
  when direction enforcement lands (D6).

## 4. Freeze statement

Prep is complete as design evidence: plan, decision resolution,
and byte vectors for every op family and both session scripts.
Nothing here is implemented, wired, or observed at runtime; the
codec remains ADR-0016-deferred, dispatch still carries no
lengths, and there is still no call site for the wave47
validators.

**Architect ruling (2026-12-13): D4, D6–D10, D12 and the
ERR-correlation item are decided as recorded in §3 — every lane
recommendation accepted.** No open decision blocks any stage;
**stage 1 of plan §8 (header type + golden header vectors) is
UNBLOCKED** and can land as its own green change with exact
census flips, subject only to the ADR-0016 precondition (plan
§0: deferral stands until Native Alpha boots) governing when
codec code may land at all. The two remaining smaller items
(DETACH dead-fh/`fh = 0`, DETACH_ACK idempotence under D6) ride
on D8/D6 implementation and do not block stage 1.
