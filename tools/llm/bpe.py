"""Reference byte-level BPE (`byte-bpe-v1`) used by the VDLM tooling.

This module is intentionally independent of the Rust implementation. It is
the oracle for tokenizer goldens and the trainer for the demo checkpoint.
"""

from __future__ import annotations

from collections import Counter
from typing import Iterable

SPECIAL_BOS = b"<bos>"
SPECIAL_EOS = b"<eos>"
BASE_VOCAB = 258  # 2 specials + 256 bytes
PRETOK_BYTE_CLASS_V1 = 1
MAX_TOKEN_BYTES = 32


def _is_letter(b: int) -> bool:
    return (65 <= b <= 90) or (97 <= b <= 122)


def _is_digit(b: int) -> bool:
    return 48 <= b <= 57


def _is_space(b: int) -> bool:
    return b in (32, 9, 10, 13, 11, 12)


def _is_other(b: int) -> bool:
    return not (_is_letter(b) or _is_digit(b) or _is_space(b))


def pretokenize(data: bytes) -> Iterable[bytes]:
    n = len(data)
    i = 0
    while i < n:
        start = i
        if data[i] == 32 and i + 1 < n:
            nxt = data[i + 1]
            if _is_letter(nxt) or _is_digit(nxt) or _is_other(nxt):
                i += 1
        if _is_letter(data[i]):
            while i < n and _is_letter(data[i]):
                i += 1
        elif _is_digit(data[i]):
            while i < n and _is_digit(data[i]):
                i += 1
        elif _is_space(data[i]):
            while i < n and _is_space(data[i]):
                i += 1
        else:
            while i < n and _is_other(data[i]):
                i += 1
        yield data[start:i]


def _initial_tokens() -> list[bytes]:
    tokens = [SPECIAL_BOS, SPECIAL_EOS]
    tokens.extend(bytes([b]) for b in range(256))
    return tokens


def train_bpe(corpus: bytes, n_merges: int) -> tuple[list[bytes], list[tuple[int, int]]]:
    """Train merge ranks by weighted adjacent-pair frequency.

    Ties are broken by the lexicographically smallest symbol pair, making the
    result deterministic across runs. Encoding always applies the globally
    lowest-rank merge first, exactly like the Rust engine.
    """
    tokens = _initial_tokens()
    chunks = Counter(pretokenize(corpus))
    # symbol sequences for each unique chunk, base ids only
    words = {chunk: [2 + b for b in chunk] for chunk in chunks}
    merges: list[tuple[int, int]] = []
    for _ in range(n_merges):
        counts: Counter[tuple[int, int]] = Counter()
        for chunk, freq in chunks.items():
            syms = words[chunk]
            for a, b in zip(syms, syms[1:]):
                counts[(a, b)] += freq
        if not counts:
            break
        # Deterministic: highest frequency, then smallest pair tuple. Skip
        # pairs whose concatenation would exceed the format's token bound.
        ordered = sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))
        pair = None
        for candidate, _ in ordered:
            left, right = candidate
            if len(tokens[left]) + len(tokens[right]) <= MAX_TOKEN_BYTES:
                pair = candidate
                break
        if pair is None:
            break
        left, right = pair
        result = BASE_VOCAB + len(merges)
        tokens.append(tokens[left] + tokens[right])
        merges.append(pair)
        for chunk in words:
            syms = words[chunk]
            out: list[int] = []
            j = 0
            while j < len(syms):
                if j + 1 < len(syms) and syms[j] == left and syms[j + 1] == right:
                    out.append(result)
                    j += 2
                else:
                    out.append(syms[j])
                    j += 1
            words[chunk] = out
    return tokens, merges


def _build_pair_table(merges: list[tuple[int, int]]) -> dict[tuple[int, int], int]:
    table: dict[tuple[int, int], int] = {}
    for rank, pair in enumerate(merges):
        if pair in table:
            raise ValueError(f"duplicate merge pair {pair}")
        table[pair] = BASE_VOCAB + rank
    return table


