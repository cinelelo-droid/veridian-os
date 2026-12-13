# Lane 5 wave48 prep 3 — HELLO / HELLO_ACK golden vectors

Analysis/doc only. No codec exists yet (ADR-0016 deferred); these vectors
are derived from the frozen contract in `shared/src/vbridge_contract.rs`
and the length rules in `shared/src/vb_frame_bounds.rs` /
`op_min_payload` in `shared/src/vb_decide.rs`, ready to become byte-exact
tests when the codec lands. Nothing BOOTED, no Linux app executed.

## Frozen facts used

- Header, 16 bytes, all little-endian (§2):
  `{magic:u32, len:u32, class:u16, op:u16, tag:u32}`.
  `len` counts payload bytes only. `VB_HDR_LEN = 16`,
  `VB_MAX_PAYLOAD = 64 * 1024 = 65536`, `VB_MAX_FRAME = 65552`.
- Magic wire bytes `b"VB1\0"` = `56 42 31 00`
  (`VB_MAGIC = u32::from_le_bytes(*b"VB1\0")`; note the LE word value is
  `0x0031_4256`, but the wire order is the ASCII order above).
- `VB_CLASS_CTL = 0`, `VB_CLASS_FUNC = 1`;
  `VB_OP_HELLO = 0x0001`, `VB_OP_HELLO_ACK = 0x0002`.
- Version window `[VB_VERSION_MIN, VB_VERSION_MAX] = [1, 1]`;
  `VB_FEATURES_V1 = 0` (unknown offered bits are masked, never granted).
- HELLO payload (C→A, min = exact = 8):
  `{version_min:u16, version_max:u16, features:u32}`.
- HELLO_ACK payload (A→C, min = exact = 12):
  `{version:u16, reserved:u16 = 0, features:u32, epoch:u32}`.
- Exact consumption (codec-plan decision 2, resolved by evidence):
  trailing payload bytes on a fixed layout are `VB_ERR_MALFORMED`,
  never ignored. Nonzero `reserved` is `VB_ERR_MALFORMED`
  (decision 3, resolved).
- Refusal precedence (wave47, pinned): §5 op-space (unknown class →
  unknown op → below minimum) → §2 payload oversize → tail cap →
  cross-field fit. Bad magic is judged at header decode, before all
  of these. Version negotiation is a session judgement
  (`on_hello`), after a well-formed HELLO decodes.
- §6 codes used below: `VB_ERR_MALFORMED = 1`,
  `VB_ERR_UNSUPPORTED_VERSION = 2`, `VB_ERR_UNKNOWN_CLASS = 3`,
  `VB_ERR_UNKNOWN_OP = 4`, `VB_ERR_OVERSIZE = 6`.
- Canonical tag choice: `tag = 1` (request ops never carry
  `VB_TAG_NONE = 0`); HELLO_ACK echoes the HELLO tag. Canonical epoch
  choice: `epoch = 1` (epoch minting authority is still an open
  decision; 1 is an example value, not a contract constant).

Arithmetic double-checked by hand and by an independent `struct.pack`
recomputation: `65537 = 0x0001_0001` → LE bytes `01 00 01 00`;
HELLO frame `16 + 8 = 24` bytes; HELLO_ACK frame `16 + 12 = 28` bytes.

## Accept vectors

### A1. HELLO, canonical (24 bytes)

`version_min=1, version_max=1, features=0, tag=1`

```
56 42 31 00  08 00 00 00  00 00 01 00  01 00 00 00   header
01 00 01 00  00 00 00 00                              payload
```

Field check: magic `VB1\0`; len `08 00 00 00` = 8; class `00 00` = CTL;
op `01 00` = HELLO; tag `01 00 00 00` = 1; payload
`01 00 | 01 00 | 00 00 00 00` = min 1, max 1, features 0.
Expected: decodes; session negotiates version 1, features 0;
answered by A2.

### A2. HELLO_ACK, canonical (28 bytes)

`version=1, reserved=0, features=0, epoch=1, tag=1` (echoes A1)

```
56 42 31 00  0c 00 00 00  00 00 02 00  01 00 00 00   header
01 00 00 00  00 00 00 00  01 00 00 00                 payload
```

Field check: len `0c 00 00 00` = 12; op `02 00` = HELLO_ACK; payload
`01 00 | 00 00 | 00 00 00 00 | 01 00 00 00` = version 1, reserved 0,
features 0, epoch 1.

### A3. HELLO with all feature bits offered (24 bytes) — accept, mask

Identical to A1 except payload features `ff ff ff ff`:

```
56 42 31 00 08 00 00 00 00 00 01 00 01 00 00 00
01 00 01 00 ff ff ff ff
```

Expected: decodes and negotiates; granted features are
`0xFFFF_FFFF & VB_FEATURES_V1 = 0`, so the ACK is byte-identical to
A2. Unknown feature bits are masked, never a refusal and never granted.

### A4. HELLO_ACK at field maxima (28 bytes) — accept

`tag = 0xFFFF_FFFF, epoch = 0xFFFF_FFFF`, rest canonical:

```
56 42 31 00 0c 00 00 00 00 00 02 00 ff ff ff ff
01 00 00 00 00 00 00 00 ff ff ff ff
```

Pins that neither tag nor epoch has a hidden narrower bound in the
codec; any epoch/tag policy is session-layer.

## Refusal vectors

Each row: full frame bytes, the layer that refuses, expected §6 code.
"Close" is stated only where the contract already fixes it (bad magic,
oversize, unsupported version); close disposition for other codec-level
MALFORMED/UNKNOWN refusals is codec-plan decision 4, still open — the
vectors pin the code, not the disposition, for those rows.

