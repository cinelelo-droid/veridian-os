#!/usr/bin/env python3
"""Regenerate fixtures/tiny-bpe.gguf deterministically (stdlib only).

The fixture is a real GGUF v3 file in the shape a Track-G candidate model
ships: `tokenizer.ggml.*` vocab (256 canonical byte-level tokens + merges +
BOS/EOS), `general.*`/`tinybpe.*` scalars, and two tensors — one F32 and one
Q4_0 — so `assistant-model` tests exercise alignment, quant block decode and
bounds checking on honest bytes.

Encoding a string with this vocab:
  "hello world" -> pieces "hello" + " world" -> ids [259, 264]
  (the merge chain ll->he->hell->hello and Ġw->or->orl->orld->Ġworld
  is rank-ordered to produce exactly that).
"""
import struct, sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "tiny-bpe.gguf"
ALIGN = 32

# --- byte-level alphabet (GPT-2 convention): direct bytes keep their
# codepoint; the rest take 256+n in byte order.
def is_direct(b):
    return 33 <= b <= 126 or 161 <= b <= 172 or b >= 174

def byte_to_cpt(b):
    if is_direct(b):
        return b
    return 256 + sum(1 for i in range(b) if not is_direct(i))

def tok_str_of_byte(b):
    return chr(byte_to_cpt(b)).encode("utf-8")

tokens = [tok_str_of_byte(b) for b in range(256)]
# Canonical order: sort by encoded codepoint (matches llama-bpe vocabs,
# whose first 256 ids are the byte tokens sorted by codepoint).
tokens.sort()

merges = [
    (b"l", b"l"),
    (b"h", b"e"),
    (b"he", b"ll"),
    (b"hell", b"o"),
    ("Ġ".encode(), b"w"),
    (b"o", b"r"),
    (b"or", b"l"),
    (b"orl", b"d"),
    ("Ġw".encode(), b"orld"),
]
new_tokens = [
    b"ll", b"he", b"hell", b"hello",          # 256..259
    "Ġw".encode(), b"or", b"orl", b"orld",    # 260..263
    "Ġworld".encode(),                        # 264
    b"<|bos|>", b"<|eos|>",                   # 265, 266
]
tokens += new_tokens
merge_strs = [l + b" " + r for (l, r) in merges]
BOS, EOS = 265, 266

# --- tensors
T_F32_NAME = b"test.f32"      # dims [4,2] = 8 elems
T_F32_DIMS = [4, 2]
T_F32_DATA = struct.pack("<8f", 0.5, -1.0, 2.0, 3.25, -0.125, 4.0, 7.5, -8.0)
T_Q4_NAME = b"test.q4_0"      # dims [32] = one block
T_Q4_DIMS = [32]
# one q4_0 block: fp16 scale 2.0 (0x4000), quads lo nibble = i, hi = 15-i
# (distinct values so lo/hi nibble order is actually exercised)
qs = bytes(((15 - i) << 4) | (i & 0xF) for i in range(16))
T_Q4_DATA = struct.pack("<H", 0x4000) + qs

def s(v): return struct.pack("<Q", len(v)) + v

def kv(key, vtype, payload):
    return s(key) + struct.pack("<I", vtype) + payload

def str_val(v): return s(v)
def arr_str(vals): return struct.pack("<I", 8) + struct.pack("<Q", len(vals)) + b"".join(s(v) for v in vals)

meta = b"".join([
    kv(b"general.architecture", 8, str_val(b"tinybpe")),
    kv(b"general.alignment", 4, struct.pack("<I", ALIGN)),
    kv(b"tinybpe.context_length", 4, struct.pack("<I", 64)),
    kv(b"tinybpe.embedding_length", 4, struct.pack("<I", 8)),
    kv(b"tinybpe.block_count", 4, struct.pack("<I", 2)),
    kv(b"tokenizer.ggml.model", 8, str_val(b"gpt2")),
    kv(b"tokenizer.ggml.pre", 8, str_val(b"gpt2")),
    kv(b"tokenizer.ggml.tokens", 9, arr_str(tokens)),
    kv(b"tokenizer.ggml.merges", 9, arr_str(merge_strs)),
    kv(b"tokenizer.ggml.bos_token_id", 4, struct.pack("<I", BOS)),
    kv(b"tokenizer.ggml.eos_token_id", 4, struct.pack("<I", EOS)),
])

# tensor info: name, n_dims, dims(u64 each, innermost first), gtype u32, offset u64
def tinfo(name, dims, gtype, off):
    out = s(name) + struct.pack("<I", len(dims))
    for d in dims:
        out += struct.pack("<Q", d)
    return out + struct.pack("<I", gtype) + struct.pack("<Q", off)

def align_up(x, a): return (x + a - 1) // a * a

header_len = 24 + len(meta)
# tensor infos: q4_0 second, its offset = align(len(f32 data))
off_f32 = 0
off_q4 = align_up(len(T_F32_DATA), ALIGN)
infos = tinfo(T_F32_NAME, T_F32_DIMS, 0, off_f32) + tinfo(T_Q4_NAME, T_Q4_DIMS, 2, off_q4)
data_start = align_up(header_len + len(infos), ALIGN)

out = struct.pack("<IIQQ", 0x46554747, 3, 2, 11)
out += meta + infos
out += b"\x00" * (data_start - len(out))
out += T_F32_DATA
out += b"\x00" * (off_q4 - len(T_F32_DATA))
out += T_Q4_DATA

with open(OUT, "wb") as f:
    f.write(out)
print(f"wrote {OUT}: {len(out)} bytes, {len(tokens)} tokens, {len(merge_strs)} merges")