def encode(
    data: bytes,
    merges: list[tuple[int, int]],
    add_bos: bool,
    allow_special: bool = False,
    bos_id: int = 0,
    eos_id: int = 1,
) -> list[int]:
    table = _build_pair_table(merges)
    out: list[int] = []
    if add_bos:
        out.append(bos_id)
    pos = 0
    n = len(data)
    markers = [(SPECIAL_BOS, bos_id), (SPECIAL_EOS, eos_id)] if allow_special else []

    def encode_regular(chunk: bytes) -> None:
        for piece in pretokenize(chunk):
            syms = [2 + b for b in piece]
            while len(syms) >= 2:
                best_result = None
                best_at = None
                for j in range(len(syms) - 1):
                    result = table.get((syms[j], syms[j + 1]))
                    if result is None:
                        continue
                    if best_result is None or result < best_result:
                        best_result = result
                        best_at = j
                if best_result is None:
                    break
                syms[best_at : best_at + 2] = [best_result]
            out.extend(syms)

    while pos < n:
        matched = False
        if allow_special:
            for marker, ident in markers:
                if data.startswith(marker, pos):
                    out.append(ident)
                    pos += len(marker)
                    matched = True
                    break
        if matched:
            continue
        next_pos = n
        if allow_special:
            for marker, _ in markers:
                rel = data.find(marker, pos)
                if rel != -1 and rel < next_pos:
                    next_pos = rel
        end = max(next_pos, pos + 1)
        encode_regular(data[pos:end])
        pos = end
    return out


def decode(ids: list[int], tokens: list[bytes], skip_special: bool = True) -> bytes:
    out = bytearray()
    for ident in ids:
        if ident < 0 or ident >= len(tokens):
            raise ValueError(f"unknown token id {ident}")
        if skip_special and ident in (0, 1):
            continue
        out.extend(tokens[ident])
    return bytes(out)


def tokenizer_section(tokens: list[bytes], merges: list[tuple[int, int]], pretok: int = PRETOK_BYTE_CLASS_V1) -> bytes:
    import struct

    if len(tokens) != BASE_VOCAB + len(merges):
        raise ValueError("token count does not match base + merges")
    if tokens[0] != SPECIAL_BOS or tokens[1] != SPECIAL_EOS:
        raise ValueError("token 0/1 must be <bos>/<eos>")
    for b in range(256):
        if tokens[2 + b] != bytes([b]):
            raise ValueError("byte vocabulary is not identity")
    parts = [struct.pack("<IIII", 2, 256, len(merges), pretok)]
    for token in tokens:
        if not (1 <= len(token) <= MAX_TOKEN_BYTES):
            raise ValueError(f"invalid token length {len(token)}")
        parts.append(struct.pack("<H", len(token)))
        parts.append(token)
    for rank, (left, right) in enumerate(merges):
        parts.append(struct.pack("<III", left, right, BASE_VOCAB + rank))
    return b"".join(parts)


def parse_tokenizer_section(section: bytes) -> tuple[list[bytes], list[tuple[int, int]]]:
    import struct

    n_special, n_bytes, n_merges, pretok = struct.unpack_from("<IIII", section, 0)
    if (n_special, n_bytes, pretok) != (2, 256, PRETOK_BYTE_CLASS_V1):
        raise ValueError("unsupported tokenizer header")
    vocab = BASE_VOCAB + n_merges
    pos = 16
    tokens: list[bytes] = []
    for _ in range(vocab):
        (length,) = struct.unpack_from("<H", section, pos)
        pos += 2
        token = section[pos : pos + length]
        if len(token) != length or not (1 <= length <= MAX_TOKEN_BYTES):
            raise ValueError("bad token entry")
        tokens.append(token)
        pos += length
    merges: list[tuple[int, int]] = []
    for rank in range(n_merges):
        left, right, result = struct.unpack_from("<III", section, pos)
        pos += 12
        if result != BASE_VOCAB + rank:
            raise ValueError("bad merge result")
        if tokens[result] != tokens[left] + tokens[right]:
            raise ValueError("merge bytes mismatch")
        merges.append((left, right))
    if pos != len(section):
        raise ValueError("trailing tokenizer bytes")
    if len(tokens) != vocab or tokens[0] != SPECIAL_BOS or tokens[1] != SPECIAL_EOS:
        raise ValueError("bad special token layout")
    for b in range(256):
        if tokens[2 + b] != bytes([b]):
            raise ValueError("bad byte token layout")
    return tokens, merges
