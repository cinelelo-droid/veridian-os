#!/usr/bin/env python3
"""Regenerate fixtures/tiny-llama.gguf deterministically (stdlib only).

The fixture is a real GGUF v3 llama-arch model small enough to ride inside
assistant.elf for the vfs-absent profile (the G3 lane stages only
registry.elf + assistant.elf — there is no vfs door to pull weights
through). It carries everything `GgufModel::load` + the SPM tokenizer leg
require on a real load:

  * general.architecture=llama, general.alignment=32, general.name
  * llama.{embedding_length,block_count,attention.head_count,
    attention.head_count_kv,feed_forward_length,context_length}
  * tokenizer.ggml.{model=llama,tokens,scores,token_type,bos_token_id,
    eos_token_id} — SPM shape (no merges array), 256 `<0xNN>` byte-fallback
    pieces + `▁` + BOS + EOS controls
  * per-layer attn/ffn norms, wq/wk/wv/wo, gate/up/down + token_embd +
    output_norm + output.weight — all F32

Weights are deterministic SplitMix64 uniforms, with three pins that make
greedy decode land on the byte token for 'A' every step and never on EOS
(emitted=0 would reply DONE, not TOKEN, and fail the evidence legs):
  * token_embd dim0 = +1.0 for every token — the residual stream keeps
    hidden[0] ≈ +1 regardless of prompt or KV depth;
  * output.weight row `<0x41>` = +1·e₀ — logit_A = hidden[0] > 0;
  * output.weight row EOS = −1·e₀ — logit_eos = −hidden[0] < 0.
All other output rows are zero; norm gammas are 1.0; attention/FFN deltas
stay ≤ ~0.1 against a +1 residual, so the sign of hidden[0] cannot flip.
"""
import struct, sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "tiny-llama.gguf"
ALIGN = 32

# --- model dims (the smallest honest llama shape) -----------------------
DIM = 32          # embedding_length
LAYERS = 1        # block_count
N_HEADS = 2       # attention.head_count
KV_HEADS = 1      # attention.head_count_kv  (GQA arm: kv < n_heads)
HEAD_DIM = DIM // N_HEADS
HIDDEN = 48       # feed_forward_length
CTX = 128         # context_length

# --- vocab: 256 byte pieces + ▁ + bos + eos -----------------------------
def byte_tok(b):
    return b"<0x%02X>" % b

SPICE = "▁".encode("utf-8")   # U+2581, the SentencePiece space marker
BOS_ID, EOS_ID = 257, 258
VOCAB = 259

tokens = [byte_tok(b) for b in range(256)] + [SPICE, b"<|bos|>", b"<|eos|>"]
NORMAL, CONTROL, BYTE = 1, 3, 6
token_types = [BYTE] * 256 + [NORMAL, CONTROL, CONTROL]
scores = [0.0] * VOCAB

# --- deterministic weights ----------------------------------------------
def fill_f32(n, seed, lo=-0.03, hi=0.03):
    """SplitMix64 → f32 in [lo, hi)."""
    out = bytearray()
    x = seed
    for _ in range(n):
        x = (x + 0x9E3779B97F4A7C15) & 0xFFFFFFFFFFFFFFFF
        z = x
        z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9 & 0xFFFFFFFFFFFFFFFF
        z = (z ^ (z >> 27)) * 0x94D049BB133111EB & 0xFFFFFFFFFFFFFFFF
        z = z ^ (z >> 31)
        v = ((z >> 40) / float(1 << 24)) * (hi - lo) + lo
        out += struct.pack("<f", v)
    return bytes(out)

T = []  # (name, dims, data)

def t(name, dims, seed, lo=-0.03, hi=0.03):
    n = 1
    for d in dims:
        n *= d
    T.append((name, dims, fill_f32(n, seed, lo, hi)))

def norm_gamma(n):
    return struct.pack("<%df" % n, *([1.0] * n))

# token_embd: small random values, but dim0 pinned +1.0 for every token —
# the residual stream then carries hidden[0] ≈ +1 through the forward.
embd = bytearray(fill_f32(DIM * VOCAB, 0xA5515E_0001))
for tok in range(VOCAB):
    embd[tok * DIM * 4 : tok * DIM * 4 + 4] = struct.pack("<f", 1.0)
T.append(("token_embd.weight", [DIM, VOCAB], bytes(embd)))