| # | Case | Bytes (hex) | Layer | Code |
|---|---|---|---|---|
| R1 | Bad magic (`VB1\x01`) | `56 42 31 01 08 00 00 00 00 00 01 00 01 00 00 00 01 00 01 00 00 00 00 00` | header decode | 1 MALFORMED, then close |
| R2 | Oversize `len = 65537` (header only; refuse before reading payload) | `56 42 31 00 01 00 01 00 00 00 01 00 01 00 00 00` | length validator (§2) | 6 OVERSIZE, then close |
| R3 | HELLO below minimum, `len = 7` | `56 42 31 00 07 00 00 00 00 00 01 00 01 00 00 00 01 00 01 00 00 00 00` | op-space (§5) | 1 MALFORMED |
| R4 | HELLO_ACK below minimum, `len = 11` | `56 42 31 00 0b 00 00 00 00 00 02 00 01 00 00 00 01 00 00 00 00 00 00 00 01 00 00` | op-space (§5) | 1 MALFORMED |
| R5 | Unknown class `class = 2`, op HELLO | `56 42 31 00 08 00 00 00 02 00 01 00 01 00 00 00 01 00 01 00 00 00 00 00` | op-space (§5) | 3 UNKNOWN_CLASS |
| R6 | Unknown CTL op `op = 0x000e` (first undefined CTL numeric) | `56 42 31 00 08 00 00 00 00 00 0e 00 01 00 00 00 00 00 00 00 00 00 00 00` | op-space (§5) | 4 UNKNOWN_OP |
| R7 | CTL numeric under FUNC: `class = 1, op = 0x0003` (EXPORT replayed) | `56 42 31 00 08 00 00 00 01 00 03 00 01 00 00 00 00 00 00 00 00 00 00 00` | op-space (§5) | 4 UNKNOWN_OP |
| R8 | Precedence: unknown class **and** oversize `len = 65537` | `56 42 31 00 01 00 01 00 02 00 01 00 01 00 00 00` | op-space beats oversize | 3 UNKNOWN_CLASS (not 6) |
| R9 | HELLO window `[2,2]`, no overlap with `[1,1]` | `56 42 31 00 08 00 00 00 00 00 01 00 01 00 00 00 02 00 02 00 00 00 00 00` | session (`on_hello`) | 2 UNSUPPORTED_VERSION, then close |
| R10 | HELLO inverted window `[2,1]` | `56 42 31 00 08 00 00 00 00 00 01 00 01 00 00 00 02 00 01 00 00 00 00 00` | session (`on_hello`) | 2 UNSUPPORTED_VERSION, then close |
| R11 | HELLO_ACK `reserved = 1` | `56 42 31 00 0c 00 00 00 00 00 02 00 01 00 00 00 01 00 01 00 00 00 00 00 01 00 00 00` | codec field check | 1 MALFORMED |
| R12 | HELLO trailing byte, `len = 9` (exact consumption) | `56 42 31 00 09 00 00 00 00 00 01 00 01 00 00 00 01 00 01 00 00 00 00 00 00` | codec field check | 1 MALFORMED |

Notes on individual rows:

- R2 is header-only on purpose: oversize must be refused from the
  declared `len` alone, without buffering 65537 payload bytes first
  (hostile-header rule from the codec plan). A `len = 0xFFFF_FFFF`
  variant (`ff ff ff ff` at offset 4) must refuse identically.
- R8 pins the wave47 precedence decision end-to-end at the byte
  level: op-space is judged before oversize, so an unknown class
  reports UNKNOWN_CLASS even when the frame is also oversize.
  Reversing this is a contract revision, not a codec choice.
- R9/R10 decode cleanly as frames; the refusal is the session's.
  The codec must not pre-judge version windows.
- R3/R4 payloads are the canonical payloads truncated to `len`
  bytes; the refusal is on declared length, before field reads.

## Ready-to-paste test constants

```rust
const HELLO_GOLDEN: [u8; 24] = [
    0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const HELLO_ACK_GOLDEN: [u8; 28] = [
    0x56, 0x42, 0x31, 0x00, 0x0c, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x02, 0x00, 0x01, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00,
];
```

Encode must reproduce these byte-for-byte from the typed values;
decode must reproduce the typed values from these bytes; encode must
refuse anything decode would refuse (codec-plan rule).

## Not pinned here (open decisions)

- Close disposition for R3–R8, R11, R12 (decision 4).
- `tag = 0` on HELLO: contract says request ops never carry
  `VB_TAG_NONE`; whether the codec refuses it as MALFORMED or the
  session judges it is part of decisions 4/7. No vector until decided.
- Epoch minting (decision 8): A2/A4 use example epochs only.

---

# Lane 5 wave48 prep 4 — EXPORT / ERR / FUNC_REQ golden vectors

Same status as above: derived from the frozen contract, no codec yet
(ADR-0016 deferred), host-TESTED status unchanged, nothing BOOTED.
All arithmetic hand-checked and recomputed with an independent
`struct.pack` generation of every frame below.

## Frozen facts used (in addition to the HELLO section)

- EXPORT (C→A, CTL `class=0`, `op=0x0003`):
  `{func_class:u16, name_len:u16, name[name_len]}`.
  Prefix `VB_EXPORT_PREFIX_LEN = 4` = `op_min_payload`;
  `name_len <= VB_NAME_MAX = 32`; largest legal payload
  `4 + 32 = 36`, frame `16 + 36 = 52`.
  `func_class` allocations at v1: `VB_FUNC_CLASS_BLK = 1`,
  `VB_FUNC_CLASS_NET = 2`. (`3` is `LDA_FUNC_CLASS_PROC`, real but
  version-gated to v2 — see the refusal notes; it is not a plain
  unknown-class vector.)
- ERR (either direction, CTL `class=0`, `op=0x000B`):
  `{code:u32, orig_class:u16, orig_op:u16, detail[..]}`.
  Prefix `VB_ERR_PREFIX_LEN = 8` = `op_min_payload`;
  detail `<= VB_ERR_DETAIL_MAX = 256`; largest legal payload
  `8 + 256 = 264` (`0x0108` → LE `08 01 00 00`), frame
  `16 + 264 = 280`. There is **no declared detail-length field**:
  detail length is derived as `payload_len - 8`, so exact
  consumption is automatic and a wire-expressible tail-fit refusal
  does not exist for ERR (see below). Valid `code` values are
  exactly the closed space `1..=VB_ERR_COUNT = 11`. Header tag
  echoes the offending frame's tag or `VB_TAG_NONE = 0`.
- FUNC_REQ (A→C, FUNC `class=1`, `op=0x0001` — same numeric as
  HELLO, distinguished only by class):
  `{fh:u32, func_op:u32, args…}`. Prefix/minimum 8; `fh` nonzero
  (codec form check; dead-fh `VB_ERR_FUNCTION_UNKNOWN` is a
  session/family judgement, codec-plan decision 11); `func_op` and
  `args` are family-owned and opaque. Args length is derived as
  `payload_len - 8` (no declared tail field), capped only by
  `VB_MAX_PAYLOAD = 65536`: largest legal args `65536 - 8 = 65528`,
  frame `16 + 65536 = 65552 = VB_MAX_FRAME`.
- Exact consumption (decision 2, resolved): EXPORT requires
  `4 + name_len == payload_len`; trailing slack past the declared
  name is codec-level `VB_ERR_MALFORMED` even though the wave47
  length validator (a lengths-only pre-check) allows slack.
- Refusal precedence (wave47, pinned): §5 op-space → §2 oversize →
  EXPORT/ERR tail cap → cross-field fit
  (`prefix + tail_len <= payload_len`, `TailExceedsPayload`).
  Cap and tail-fit both map to `VB_ERR_MALFORMED = 1`
  ("field past its bound"); oversize maps to `VB_ERR_OVERSIZE = 6`
  then close; unknown `func_class` maps to
  `VB_ERR_UNKNOWN_OP = 4`.
- Canonical choices: EXPORT/ERR `tag = 2` (echoing a notional
  offending/request frame), FUNC_REQ `tag = 3`, `fh = 1`,
  `func_op = 0` and name `blk0` / detail `bad` are example values,
  not contract constants. Name charset/duplicate-name policy is
  codec-plan decision 9, still open — no vector below pins
  non-ASCII or NUL name bytes either way.

## EXPORT accept vectors

### E1. EXPORT canonical (24 bytes)

`func_class=1 (BLK), name_len=4, name="blk0", tag=2`

