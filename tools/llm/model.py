"""Tiny Llama-variant used to produce the demo VDLM checkpoint.

This is training-side code only; inference is implemented independently in
Rust (crates/veridian-llm) and NumPy (refimpl.py).
"""

from __future__ import annotations

from dataclasses import dataclass

import torch
import torch.nn as nn
import torch.nn.functional as F


@dataclass
class LlamaConfig:
    vocab_size: int
    d_model: int = 128
    n_layers: int = 4
    n_heads: int = 4
    n_kv_heads: int = 2
    head_dim: int = 32
    ffn_dim: int = 256
    context_len: int = 256
    rope_theta: float = 10000.0
    rms_eps: float = 1e-5

    @property
    def q_dim(self) -> int:
        return self.n_heads * self.head_dim

    @property
    def kv_dim(self) -> int:
        return self.n_kv_heads * self.head_dim


class RMSNorm(nn.Module):
    def __init__(self, d: int, eps: float):
        super().__init__()
        self.weight = nn.Parameter(torch.ones(d))
        self.eps = eps

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        mean = x.pow(2).mean(dim=-1, keepdim=True)
        inv = torch.rsqrt(mean + self.eps)
        return x * inv * self.weight


class Attention(nn.Module):
    def __init__(self, cfg: LlamaConfig):
        super().__init__()
        self.cfg = cfg
        self.q_proj = nn.Linear(cfg.d_model, cfg.q_dim, bias=False)
        self.k_proj = nn.Linear(cfg.d_model, cfg.kv_dim, bias=False)
        self.v_proj = nn.Linear(cfg.d_model, cfg.kv_dim, bias=False)
        self.o_proj = nn.Linear(cfg.q_dim, cfg.d_model, bias=False)
        half = cfg.head_dim // 2
        idx = torch.arange(half, dtype=torch.float32)
        inv_freq = 1.0 / (cfg.rope_theta ** (2.0 * idx / cfg.head_dim))
        pos = torch.arange(cfg.context_len, dtype=torch.float32)
        angles = pos[:, None] * inv_freq[None, :]
        self.register_buffer("cos", torch.cos(angles), persistent=False)
        self.register_buffer("sin", torch.sin(angles), persistent=False)

    def _rope(self, x: torch.Tensor, offset: int = 0) -> torch.Tensor:
        # x: [B, T, H, D]
        t = x.shape[1]
        cos = self.cos[offset : offset + t][None, :, None, :]
        sin = self.sin[offset : offset + t][None, :, None, :]
        half = x.shape[-1] // 2
        x1 = x[..., :half]
        x2 = x[..., half:]
        return torch.cat([x1 * cos - x2 * sin, x2 * cos + x1 * sin], dim=-1)

    def forward(self, x: torch.Tensor, offset: int = 0) -> torch.Tensor:
        b, t, _ = x.shape
        cfg = self.cfg
        q = self.q_proj(x).view(b, t, cfg.n_heads, cfg.head_dim)
        k = self.k_proj(x).view(b, t, cfg.n_kv_heads, cfg.head_dim)
        v = self.v_proj(x).view(b, t, cfg.n_kv_heads, cfg.head_dim)
        q = self._rope(q, offset).transpose(1, 2)  # [B,H,T,D]
        k = self._rope(k, offset).transpose(1, 2)  # [B,KV,T,D]
        v = v.transpose(1, 2)
        group = cfg.n_heads // cfg.n_kv_heads
        k = k.repeat_interleave(group, dim=1)
        v = v.repeat_interleave(group, dim=1)
        scores = (q @ k.transpose(-2, -1)) / (cfg.head_dim ** 0.5)
        mask = torch.triu(torch.ones(t, t, dtype=torch.bool, device=x.device), diagonal=1)
        scores = scores.masked_fill(mask, float("-inf"))
        probs = torch.softmax(scores, dim=-1)
        out = (probs @ v).transpose(1, 2).reshape(b, t, cfg.q_dim)
        return self.o_proj(out)


