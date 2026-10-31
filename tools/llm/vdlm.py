"""VDLM v1 checkpoint writer/reader for the VeridianOS LLM engine.

The layout is normative and mirrored by crates/veridian-llm/src/format.rs.
All arithmetic is checked before writing; the loader re-checks everything.
"""

from __future__ import annotations

import hashlib
import struct
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

from . import bpe

MAGIC = b"VDLM0001"
VERSION = 1
ARCH = 1
HEADER_LEN = 128
TRAILER_LEN = 32
ENTRY_LEN = 96
NAME_LEN = 32
FLAG_TIED = 1

DTYPE_F32 = 0
DTYPE_INT4 = 1

MAX_LAYERS = 32
MAX_D_MODEL = 512
MAX_FFN = 2048
MAX_VOCAB = 16384
MAX_CONTEXT = 4096
MAX_MODEL_BYTES = 64 * 1024 * 1024


@dataclass
class Config:
    n_layers: int
    d_model: int
    n_heads: int
    n_kv_heads: int
    head_dim: int
    ffn_dim: int
    vocab_size: int
    context_len: int
    rope_theta: float = 10000.0
    rms_eps: float = 1e-5
    bos_id: int = 0
    eos_id: int = 1
    pad_id: int = 0xFFFFFFFF
    int4_group_size: int = 0
    tied_embeddings: bool = True
    arch: int = ARCH
    version: int = VERSION

    def validate(self) -> None:
        if not (1 <= self.n_layers <= MAX_LAYERS):
            raise ValueError("n_layers out of range")
        if not (1 <= self.d_model <= MAX_D_MODEL):
            raise ValueError("d_model out of range")
        if self.n_heads <= 0 or self.n_kv_heads <= 0:
            raise ValueError("heads must be positive")
        if self.n_heads % self.n_kv_heads:
            raise ValueError("n_heads must be divisible by n_kv_heads")
        if self.head_dim <= 0 or self.head_dim % 2:
            raise ValueError("head_dim must be positive and even")
        if self.n_heads * self.head_dim != self.d_model:
            raise ValueError("n_heads*head_dim must equal d_model")
        if not (1 <= self.ffn_dim <= MAX_FFN):
            raise ValueError("ffn_dim out of range")
        if not (258 <= self.vocab_size <= MAX_VOCAB):
            raise ValueError("vocab_size out of range")
        if not (1 <= self.context_len <= MAX_CONTEXT):
            raise ValueError("context_len out of range")
        if not np.isfinite(self.rope_theta) or self.rope_theta <= 0:
            raise ValueError("rope_theta invalid")
        if not np.isfinite(self.rms_eps) or self.rms_eps <= 0:
            raise ValueError("rms_eps invalid")
        if (self.bos_id, self.eos_id) != (0, 1):
            raise ValueError("architecture v1 requires bos=0/eos=1")
        if self.pad_id != 0xFFFFFFFF and self.pad_id >= self.vocab_size:
            raise ValueError("pad_id out of range")
        if self.int4_group_size != 0 and (
            self.int4_group_size < 2
            or self.int4_group_size > self.d_model
            or self.d_model % self.int4_group_size != 0
        ):
            raise ValueError("int4_group_size out of range")
        if self.version != VERSION or self.arch != ARCH:
            raise ValueError("unsupported format/arch")

    @property
    def q_dim(self) -> int:
        return self.n_heads * self.head_dim

    @property
    def kv_dim(self) -> int:
        return self.n_kv_heads * self.head_dim

    @property
    def group_size(self) -> int:
        return self.n_heads // self.n_kv_heads

    def expected_tensor_count(self) -> int:
        return 2 + self.n_layers * 9 + (0 if self.tied_embeddings else 1)


@dataclass
class Tensor:
    name: str
    dtype: int
    dims: tuple[int, ...]
    data: bytes
    scales: bytes | None = None


def f32_tensor(name: str, array: np.ndarray) -> Tensor:
    arr = np.ascontiguousarray(array, dtype="<f4")
    return Tensor(name=name, dtype=DTYPE_F32, dims=tuple(int(x) for x in arr.shape), data=arr.tobytes())


def round_ties_away(x: np.ndarray) -> np.ndarray:
    return np.where(x >= 0, np.floor(x + 0.5), np.ceil(x - 0.5)).astype(np.int32)