```
56 42 31 00  08 00 00 00  00 00 03 00  02 00 00 00   header
01 00 04 00  62 6c 6b 30                              payload
```

Field check: len 8; class CTL; op `03 00` = EXPORT; payload
`01 00 | 04 00 | 62 6c 6b 30` = BLK, name_len 4, `blk0`.
Fit: `4 + 4 = 8 = payload_len`, exact.

### E2. EXPORT empty name (20 bytes) — accept

`func_class=1, name_len=0, tag=2`; payload is the bare prefix:

```
56 42 31 00 04 00 00 00 00 00 03 00 02 00 00 00
01 00 00 00
```

Pins that an empty name is admissible at the codec/length layer
(decision 9 sub-part resolved); any naming policy above that is
session-layer.

### E3. EXPORT at name cap (52 bytes) — accept

`func_class=2 (NET), name_len=32, name = 32 × 0x61 ('a'), tag=2`;
payload `4 + 32 = 36 = 0x24`:

```
56 42 31 00 24 00 00 00 00 00 03 00 02 00 00 00
02 00 20 00
61 61 61 61 61 61 61 61 61 61 61 61 61 61 61 61
61 61 61 61 61 61 61 61 61 61 61 61 61 61 61 61
```

`name_len = 20 00` = 32 = `VB_NAME_MAX`, exactly at cap, exact fit.

## EXPORT refusal vectors

| # | Case | Bytes (hex) | Layer | Code |
|---|---|---|---|---|
| ER1 | Name over cap, exact fit: `name_len=33`, payload 37, name 33×`61` | `56 42 31 00 25 00 00 00 00 00 03 00 02 00 00 00 01 00 21 00` + 33×`61` (53 B total) | tail cap | 1 MALFORMED |
| ER2 | Tail-fit, one short at cap: `name_len=32`, payload 35, name 31×`61` | `56 42 31 00 23 00 00 00 00 00 03 00 02 00 00 00 01 00 20 00` + 31×`61` (51 B) | cross-field fit (`4+32=36 > 35`) | 1 MALFORMED |
| ER3 | Tail-fit small: `name_len=4`, payload 7, name `blk` | `56 42 31 00 07 00 00 00 00 00 03 00 02 00 00 00 01 00 04 00 62 6c 6b` (23 B) | cross-field fit (`4+4=8 > 7`) | 1 MALFORMED |
| ER4 | Trailing slack: `name_len=4`, payload 9, name `blk0` + `00` | `56 42 31 00 09 00 00 00 00 00 03 00 02 00 00 00 01 00 04 00 62 6c 6b 30 00` (25 B) | codec exact consumption (validator alone passes) | 1 MALFORMED |
| ER5 | Below minimum: `len=3` | `56 42 31 00 03 00 00 00 00 00 03 00 02 00 00 00 01 00 04` (19 B) | op-space (§5) | 1 MALFORMED |
| ER6 | Unknown `func_class=0` | `56 42 31 00 08 00 00 00 00 00 03 00 02 00 00 00 00 00 04 00 62 6c 6b 30` (24 B) | session export gate | 4 UNKNOWN_OP |
| ER7 | Unknown `func_class=4` | `56 42 31 00 08 00 00 00 00 00 03 00 02 00 00 00 04 00 04 00 62 6c 6b 30` (24 B) | session export gate | 4 UNKNOWN_OP |
| ER8 | Cap beats fit: `name_len=33`, payload 10, name 6×`61` | `56 42 31 00 0a 00 00 00 00 00 03 00 02 00 00 00 01 00 21 00 61 61 61 61 61 61` (26 B) | tail cap before fit (precedence) | 1 MALFORMED |

Notes:

- ER1 vs ER2 separate the two MALFORMED causes that share a code:
  ER1 fits exactly but breaks the cap; ER2 respects the cap but
  the declared tail does not fit. A codec that conflates them
  still answers code 1, but the typed refusal
  (`NameOversize` vs `TailExceedsPayload`) must differ — these
  vectors pin that at the byte level.
- ER8 pins precedence: over-cap **and** non-fitting reports the
  cap. Same code, different typed refusal.
- `func_class=3` (PROC) is deliberately not a plain refusal
  vector: at a v1 session `export_permitted` judges it
  `VB_ERR_UNSUPPORTED_VERSION = 2` (real class, wrong version),
  while the v1 accepter's own export path refuses unknown classes
  with `VB_ERR_UNKNOWN_OP = 4`. Which answer a v1 EXPORT of PROC
  gets is therefore accepter-layer, not codec-layer; the frame
  itself (`01 00`→`03 00` at payload offset 0 in E1) decodes
  cleanly either way. Do not pin one code until that layering is
  decided.
- ER6/ER7 likewise decode cleanly; the refusal is the session
  export gate's, after length validation passes.

## ERR accept vectors

### X1. ERR canonical (27 bytes)