class MLP(nn.Module):
    def __init__(self, cfg: LlamaConfig):
        super().__init__()
        self.gate_proj = nn.Linear(cfg.d_model, cfg.ffn_dim, bias=False)
        self.up_proj = nn.Linear(cfg.d_model, cfg.ffn_dim, bias=False)
        self.down_proj = nn.Linear(cfg.ffn_dim, cfg.d_model, bias=False)

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        return self.down_proj(F.silu(self.gate_proj(x)) * self.up_proj(x))


class Block(nn.Module):
    def __init__(self, cfg: LlamaConfig):
        super().__init__()
        self.attn_norm = RMSNorm(cfg.d_model, cfg.rms_eps)
        self.attn = Attention(cfg)
        self.ffn_norm = RMSNorm(cfg.d_model, cfg.rms_eps)
        self.mlp = MLP(cfg)

    def forward(self, x: torch.Tensor, offset: int = 0) -> torch.Tensor:
        x = x + self.attn(self.attn_norm(x), offset)
        x = x + self.mlp(self.ffn_norm(x))
        return x


class TinyLlama(nn.Module):
    def __init__(self, cfg: LlamaConfig):
        super().__init__()
        self.cfg = cfg
        self.embed = nn.Embedding(cfg.vocab_size, cfg.d_model)
        self.layers = nn.ModuleList([Block(cfg) for _ in range(cfg.n_layers)])
        self.norm = RMSNorm(cfg.d_model, cfg.rms_eps)
        self.apply(self._init)
        self.embed.weight.data.normal_(0, 0.02)

    @staticmethod
    def _init(module: nn.Module) -> None:
        if isinstance(module, nn.Linear):
            nn.init.normal_(module.weight, mean=0.0, std=0.02)

    def forward(self, tokens: torch.Tensor, offset: int = 0) -> torch.Tensor:
        x = self.embed(tokens)
        for layer in self.layers:
            x = layer(x, offset)
        x = self.norm(x)
        return x @ self.embed.weight.T

    def loss(self, x: torch.Tensor, y: torch.Tensor) -> torch.Tensor:
        logits = self.forward(x)
        return F.cross_entropy(logits.reshape(-1, logits.shape[-1]), y.reshape(-1))


def state_dict_to_vdlm(model: TinyLlama) -> dict[str, torch.Tensor]:
    cfg = model.cfg
    weights: dict[str, torch.Tensor] = {
        "tok_embed": model.embed.weight.detach().cpu(),
        "final_norm": model.norm.weight.detach().cpu(),
    }
    for i, layer in enumerate(model.layers):
        p = f"l{i}."
        weights[p + "attn_norm"] = layer.attn_norm.weight.detach().cpu()
        weights[p + "q_proj"] = layer.attn.q_proj.weight.detach().cpu()
        weights[p + "k_proj"] = layer.attn.k_proj.weight.detach().cpu()
        weights[p + "v_proj"] = layer.attn.v_proj.weight.detach().cpu()
        weights[p + "o_proj"] = layer.attn.o_proj.weight.detach().cpu()
        weights[p + "ffn_norm"] = layer.ffn_norm.weight.detach().cpu()
        weights[p + "gate_proj"] = layer.mlp.gate_proj.weight.detach().cpu()
        weights[p + "up_proj"] = layer.mlp.up_proj.weight.detach().cpu()
        weights[p + "down_proj"] = layer.mlp.down_proj.weight.detach().cpu()
    return weights


def vdlm_config(cfg: LlamaConfig) -> "object":
    from . import vdlm

    return vdlm.Config(
        n_layers=cfg.n_layers,
        d_model=cfg.d_model,
        n_heads=cfg.n_heads,
        n_kv_heads=cfg.n_kv_heads,
        head_dim=cfg.head_dim,
        ffn_dim=cfg.ffn_dim,
        vocab_size=cfg.vocab_size,
        context_len=cfg.context_len,
        rope_theta=cfg.rope_theta,
        rms_eps=cfg.rms_eps,
        int4_group_size=32,
        tied_embeddings=True,
    )