def quantize_grouped(weight: np.ndarray, group_size: int) -> tuple[bytes, np.ndarray]:
    """Symmetric INT4 with per-group scales, layout `scales[out, groups]`."""
    w = np.ascontiguousarray(weight, dtype=np.float32)
    if w.ndim != 2:
        raise ValueError("INT4 weight must be 2-D [out, in]")
    out, k = w.shape
    groups = 1 if group_size == 0 else (k + group_size - 1) // group_size
    scales = np.ones((out, groups), dtype=np.float32)
    packed = np.zeros((out, (k + 1) // 2), dtype=np.uint8)
    for row in range(out):
        for group in range(groups):
            start = 0 if group_size == 0 else group * group_size
            end = k if group_size == 0 else min(start + group_size, k)
            if start >= end:
                scales[row, group] = np.float32(1.0)
                continue
            max_abs = float(np.max(np.abs(w[row, start:end])))
            scale = np.float32(1.0) if max_abs == 0.0 else np.float32(max_abs / 7.0)
            scales[row, group] = scale
            q = np.clip(round_ties_away(w[row, start:end] / scale), -8, 7).astype(np.int8)
            for j, value in enumerate(q):
                idx = start + j
                nibble = int(value) & 0x0F
                if idx % 2 == 0:
                    packed[row, idx // 2] |= nibble
                else:
                    packed[row, idx // 2] |= nibble << 4
    return packed.tobytes(), scales.reshape(-1)


def int4_tensor(name: str, weight: np.ndarray, group_size: int) -> Tensor:
    packed, scales = quantize_grouped(weight, group_size)
    return Tensor(
        name=name,
        dtype=DTYPE_INT4,
        dims=(int(weight.shape[0]), int(weight.shape[1])),
        data=packed,
        scales=np.ascontiguousarray(scales, dtype="<f4").tobytes(),
    )


def _align(value: int, alignment: int) -> int:
    return (value + alignment - 1) & ~(alignment - 1)


def _pack_entry(base: int, t: Tensor, data_off: int, scale_off: int) -> bytes:
    name = t.name.encode("ascii")
    if not (1 <= len(name) <= NAME_LEN - 1):
        raise ValueError(f"tensor name too long: {t.name}")
    if len(t.dims) not in (1, 2):
        raise ValueError("only 1-D and 2-D tensors are supported")
    dims = list(t.dims) + [0] * (4 - len(t.dims))
    buf = bytearray(ENTRY_LEN)
    buf[0 : len(name)] = name
    struct.pack_into("<II", buf, 32, t.dtype, len(t.dims))
    struct.pack_into("<4I", buf, 40, *dims)
    struct.pack_into("<QQQQQ", buf, 56, data_off, len(t.data), scale_off, len(t.scales or b""), 0)
    return bytes(buf)


def write_vdlm(
    path: str | Path,
    cfg: Config,
    tensors: list[Tensor],
    tokens: list[bytes],
    merges: list[tuple[int, int]],
) -> str:
    cfg.validate()
    if cfg.vocab_size != len(tokens):
        raise ValueError("config vocab does not match tokenizer")
    if len(tensors) != cfg.expected_tensor_count():
        raise ValueError(
            f"expected {cfg.expected_tensor_count()} tensors, got {len(tensors)}"
        )
    names = [t.name for t in tensors]
    if len(set(names)) != len(names):
        raise ValueError("duplicate tensor names")

    tok_section = bpe.tokenizer_section(tokens, merges)
    table_off = HEADER_LEN
    table_len = len(tensors) * ENTRY_LEN
    tok_off = table_off + table_len
    data_off = _align(tok_off + len(tok_section), 32)

    offsets: list[tuple[int, int]] = []
    cursor = data_off
    for t in tensors:
        data_at = _align(cursor, 32)
        cursor = data_at + len(t.data)
        scale_at = 0
        if t.dtype == DTYPE_INT4:
            scale_at = _align(cursor, 4)
            cursor = scale_at + len(t.scales or b"")
        offsets.append((data_at, scale_at))
    file_len = cursor + TRAILER_LEN
    if file_len > MAX_MODEL_BYTES:
        raise ValueError("checkpoint exceeds MAX_MODEL_BYTES")

    table = b"".join(
        _pack_entry(i, t, offsets[i][0], offsets[i][1]) for i, t in enumerate(tensors)
    )

    header = bytearray(HEADER_LEN)
    header[0:8] = MAGIC
    struct.pack_into("<III", header, 8, cfg.version, cfg.arch, FLAG_TIED if cfg.tied_embeddings else 0)
    struct.pack_into(
        "<8I",
        header,
        20,
        cfg.n_layers,
        cfg.d_model,
        cfg.n_heads,
        cfg.n_kv_heads,
        cfg.head_dim,
        cfg.ffn_dim,
        cfg.vocab_size,
        cfg.context_len,
    )
    struct.pack_into("<ff", header, 52, cfg.rope_theta, cfg.rms_eps)
    struct.pack_into("<III", header, 60, cfg.bos_id, cfg.eos_id, cfg.pad_id)
    struct.pack_into("<II", header, 72, len(tensors), cfg.int4_group_size)
    struct.pack_into(
        "<6Q",
        header,
        80,
        table_off,
        tok_off,
        data_off,
        len(tok_section),
        file_len,
        0,
    )

    out = bytearray(file_len)
    out[0:HEADER_LEN] = header
    out[table_off : table_off + table_len] = table
    out[tok_off : tok_off + len(tok_section)] = tok_section
    for t, (data_at, scale_at) in zip(tensors, offsets):
        out[data_at : data_at + len(t.data)] = t.data
        if t.dtype == DTYPE_INT4:
            out[scale_at : scale_at + len(t.scales or b"")] = t.scales or b""
    digest = hashlib.sha256(out[:-TRAILER_LEN]).digest()
    out[-TRAILER_LEN:] = digest
    Path(path).write_bytes(out)
    return digest.hex()


@dataclass
class LoadedModel:
    cfg: Config
    tensors: dict[str, np.ndarray]
    int4_names: set[str]
    tokens: list[bytes]
    merges: list[tuple[int, int]]
    sha256: str
    raw: bytes = field(repr=False, default=b"")


def _read_cfg(raw: bytes) -> Config:
    version, arch, flags = struct.unpack_from("<III", raw, 8)
    fields = struct.unpack_from("<8I", raw, 20)
    rope_theta, rms_eps = struct.unpack_from("<ff", raw, 52)
    bos, eos, pad = struct.unpack_from("<III", raw, 60)
    return Config(
        n_layers=fields[0],
        d_model=fields[1],
        n_heads=fields[2],
        n_kv_heads=fields[3],
        head_dim=fields[4],
        ffn_dim=fields[5],
        vocab_size=fields[6],
        context_len=fields[7],
        rope_theta=rope_theta,
        rms_eps=rms_eps,
        bos_id=bos,
        eos_id=eos,
        pad_id=pad,
        int4_group_size=struct.unpack_from("<I", raw, 76)[0],
        tied_embeddings=bool(flags & FLAG_TIED),
        arch=arch,
        version=version,
    )


def dequantize_int4(
    packed: bytes, scales: np.ndarray, n: int, k: int, group_size: int
) -> np.ndarray:
    p = np.frombuffer(packed, dtype=np.uint8)
    groups = 1 if group_size == 0 else (k + group_size - 1) // group_size
    if scales.size != n * groups:
        raise ValueError("INT4 scale count mismatch")
    out = np.empty((n, k), dtype=np.float32)
    for row in range(n):
        base = row * ((k + 1) // 2)
        for idx in range(k):
            group = 0 if group_size == 0 else idx // group_size
            scale = np.float32(scales[row * groups + group])
            byte = int(p[base + idx // 2])
            nibble = (byte & 0x0F) if idx % 2 == 0 else ((byte >> 4) & 0x0F)
            if nibble & 0x08:
                nibble -= 16
            out[row, idx] = np.float32(nibble) * scale
    return out


def read_vdlm(path: str | Path) -> LoadedModel:
    raw = Path(path).read_bytes()
    if len(raw) < HEADER_LEN + TRAILER_LEN:
        raise ValueError("checkpoint too short")
    if raw[0:8] != MAGIC:
        raise ValueError("bad magic")
    digest = hashlib.sha256(raw[:-TRAILER_LEN]).digest()
    if digest != raw[-TRAILER_LEN:]:
        raise ValueError("SHA-256 mismatch")
    cfg = _read_cfg(raw)
    cfg.validate()
    (
        table_off,
        tok_off,
        data_off,
        tok_len,
        file_len,
        _reserved,
    ) = struct.unpack_from("<6Q", raw, 80)
    if file_len != len(raw) or table_off != HEADER_LEN:
        raise ValueError("length/table mismatch")
    (tensor_count, _reserved32) = struct.unpack_from("<II", raw, 72)
    table_end = table_off + tensor_count * ENTRY_LEN
    tok_end = tok_off + tok_len
    if not (table_end <= tok_off and tok_end <= data_off <= len(raw) - TRAILER_LEN):
        raise ValueError("section overlap")
    tokens, merges = bpe.parse_tokenizer_section(raw[tok_off:tok_end])
    if len(tokens) != cfg.vocab_size:
        raise ValueError("vocab mismatch")

    tensors: dict[str, np.ndarray] = {}
    int4_names: set[str] = set()
    ranges: list[tuple[int, int]] = []
    for i in range(tensor_count):
        base = table_off + i * ENTRY_LEN
        name_raw = raw[base : base + NAME_LEN]
        name_end = name_raw.find(b"\x00")
        if name_end <= 0 or any(name_raw[name_end:]):
            raise ValueError("bad tensor name")
        name = name_raw[:name_end].decode("ascii")
        dtype, ndim = struct.unpack_from("<II", raw, base + 32)
        dims = struct.unpack_from("<4I", raw, base + 40)
        data_at, data_len, scale_at, scale_len, reserved = struct.unpack_from(
            "<QQQQQ", raw, base + 56
        )
        if reserved:
            raise ValueError("reserved tensor bits set")
        if data_at < data_off or data_at + data_len > len(raw) - TRAILER_LEN:
            raise ValueError(f"tensor range outside payload: {name}")
        if dtype == DTYPE_F32:
            arr = np.frombuffer(raw[data_at : data_at + data_len], dtype="<f4").copy()
            if ndim == 1:
                arr = arr.reshape(dims[0])
            else:
                arr = arr.reshape(dims[0], dims[1])
        elif dtype == DTYPE_INT4:
            scales = np.frombuffer(raw[scale_at : scale_at + scale_len], dtype="<f4").copy()
            arr = dequantize_int4(
                raw[data_at : data_at + data_len],
                scales,
                dims[0],
                dims[1],
                cfg.int4_group_size,
            )
            int4_names.add(name)
            ranges.append((scale_at, scale_at + scale_len))
        else:
            raise ValueError(f"bad dtype {dtype}")
        ranges.append((data_at, data_at + data_len))
        if name in tensors:
            raise ValueError(f"duplicate tensor {name}")
        tensors[name] = arr
    # pairwise overlap check
    for i in range(len(ranges)):
        for j in range(i + 1, len(ranges)):
            a, b = ranges[i], ranges[j]
            if a[0] < b[1] and b[0] < a[1]:
                raise ValueError("overlapping tensor ranges")
    expected = set(expected_names(cfg))
    if set(tensors) != expected:
        raise ValueError(
            f"tensor set mismatch missing={sorted(expected - set(tensors))} "
            f"extra={sorted(set(tensors) - expected)}"
        )
    d = cfg.d_model
    for layer in range(cfg.n_layers):
        for name, shape in {
            f"l{layer}.attn_norm": (d,),
            f"l{layer}.q_proj": (d, d),
            f"l{layer}.k_proj": (cfg.kv_dim, d),
            f"l{layer}.v_proj": (cfg.kv_dim, d),
            f"l{layer}.o_proj": (d, d),
            f"l{layer}.ffn_norm": (d,),
            f"l{layer}.gate_proj": (cfg.ffn_dim, d),
            f"l{layer}.up_proj": (cfg.ffn_dim, d),
            f"l{layer}.down_proj": (d, cfg.ffn_dim),
        }.items():
            if tensors[name].shape != shape:
                raise ValueError(f"shape mismatch for {name}")
    if tensors["tok_embed"].shape != (cfg.vocab_size, d):
        raise ValueError("tok_embed shape mismatch")
    if tensors["final_norm"].shape != (d,):
        raise ValueError("final_norm shape mismatch")
    if not cfg.tied_embeddings and tensors["lm_head"].shape != (cfg.vocab_size, d):
        raise ValueError("lm_head shape mismatch")
    return LoadedModel(
        cfg=cfg,
        tensors=tensors,
        int4_names=int4_names,
        tokens=tokens,
        merges=merges,
        sha256=digest.hex(),
        raw=raw,
    )


def expected_names(cfg: Config) -> list[str]:
    names = ["tok_embed"]
    for layer in range(cfg.n_layers):
        names.extend(
            [
                f"l{layer}.attn_norm",
                f"l{layer}.q_proj",
                f"l{layer}.k_proj",
                f"l{layer}.v_proj",
                f"l{layer}.o_proj",
                f"l{layer}.ffn_norm",
                f"l{layer}.gate_proj",
                f"l{layer}.up_proj",
                f"l{layer}.down_proj",
            ]
        )
    names.append("final_norm")
    if not cfg.tied_embeddings:
        names.append("lm_head")
    return names


def build_tensors(
    cfg: Config,
    weights: dict[str, np.ndarray],
    quantize: bool,
) -> list[Tensor]:
    """Turn a name->F32 array map into VDLM tensors in normative order."""
    expected = expected_names(cfg)
    if set(weights) != set(expected):
        missing = sorted(set(expected) - set(weights))
        extra = sorted(set(weights) - set(expected))
        raise ValueError(f"weight name mismatch missing={missing} extra={extra}")
    out: list[Tensor] = []
    for name in expected:
        arr = np.ascontiguousarray(weights[name], dtype=np.float32)
        if name == "tok_embed" or name == "final_norm" or name.endswith("_norm") or name == "lm_head":
            out.append(f32_tensor(name, arr))
        elif quantize:
            out.append(int4_tensor(name, arr, cfg.int4_group_size))
        else:
            out.append(f32_tensor(name, arr))
    return out