`code=1 (MALFORMED), orig_class=0 (CTL), orig_op=3 (EXPORT),
detail="bad", tag=2` (echoing E1's tag); payload `8 + 3 = 11`:

```
56 42 31 00  0b 00 00 00  00 00 0b 00  02 00 00 00   header
01 00 00 00  00 00 03 00  62 61 64                    payload
```

Field check: op `0b 00` = ERR; payload
`01 00 00 00 | 00 00 | 03 00 | 62 61 64` = code 1, orig CTL/EXPORT,
detail `bad`.

### X2. ERR empty detail (24 bytes) — accept

```
56 42 31 00 08 00 00 00 00 00 0b 00 02 00 00 00
01 00 00 00 00 00 03 00
```

Bare prefix; derived detail length `8 - 8 = 0`. This is also the
recommended send shape (decision 10: send empty detail, drop
inbound detail) — recommendation, not yet contract.

### X3. ERR at detail cap (280 bytes) — accept

`code=1, orig CTL/EXPORT, detail = 256 × 0x64 ('d'), tag=2`;
payload `8 + 256 = 264 = 0x0108`:

```
56 42 31 00 08 01 00 00 00 00 0b 00 02 00 00 00
01 00 00 00 00 00 03 00
64 × 256
```

(`64 × 256` = 256 repetitions of byte `0x64`; total frame
`16 + 264 = 280` bytes.) Detail exactly at `VB_ERR_DETAIL_MAX`.

## ERR refusal vectors

| # | Case | Bytes (hex) | Layer | Code |
|---|---|---|---|---|
| XR1 | Detail over cap: payload 265 (`09 01 00 00`), detail 257×`64` | `56 42 31 00 09 01 00 00 00 00 0b 00 02 00 00 00 01 00 00 00 00 00 03 00` + 257×`64` (281 B) | tail cap (derived detail 257 > 256) | 1 MALFORMED |
| XR2 | Below minimum: `len=7` | `56 42 31 00 07 00 00 00 00 00 0b 00 02 00 00 00 01 00 00 00 00 00 03` (23 B) | op-space (§5) | 1 MALFORMED |
| XR3 | `code=0` (below closed space) | `56 42 31 00 08 00 00 00 00 00 0b 00 02 00 00 00 00 00 00 00 00 00 03 00` (24 B) | codec field check | 1 MALFORMED (decode refusal; see note) |
| XR4 | `code=12` (above `VB_ERR_COUNT=11`) | `56 42 31 00 08 00 00 00 00 00 0b 00 02 00 00 00 0c 00 00 00 00 00 03 00` (24 B) | codec field check | 1 MALFORMED (decode refusal; see note) |

Notes:

- **No ERR tail-fit vector exists on the wire.** Detail length is
  derived (`payload_len - 8`), so `8 + detail == payload_len`
  holds by construction; `TailExceedsPayload` for ERR is reachable
  only as a synthetic validator input
  (`check_op_frame_lengths(CTL, ERR, 8, 256)`), already pinned in
  `vb_frame_bounds` tests. Likewise trailing slack is impossible:
  extra bytes simply are detail, judged only by the 256 cap (XR1).
- XR3/XR4: valid codes are exactly `1..=11`, so both fail to
  parse as ERR. Inbound ERR is never answered with ERR (codec
  plan), so these pin a decode refusal, not a reply; whether the
  disposition is drop or close is decision 4, still open.
- `orig_class`/`orig_op` naming an unknown op is **not** pinned as
  a refusal: ERR is a report about a possibly-unparseable frame,
  and no contract text requires the orig pair to be defined.

## FUNC_REQ accept vectors

### F1. FUNC_REQ canonical (28 bytes)

`fh=1, func_op=0, args = de ad be ef, tag=3`; payload `8 + 4 = 12`:

```
56 42 31 00  0c 00 00 00  01 00 01 00  03 00 00 00   header
01 00 00 00  00 00 00 00  de ad be ef                 payload
```

Field check: class `01 00` = FUNC (this is what distinguishes
op `01 00` FUNC_REQ from HELLO); payload
`01 00 00 00 | 00 00 00 00 | de ad be ef` = fh 1, func_op 0, args.
Args are opaque: any 4 bytes accept identically at this layer.

### F2. FUNC_REQ empty args (24 bytes) — accept

```
56 42 31 00 08 00 00 00 01 00 01 00 03 00 00 00
01 00 00 00 00 00 00 00
```

Bare prefix; derived args length `8 - 8 = 0`.

### F3. FUNC_REQ at payload ceiling (65552 bytes) — accept, by construction

Header `56 42 31 00 00 00 01 00 01 00 01 00 03 00 00 00`
(`len = 00 00 01 00` = 65536 = `VB_MAX_PAYLOAD`, exactly at bound),
payload `{fh=1, func_op=0}` + 65528 args bytes (pattern
`args[i] = (i & 0xff) as u8` recommended for the test, so a
truncation or offset error cannot pass silently). Total
`16 + 65536 = 65552 = VB_MAX_FRAME`. Not pasted in full; the
construction is the vector. One byte more of declared `len` is
FR3.

## FUNC_REQ refusal vectors

| # | Case | Bytes (hex) | Layer | Code |
|---|---|---|---|---|
| FR1 | Below minimum: `len=7` | `56 42 31 00 07 00 00 00 01 00 01 00 03 00 00 00 01 00 00 00 00 00 00` (23 B) | op-space (§5) | 1 MALFORMED |
| FR2 | `fh=0` | `56 42 31 00 08 00 00 00 01 00 01 00 03 00 00 00 00 00 00 00 00 00 00 00` (24 B) | codec form check (nonzero fh) | 1 MALFORMED |
| FR3 | Oversize `len=65537` (header only) | `56 42 31 00 01 00 01 00 01 00 01 00 03 00 00 00` (16 B) | length validator (§2) | 6 OVERSIZE, then close |

Notes:

- **No FUNC_REQ tail-fit vector exists on the wire**, same reason
  as ERR: args length is derived (`payload_len - 8`), exact by
  construction, no cap below the payload ceiling. The only
  length refusals are below-minimum (FR1) and oversize (FR3).
  Synthetic validator inputs with a declared tail past the
  payload remain pinned in `vb_frame_bounds` tests, not here.
- FR2 vs dead fh: `fh=0` is a form refusal (MALFORMED) at the
  codec; a nonzero fh that names no live attachment is
  `VB_ERR_FUNCTION_UNKNOWN = 7`, a session/family judgement the
  codec must not pre-empt (decision 11). No byte vector can pin
  the latter without session state.
- `func_op` has no codec-level refusal: every `u32` value,
  including `0xFFFF_FFFF`, decodes; family op-space judgement is
  above this layer.
- Direction (FUNC_REQ is A→C only) is not a byte property; a
  C→A FUNC_REQ is a session/direction refusal
  (`VB_ERR_BAD_STATE = 5` per §6), placement still decision 6.
  F1's bytes are identical in both directions.

## Ready-to-paste test constants

```rust
const EXPORT_GOLDEN: [u8; 24] = [
    0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x03, 0x00, 0x02, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x04, 0x00, 0x62, 0x6c, 0x6b, 0x30,
];
const EXPORT_EMPTY_GOLDEN: [u8; 20] = [
    0x56, 0x42, 0x31, 0x00, 0x04, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x03, 0x00, 0x02, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00,
];
const ERR_GOLDEN: [u8; 27] = [
    0x56, 0x42, 0x31, 0x00, 0x0b, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x0b, 0x00, 0x02, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00,
    0x62, 0x61, 0x64,
];
const ERR_EMPTY_GOLDEN: [u8; 24] = [
    0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x0b, 0x00, 0x02, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00,
];
const FUNC_REQ_GOLDEN: [u8; 28] = [
    0x56, 0x42, 0x31, 0x00, 0x0c, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x01, 0x00, 0x03, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0xde, 0xad, 0xbe, 0xef,
];
const FUNC_REQ_EMPTY_GOLDEN: [u8; 24] = [
    0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x01, 0x00, 0x03, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
// Cap-boundary constructions (E3 / X3 / F3): build, don't paste.
//   E3: header(len=36, CTL, EXPORT, tag=2)
//       ++ [0x02,0x00, 0x20,0x00] ++ [0x61; 32]        (52 B)
//   X3: header(len=264, CTL, ERR, tag=2)
//       ++ [0x01,0,0,0, 0,0, 0x03,0] ++ [0x64; 256]    (280 B)
//   F3: header(len=65536, FUNC, FUNC_REQ, tag=3)
//       ++ [0x01,0,0,0, 0,0,0,0]
//       ++ args[i] = (i & 0xff) as u8 for i in 0..65528 (65552 B)
```

Encode must reproduce the accept vectors byte-for-byte from the
typed values; decode must reproduce the typed values; encode must
refuse anything decode would refuse (including over-cap name /
detail and `fh = 0`).

## Not pinned here (open decisions)

- Close disposition for codec-level MALFORMED refusals (ER1–ER5,
  XR1–XR4, FR1–FR2) — decision 4. Oversize close (FR3) is fixed
  by contract.
- EXPORT name charset, duplicate names, name semantics beyond
  length — decision 9. `func_class=3` (PROC) refusal code at v1 —
  accepter layering, see ER notes.
- ERR detail send/drop policy — decision 10 (X2 is the
  recommended send shape, not yet contract); disposition of
  unparseable inbound ERR (XR3/XR4) — decision 4.
- FUNC_REQ direction enforcement home — decision 6; dead-fh and
  family `func_op` judgements are session/family layer, not codec
  vectors.

---

# Lane 5 wave48 prep 5 — scripted session sequence vectors

Same status as above: no codec yet (ADR-0016 deferred); this is the
byte script plus expected state transitions for the first
codec+session composition test. Frames derived from the frozen
contract (`vbridge_contract.rs` op layouts/directions,
`op_min_payload` minima) and generated with an independent
`struct.pack` recomputation; total script 226 bytes. Host-TESTED
status unchanged, nothing BOOTED, no Linux app executed.

## Script conventions (example values, not contract constants)

- One session, both directions shown: C = guest/client side,
  A = host/accepter side, per the contract's direction annotations.
  The `vb_decide` skeleton is a single session machine and does not
  enforce direction (codec-plan decision 6 still open); the script
  nevertheless uses only contract-legal directions, so it stays
  valid whichever layer ends up enforcing them.
- Request tags increase monotonically: HELLO 1, EXPORT 2, ATTACH 3,
  FUNC_REQ 4, BYE 5. ACK/RESP frames echo the request tag. Echo is
  contract-explicit for HELLO_ACK (prep 3), FUNC_RESP, PONG and ERR;
  for EXPORT_ACK / ATTACH_ACK / BYE_ACK the contract says only
  "confirm" (DETACH_ACK: "the tag confirms"), so echo there is the
  script's convention, flagged — if a later decision allocates fresh
  tags to those ACKs, only header bytes 12..16 of S4/S6/S10 change.
- `epoch = 1`, `export_id = 1`, `fh = 1`, name `blk0`
  (`func_class = 1` BLK), `func_op = 0`, args `de ad be ef`,
  `status = 0`, body `ca fe`, BYE `reason = 0`
  (`VB_BYE_SHUTDOWN`) are example values. Minting authority for
  epoch/export_id/fh is codec-plan decision 8, still open; the
  skeleton mints `export_id = 1` on first export dispatch, which
  the script mirrors.
- State column uses `VbSessionState` plus `VbReadySubState` flags
  (`exported`, `attached`, `attach_acknowledged`, `tagged`,
  `export_id`) and the FUNC correlation table. Payload values
  (name, fh, status, body) are retained by codec/session: dispatch
  kinds are value-free except Ping/Pong/FuncReq/FuncResp identity.

## The script

| # | Frame (dir, tag) | Bytes (hex) | Expected transition |
|---|---|---|---|
| S1 | HELLO C→A, tag 1, window [1,1], features 0 (24 B) | `56 42 31 00 08 00 00 00 00 00 01 00 01 00 00 00 01 00 01 00 00 00 00 00` | `AwaitingHello` → negotiate v1/features 0 → `Ready`, sub-state EMPTY, correlation empty |
| S2 | HELLO_ACK A→C, tag 1, v1, reserved 0, features 0, epoch 1 (28 B) | `56 42 31 00 0c 00 00 00 00 00 02 00 01 00 00 00 01 00 00 00 00 00 00 00 01 00 00 00` | stays `Ready`; peer records version/features/epoch (skeleton: `HelloAck` dispatch accepted, no flag change) |
| S3 | EXPORT C→A, tag 2, BLK, name `blk0` (24 B) | `56 42 31 00 08 00 00 00 00 00 03 00 02 00 00 00 01 00 04 00 62 6c 6b 30` | `Ready`: `exported = true`, `export_id` minted `1` |
| S4 | EXPORT_ACK A→C, tag 2, export_id 1 (20 B) | `56 42 31 00 04 00 00 00 00 00 04 00 02 00 00 00 01 00 00 00` | stays `Ready`; no remint (`export_id` stands at 1), no flag change |
| S5 | ATTACH A→C, tag 3, export_id 1 (20 B) | `56 42 31 00 04 00 00 00 00 00 05 00 03 00 00 00 01 00 00 00` | `Ready`: `attached = true` only — request is not its ack; `attach_acknowledged` still false, FUNC gate still closed |
| S6 | ATTACH_ACK C→A, tag 3, fh 1 (20 B) | `56 42 31 00 04 00 00 00 00 00 06 00 03 00 00 00 01 00 00 00` | `Ready`: `attach_acknowledged = true`; FUNC gate opens; fh 1 recorded by session layer |
| S7 | FUNC_REQ A→C, tag 4, fh 1, func_op 0, args `deadbeef` (28 B) | `56 42 31 00 0c 00 00 00 01 00 01 00 04 00 00 00 01 00 00 00 00 00 00 00 de ad be ef` | `Ready`: `tagged = true`; correlation records outstanding id 4 |
| S8 | FUNC_RESP C→A, tag 4, fh 1, status 0, body `cafe` (26 B) | `56 42 31 00 0a 00 00 00 01 00 02 00 04 00 00 00 01 00 00 00 00 00 00 00 ca fe` | `Ready`: outstanding id 4 completed and removed; flags stand |
| S9 | BYE C→A, tag 5, reason 0 shutdown (20 B) | `56 42 31 00 04 00 00 00 00 00 09 00 05 00 00 00 00 00 00 00` | `Ready` → `AwaitingByeAck`; sub-state and correlation erased; only BYE_ACK is legal next |
| S10 | BYE_ACK A→C, tag 5, empty payload (16 B) | `56 42 31 00 00 00 00 00 00 00 0a 00 05 00 00 00` | `AwaitingByeAck` → `Closed` (terminal); both sides close |

Field checks for the frames not already pinned above (S1/S2 = A1/A2,
S3 = E1 with tag 2): S4/S5/S6 are the 4-byte-minimum fixed layouts
(`len = 04 00 00 00`, ops `04/05/06 00`, payload the single LE u32
`01 00 00 00`); S7 is F1 with tag 4; S8 is FUNC class `01 00`, op
`02 00`, `len = 0a 00 00 00` = 10 = 8 prefix + 2 body; S9 payload is
the bare `reason` u32; S10 is header-only, `len = 0`, exactly
`op_min_payload(CTL, BYE_ACK) = 0` (DETACH_ACK is the other
zero-minimum op, not in this script).

Ordering facts the script pins end-to-end:

- ATTACH (S5) is legal only after an export dispatch set
  `exported` (S3/S4); FUNC_REQ (S7) only after ATTACH_ACK set
  `attach_acknowledged` (S6) — §6's "FUNC_REQ before ATTACH_ACK"
  BAD_STATE case is the S7-before-S6 permutation (N3 below).
- `export_id` mints once (S3) and neither EXPORT_ACK (S4) nor a
  re-export remints while `exported` stands.
- BYE erases beside-state at S9, before the confirm: a late
  FUNC_RESP for id 4 after S9 is not `UnknownRequest` — the table
  is gone and the phase refusal wins (N5).

## Negative permutations (same bytes, wrong order/state)

Each reuses script frames verbatim; expected refusal is the
skeleton's typed error with its §6 code. Zero mutation on every
refusal (snapshot state before/after in the test).

| # | Script | Expected |
|---|---|---|
| N1 | S3 (EXPORT) as first frame | `BadState`, code 5 `VB_ERR_BAD_STATE`; stays `AwaitingHello`; S1 then still opens |
| N2 | S1, S2, S5 (ATTACH before EXPORT) | `BadState` code 5; stays `Ready`, sub-state EMPTY |
| N3 | S1–S5, then S7 (FUNC_REQ before ATTACH_ACK) | `BadState` code 5; correlation still empty, `tagged` false; S6 then S7 succeeds |
| N4 | S1–S8, then S8 again (duplicate FUNC_RESP) | `UnknownRequest` id 4, code 9 `VB_ERR_REQ_UNKNOWN`; stays `Ready` |
| N5 | S1–S9, then S7 or S8 (op in `AwaitingByeAck`) | `BadState` code 5 (not `UnknownRequest`); stays `AwaitingByeAck`; S10 then closes |
| N6 | Full script, then S1 again / any frame after S10 | HELLO: `Closed` event, no reopen; dispatch ops: `TerminalClosed`, code 5; stays `Closed` |
| N7 | S1–S2, then S1 again (second HELLO in `Ready`) | `RefusedBadState`; negotiated `Ready` intact, S3 proceeds |

## Ready-to-paste script constants

```rust
// (direction is test-harness metadata: true = C->A, false = A->C)
const SESSION_SCRIPT: &[(bool, &[u8])] = &[
    (true,  &[0x56,0x42,0x31,0x00, 0x08,0x00,0x00,0x00, 0x00,0x00,0x01,0x00, 0x01,0x00,0x00,0x00,
              0x01,0x00,0x01,0x00, 0x00,0x00,0x00,0x00]),                                    // S1 HELLO
    (false, &[0x56,0x42,0x31,0x00, 0x0c,0x00,0x00,0x00, 0x00,0x00,0x02,0x00, 0x01,0x00,0x00,0x00,
              0x01,0x00,0x00,0x00, 0x00,0x00,0x00,0x00, 0x01,0x00,0x00,0x00]),                // S2 HELLO_ACK
    (true,  &[0x56,0x42,0x31,0x00, 0x08,0x00,0x00,0x00, 0x00,0x00,0x03,0x00, 0x02,0x00,0x00,0x00,
              0x01,0x00,0x04,0x00, 0x62,0x6c,0x6b,0x30]),                                    // S3 EXPORT
    (false, &[0x56,0x42,0x31,0x00, 0x04,0x00,0x00,0x00, 0x00,0x00,0x04,0x00, 0x02,0x00,0x00,0x00,
              0x01,0x00,0x00,0x00]),                                                        // S4 EXPORT_ACK
    (false, &[0x56,0x42,0x31,0x00, 0x04,0x00,0x00,0x00, 0x00,0x00,0x05,0x00, 0x03,0x00,0x00,0x00,
              0x01,0x00,0x00,0x00]),                                                        // S5 ATTACH
    (true,  &[0x56,0x42,0x31,0x00, 0x04,0x00,0x00,0x00, 0x00,0x00,0x06,0x00, 0x03,0x00,0x00,0x00,
              0x01,0x00,0x00,0x00]),                                                        // S6 ATTACH_ACK
    (false, &[0x56,0x42,0x31,0x00, 0x0c,0x00,0x00,0x00, 0x01,0x00,0x01,0x00, 0x04,0x00,0x00,0x00,
              0x01,0x00,0x00,0x00, 0x00,0x00,0x00,0x00, 0xde,0xad,0xbe,0xef]),                // S7 FUNC_REQ
    (true,  &[0x56,0x42,0x31,0x00, 0x0a,0x00,0x00,0x00, 0x01,0x00,0x02,0x00, 0x04,0x00,0x00,0x00,
              0x01,0x00,0x00,0x00, 0x00,0x00,0x00,0x00, 0xca,0xfe]),                        // S8 FUNC_RESP
    (true,  &[0x56,0x42,0x31,0x00, 0x04,0x00,0x00,0x00, 0x00,0x00,0x09,0x00, 0x05,0x00,0x00,0x00,
              0x00,0x00,0x00,0x00]),                                                        // S9 BYE
    (false, &[0x56,0x42,0x31,0x00, 0x00,0x00,0x00,0x00, 0x00,0x00,0x0a,0x00, 0x05,0x00,0x00,0x00]),
                                                                                             // S10 BYE_ACK
];
```

Test shape when the codec lands: feed each frame through
decode → length validation → session/dispatch, assert the
transition column after every step (not only at the end), assert
encode of each typed value reproduces the bytes, and run N1–N7 as
permutations with zero-mutation snapshots. A stream-adapter variant
concatenates all 226 bytes and must yield the identical sequence
(no resync, no partial-frame acceptance).

## Not pinned here (open decisions)

- ACK tag echo for EXPORT_ACK/ATTACH_ACK/BYE_ACK (script
  convention above); tag allocation policy generally — decision 7.
- Epoch/export_id/fh minting authority and values — decision 8.
- Direction enforcement home — decision 6 (script is
  direction-legal either way); dead-fh / `FUNCTION_BUSY` /
  family `func_op`/`status` judgements need session/family state
  beyond this happy-path script.
- DETACH/DETACH_ACK and PING/PONG mid-session: legal in `Ready`,
  deliberately left to a second script so this one stays the
  minimal lifecycle; detach clears `attached` +
  `attach_acknowledged` and forgets correlation while `exported`/
  `export_id`/`tagged` stand (already pinned in `vb_decide` tests).

---

# Lane 5 wave48 prep 6 — second session script: DETACH / PING / PONG / ERR

Same status as above: no codec yet (ADR-0016 deferred); byte script
plus expected transitions for the codec+session composition test,
covering the ops script 1 deliberately left out. Frames generated
with an independent `struct.pack` recomputation; total script
470 bytes, frame lengths 24/28/24/20/20/20/24/24/28/24/26/24/24/
20/16/20/20/24/24/20/16. Host-TESTED status unchanged, nothing
BOOTED, no Linux app executed.

## Frozen facts and conventions

- DETACH (either direction, CTL `op=0x0007`): `{fh:u32}`,
  min = exact = 4. DETACH_ACK (either, `op=0x0008`): `{}`,
  min = exact = 0, "the tag confirms".
- PING (either, `op=0x000C`): `{nonce:u64}`, min = exact = 8.
  PONG (either, `op=0x000D`): `{nonce:u64}`, echoes the PING
  tag **and** nonce (contract-explicit echo, unlike the ACK
  convention flagged in script 1).
- ERR (either, `op=0x000B`): as prep 4; header tag echoes the
  offending frame. Inbound ERR is never answered with ERR.
- Skeleton semantics pinned in `vb_decide` and exercised here:
  a single outstanding-ping slot beside `Ready` (tag + nonce
  pair identity; second PING refuses typed, never replaces);
  accepted DETACH/DETACH_ACK clears `attached` +
  `attach_acknowledged` and **forgets the FUNC correlation
  table and the ping slot**, while `exported`, `export_id` and
  `tagged` stand; ERR accepted in `Ready` mutates **nothing**
  (correlation, ping slot, flags all stand — ERR does not
  complete a FUNC request); ERR outside `Ready` refuses on
  state (`BadState` pre-HELLO / in `AwaitingByeAck`,
  `TerminalClosed` in `Closed`, both code 5).
- Conventions (example values): tags increase 1..10 except the
  deliberate FUNC tag reuse at T18 (fresh again after detach
  forgot it); nonces `0x1122_3344_5566_7788` and
  `0x0102_0304_0506_0708` chosen so LE byte order is visible;
  `fh = 1` throughout, including the re-attach (fh re-minting
  policy is decision 8, open); ERR detail empty (prep 4
  recommended send shape).

## The script

| # | Frame (dir, tag) | Bytes (hex) | Expected transition |
|---|---|---|---|
| T1 | HELLO C→A, tag 1 (24 B) | `56 42 31 00 08 00 00 00 00 00 01 00 01 00 00 00 01 00 01 00 00 00 00 00` | `AwaitingHello` → `Ready`, EMPTY |
| T2 | HELLO_ACK A→C, tag 1 (28 B) | `56 42 31 00 0c 00 00 00 00 00 02 00 01 00 00 00 01 00 00 00 00 00 00 00 01 00 00 00` | stays `Ready` |
| T3 | EXPORT C→A, tag 2, `blk0` (24 B) | `56 42 31 00 08 00 00 00 00 00 03 00 02 00 00 00 01 00 04 00 62 6c 6b 30` | `exported`, `export_id` minted 1 |
| T4 | EXPORT_ACK A→C, tag 2 (20 B) | `56 42 31 00 04 00 00 00 00 00 04 00 02 00 00 00 01 00 00 00` | no change, no remint |
| T5 | ATTACH A→C, tag 3 (20 B) | `56 42 31 00 04 00 00 00 00 00 05 00 03 00 00 00 01 00 00 00` | `attached` only; FUNC gate closed |
| T6 | ATTACH_ACK C→A, tag 3, fh 1 (20 B) | `56 42 31 00 04 00 00 00 00 00 06 00 03 00 00 00 01 00 00 00` | `attach_acknowledged`; FUNC gate opens |
| T7 | PING A→C, tag 4, nonce `0x1122334455667788` (24 B) | `56 42 31 00 08 00 00 00 00 00 0c 00 04 00 00 00 88 77 66 55 44 33 22 11` | ping slot = (4, nonce); no flag set |
| T8 | PONG C→A, tag 4, same nonce (24 B) | `56 42 31 00 08 00 00 00 00 00 0d 00 04 00 00 00 88 77 66 55 44 33 22 11` | `PongCompleted`; slot cleared |
| T9 | FUNC_REQ A→C, tag 5, args `deadbeef` (28 B) | `56 42 31 00 0c 00 00 00 01 00 01 00 05 00 00 00 01 00 00 00 00 00 00 00 de ad be ef` | `tagged`; correlation {5} |
| T10 | ERR C→A, tag 5, code 8 `FUNCTION_BUSY`, orig FUNC/FUNC_REQ, empty detail (24 B) | `56 42 31 00 08 00 00 00 00 00 0b 00 05 00 00 00 08 00 00 00 01 00 01 00` | accepted in `Ready`, **zero mutation**: correlation {5} stands |
| T11 | FUNC_RESP C→A, tag 5, status 0, body `cafe` (26 B) | `56 42 31 00 0a 00 00 00 01 00 02 00 05 00 00 00 01 00 00 00 00 00 00 00 ca fe` | id 5 completed despite T10 |
| T12 | PING C→A, tag 6, nonce `0x0102030405060708` (24 B) | `56 42 31 00 08 00 00 00 00 00 0c 00 06 00 00 00 08 07 06 05 04 03 02 01` | ping slot = (6, nonce) |
| T13 | FUNC_REQ A→C, tag 7, empty args (24 B) | `56 42 31 00 08 00 00 00 01 00 01 00 07 00 00 00 01 00 00 00 00 00 00 00` | correlation {7}, ping still outstanding |
| T14 | DETACH A→C, tag 8, fh 1 (20 B) | `56 42 31 00 04 00 00 00 00 00 07 00 08 00 00 00 01 00 00 00` | `attached`/`attach_acknowledged` cleared; FUNC table **and** ping slot forgotten; `exported`/`export_id`/`tagged` stand |
| T15 | DETACH_ACK C→A, tag 8, empty (16 B) | `56 42 31 00 00 00 00 00 00 00 08 00 08 00 00 00` | idempotent clear; no further change |
| T16 | ATTACH A→C, tag 9, export_id 1 (20 B) | `56 42 31 00 04 00 00 00 00 00 05 00 09 00 00 00 01 00 00 00` | `attached` again (export stood) |
| T17 | ATTACH_ACK C→A, tag 9, fh 1 (20 B) | `56 42 31 00 04 00 00 00 00 00 06 00 09 00 00 00 01 00 00 00` | `attach_acknowledged`; gate reopens |
| T18 | FUNC_REQ A→C, tag 7 **reused**, empty args (24 B) | `56 42 31 00 08 00 00 00 01 00 01 00 07 00 00 00 01 00 00 00 00 00 00 00` | accepted: id 7 fresh after detach forgot it |
| T19 | FUNC_RESP C→A, tag 7, status 0, empty body (24 B) | `56 42 31 00 08 00 00 00 01 00 02 00 07 00 00 00 01 00 00 00 00 00 00 00` | id 7 completed |
| T20 | BYE C→A, tag 10, reason 0 (20 B) | `56 42 31 00 04 00 00 00 00 00 09 00 0a 00 00 00 00 00 00 00` | → `AwaitingByeAck`, beside-state erased |
| T21 | BYE_ACK A→C, tag 10, empty (16 B) | `56 42 31 00 00 00 00 00 00 00 0a 00 0a 00 00 00` | → `Closed` (terminal) |

Field checks: T7/T8 payload is the nonce LE
(`88 77 66 55 44 33 22 11`); T12 nonce LE is
`08 07 06 05 04 03 02 01`; T10 payload
`08 00 00 00 | 01 00 | 01 00` = code 8, orig FUNC (class 1),
orig FUNC_REQ (op 1), no detail — the detail-bearing variant
(`detail="busy"`, 28 B) is
`56 42 31 00 0c 00 00 00 00 00 0b 00 05 00 00 00 08 00 00 00 01 00 01 00 62 75 73 79`
and must transition identically (detail is dropped, never
judged); T14 payload is the bare fh; T15 is header-only at
exactly `op_min_payload(CTL, DETACH_ACK) = 0`.

Ordering facts the script pins end-to-end:

- ERR (T10) is not a completion: the FUNC request it answers
  stays outstanding and its later FUNC_RESP (T11) still
  completes. A codec/session that consumed correlation on ERR
  would refuse T11 `UnknownRequest` — this script catches it.
- DETACH (T14) forgets **both** outstanding tables at once:
  the ping from T12 and FUNC id 7 from T13 are both dead
  afterwards (M6/M7), while the export survives for re-attach
  (T16) and the same FUNC tag is fresh again (T18).
- DETACH_ACK (T15) after DETACH is an accepted idempotent
  clear, not a state error; the pair may arrive in either
  order with the same end state.

## Negative permutations

Same bytes or minimal variants; zero mutation on every refusal
(snapshot before/after), correct frame then still lands.

| # | Script | Expected |
|---|---|---|
| M1 | T1–T6, then T8 (PONG, no ping outstanding) | `UnknownRequest` id 4, code 9 `VB_ERR_REQ_UNKNOWN` |
| M2 | T1–T7, then PING tag 44 same nonce: `56 42 31 00 08 00 00 00 00 00 0c 00 2c 00 00 00 88 77 66 55 44 33 22 11` | `InflightFull` id 44, code 10 `VB_ERR_INFLIGHT_FULL`; slot keeps (4, nonce); T8 then completes |
| M3 | T1–T7, then PING tag 4, nonce `0x99`: `56 42 31 00 08 00 00 00 00 00 0c 00 04 00 00 00 99 00 00 00 00 00 00 00` | `DuplicateRequest` id 4, code 5 (tag identity decides, nonce irrelevant) |
| M4 | T1–T6, then PING tag 0: `56 42 31 00 08 00 00 00 00 00 0c 00 00 00 00 00 88 77 66 55 44 33 22 11` | `InvalidRequestId` id 0, code 5; slot stays empty |
| M5 | T1–T7, then PONG tag 4, nonce+1: `56 42 31 00 08 00 00 00 00 00 0d 00 04 00 00 00 89 77 66 55 44 33 22 11` | `UnknownRequest` id 4, code 9; ping untouched; T8 then completes |
| M6 | T1–T14, then late PONG tag 6: `56 42 31 00 08 00 00 00 00 00 0d 00 06 00 00 00 08 07 06 05 04 03 02 01` | `UnknownRequest` id 6, code 9 (detach forgot the ping) |
| M7 | T1–T14, then T19 (late FUNC_RESP id 7) | `UnknownRequest` id 7, code 9 (detach forgot the table) |
| M8 | T1–T4, then T15 (DETACH_ACK, nothing attached) | accepted idempotent clear; `exported`/`export_id` stand; T5 proceeds |
| M9 | T10 as first frame / after T20 / after T21 | `BadState` code 5 / `BadState` code 5 / `TerminalClosed` code 5; HELLO / BYE_ACK still land after the first two |
| M10 | T1–T13, then T20 (BYE with ping + FUNC outstanding) | `ByeAccepted`; slot and table erased with the move; T21 closes |

Byte-level refusals for the new ops (codec layer, code 1
`VB_ERR_MALFORMED` each; close disposition decision 4, open):

| # | Case | Bytes (hex) |
|---|---|---|
| MR1 | PING below minimum, `len=7` | `56 42 31 00 07 00 00 00 00 00 0c 00 04 00 00 00 01 00 00 00 00 00 00` (23 B) |
| MR2 | PING trailing byte, `len=9` (exact consumption) | `56 42 31 00 09 00 00 00 00 00 0c 00 04 00 00 00 01 00 00 00 00 00 00 00 00` (25 B) |
| MR3 | DETACH below minimum, `len=3` | `56 42 31 00 03 00 00 00 00 00 07 00 08 00 00 00 01 00 00` (19 B) |
| MR4 | DETACH_ACK trailing byte, `len=1` | `56 42 31 00 01 00 00 00 00 00 08 00 08 00 00 00 00` (17 B) |

PONG mirrors MR1/MR2 with op `0d 00`. No tail-fit vector exists
for any of these ops: payloads are fixed-layout, exact
consumption is the only length judgement past the minimum.

## Ready-to-paste script constants

```rust
// (direction is test-harness metadata: true = C->A, false = A->C)
const SESSION_SCRIPT_2: &[(bool, &[u8])] = &[
    (true, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00]), // T1 HELLO
    (false, &[0x56, 0x42, 0x31, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]), // T2 HELLO_ACK
    (true, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x04, 0x00, 0x62, 0x6c, 0x6b, 0x30]), // T3 EXPORT
    (false, &[0x56, 0x42, 0x31, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]), // T4 EXPORT_ACK
    (false, &[0x56, 0x42, 0x31, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]), // T5 ATTACH
    (true, &[0x56, 0x42, 0x31, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]), // T6 ATTACH_ACK
    (false, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x00, 0x04, 0x00, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]), // T7 PING
    (true, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0d, 0x00, 0x04, 0x00, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]), // T8 PONG
    (false, &[0x56, 0x42, 0x31, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x05, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xde, 0xad, 0xbe, 0xef]), // T9 FUNC_REQ
    (true, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0b, 0x00, 0x05, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00]), // T10 ERR
    (true, &[0x56, 0x42, 0x31, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x05, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xca, 0xfe]), // T11 FUNC_RESP
    (true, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x00, 0x06, 0x00, 0x00, 0x00, 0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]), // T12 PING
    (false, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x07, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]), // T13 FUNC_REQ
    (false, &[0x56, 0x42, 0x31, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x07, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]), // T14 DETACH
    (true, &[0x56, 0x42, 0x31, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x08, 0x00, 0x00, 0x00]), // T15 DETACH_ACK
    (false, &[0x56, 0x42, 0x31, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x09, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]), // T16 ATTACH
    (true, &[0x56, 0x42, 0x31, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x00, 0x09, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]), // T17 ATTACH_ACK
    (false, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x07, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]), // T18 FUNC_REQ
    (true, &[0x56, 0x42, 0x31, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x07, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]), // T19 FUNC_RESP
    (true, &[0x56, 0x42, 0x31, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]), // T20 BYE
    (false, &[0x56, 0x42, 0x31, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0a, 0x00, 0x0a, 0x00, 0x00, 0x00]), // T21 BYE_ACK
];
```

Test shape as script 1: decode → length validation →
session/dispatch per frame, assert the transition column after
every step, encode reproduces the bytes, M1–M10 as permutations
with zero-mutation snapshots, MR1–MR4 as decode refusals, and a
stream variant concatenating all 470 bytes.

## Not pinned here (open decisions)

- DETACH on a dead/unknown fh, and `fh = 0` on DETACH: the
  contract names dead-fh DETACH `VB_ERR_FUNCTION_UNKNOWN = 7`,
  a value judgement the value-free skeleton cannot make (it
  accepts DETACH unconditionally in `Ready`); no byte vector
  pins either until fh values are held by the session layer.
- Whether ERR should complete the correlation it answers in a
  future session layer: the skeleton pins no-consume (T10/T11);
  changing that is a session-semantics decision, not a codec
  one, and would flip T11's expectation.
- DETACH_ACK tag echo (script convention, as script 1);
  direction enforcement home (decision 6) — DETACH/PING/PONG/ERR
  are either-direction ops, so this script is direction-legal
  under any placement; ERR detail policy (decision 10);
  close disposition for MR1–MR4 (decision 4).
