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