for l in range(LAYERS):
    T.append((f"blk.{l}.attn_norm.weight", [DIM], norm_gamma(DIM)))
    t(f"blk.{l}.attn_q.weight", [DIM, N_HEADS * HEAD_DIM], 0xA5515E_0200 + l)
    t(f"blk.{l}.attn_k.weight", [DIM, KV_HEADS * HEAD_DIM], 0xA5515E_0300 + l)
    t(f"blk.{l}.attn_v.weight", [DIM, KV_HEADS * HEAD_DIM], 0xA5515E_0400 + l)
    t(f"blk.{l}.attn_output.weight", [N_HEADS * HEAD_DIM, DIM], 0xA5515E_0500 + l)
    T.append((f"blk.{l}.ffn_norm.weight", [DIM], norm_gamma(DIM)))
    t(f"blk.{l}.ffn_gate.weight", [DIM, HIDDEN], 0xA5515E_0700 + l)
    t(f"blk.{l}.ffn_up.weight", [DIM, HIDDEN], 0xA5515E_0800 + l)
    t(f"blk.{l}.ffn_down.weight", [HIDDEN, DIM], 0xA5515E_0900 + l)
T.append(("output_norm.weight", [DIM], norm_gamma(DIM)))

# output.weight: row 'A' (byte token <0x41> = id 65) gets +1·e₀, EOS gets
# −1·e₀, every other row is zero — argmax = A whenever hidden[0] > 0.
A_ID = 0x41
out_rows = []
for r in range(VOCAB):
    row = [0.0] * DIM
    if r == A_ID:
        row[0] = 1.0
    elif r == EOS_ID:
        row[0] = -1.0
    out_rows.append(struct.pack("<%df" % DIM, *row))
T.append(("output.weight", [DIM, VOCAB], b"".join(out_rows)))

# --- serialization (GGUF v3, same layout as make_tiny_bpe_gguf.py) ------
def s(v):
    if isinstance(v, str):
        v = v.encode()
    return struct.pack("<Q", len(v)) + v

def kv(key, vtype, payload):
    return s(key) + struct.pack("<I", vtype) + payload

def str_val(v):
    return s(v)

def arr(elem_type, vals):
    return struct.pack("<I", elem_type) + struct.pack("<Q", len(vals)) + b"".join(vals)

def arr_str(vals):
    return arr(8, [s(v) for v in vals])

def arr_f32(vals):
    return arr(6, [struct.pack("<f", v) for v in vals])

def arr_i32(vals):
    return arr(5, [struct.pack("<i", v) for v in vals])

meta = b"".join([
    kv(b"general.architecture", 8, str_val(b"llama")),
    kv(b"general.name", 8, str_val(b"tinyllama-g3")),
    kv(b"general.alignment", 4, struct.pack("<I", ALIGN)),
    kv(b"llama.embedding_length", 4, struct.pack("<I", DIM)),
    kv(b"llama.block_count", 4, struct.pack("<I", LAYERS)),
    kv(b"llama.attention.head_count", 4, struct.pack("<I", N_HEADS)),
    kv(b"llama.attention.head_count_kv", 4, struct.pack("<I", KV_HEADS)),
    kv(b"llama.feed_forward_length", 4, struct.pack("<I", HIDDEN)),
    kv(b"llama.context_length", 4, struct.pack("<I", CTX)),
    kv(b"tokenizer.ggml.model", 8, str_val(b"llama")),
    kv(b"tokenizer.ggml.tokens", 9, arr_str(tokens)),
    kv(b"tokenizer.ggml.scores", 9, arr_f32(scores)),
    kv(b"tokenizer.ggml.token_type", 9, arr_i32(token_types)),
    kv(b"tokenizer.ggml.bos_token_id", 4, struct.pack("<I", BOS_ID)),
    kv(b"tokenizer.ggml.eos_token_id", 4, struct.pack("<I", EOS_ID)),
])

def tinfo(name, dims, gtype, off):
    out = s(name) + struct.pack("<I", len(dims))
    for d in dims:
        out += struct.pack("<Q", d)
    return out + struct.pack("<I", gtype) + struct.pack("<Q", off)

def align_up(x, a):
    return (x + a - 1) // a * a

# tensor data offsets run back-to-back, each 32-aligned
offs = []
acc = 0
for name, dims, data in T:
    offs.append(acc)
    acc = align_up(acc + len(data), ALIGN)

infos = b"".join(tinfo(name, dims, 0, off) for (name, dims, _), off in zip(T, offs))
header_len = 24 + len(meta)
data_start = align_up(header_len + len(infos), ALIGN)

# header: magic, version, tensor_count, kv_count
kv_count = 15
out = struct.pack("<IIQQ", 0x46554747, 3, len(T), kv_count)
out += meta + infos
out += b"\x00" * (data_start - len(out))
for (name, dims, data), off in zip(T, offs):
    blob_start = data_start + off
    assert len(out) == blob_start, (len(out), blob_start, name)
    out += data
    out += b"\x00" * (align_up(off + len(data), ALIGN) - (off + len(data)))

with open(OUT, "wb") as f:
    f.write(out)
print(f"wrote {OUT}: {len(out)} bytes, {len(T)} tensors, vocab {VOCAB}, "
      f"dim {DIM}, layers {LAYERS}, heads {N_HEADS}/{KV_HEADS}, ctx {CTX}")
