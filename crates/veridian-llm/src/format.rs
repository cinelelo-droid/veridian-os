//! VDLM v1 checkpoint parsing and validation.
//!
//! The loader never trusts a length, offset, dimension or dtype before
//! checking it. Tensors are exposed as borrowed slices into the mapped
//! payload; no weight copy is performed on the target.

use alloc::vec::Vec;

use crate::error::LoadError;
use crate::sha256::Sha256;
use crate::tokenizer::Tokenizer;
use crate::util::{checked_add, checked_mul, try_vec, try_vec_default};

pub const VDLM_MAGIC: [u8; 8] = *b"VDLM0001";
pub const VDLM_VERSION: u32 = 1;
pub const ARCH_VERIDIAN_LLAMA1: u32 = 1;
pub const HEADER_LEN: usize = 128;
pub const TRAILER_LEN: usize = 32;
pub const TENSOR_ENTRY_LEN: usize = 96;
pub const TENSOR_NAME_LEN: usize = 32;

pub const MAX_LAYERS: usize = 32;
pub const MAX_D_MODEL: usize = 512;
pub const MAX_FFN: usize = 2048;
pub const MAX_VOCAB: usize = 16384;
pub const MAX_CONTEXT: usize = 4096;
pub const MAX_TENSORS: usize = 512;
pub const MAX_TOKEN_BYTES: usize = 32;
pub const MAX_MODEL_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TOKENIZER_BYTES: u64 = 4 * 1024 * 1024;

pub const FLAG_TIED_EMBEDDINGS: u32 = 1 << 0;
const KNOWN_FLAGS: u32 = FLAG_TIED_EMBEDDINGS;
const MAX_ABS_WEIGHT: f32 = 1.0e30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelConfig {
    pub n_layers: u32,
    pub d_model: u32,
    pub n_heads: u32,
    pub n_kv_heads: u32,
    pub head_dim: u32,
    pub ffn_dim: u32,
    pub vocab_size: u32,
    pub context_len: u32,
    pub rope_theta: f32,
    pub rms_eps: f32,
    pub bos_id: u32,
    pub eos_id: u32,
    pub pad_id: u32,
    pub int4_group_size: u32,
    pub tied_embeddings: bool,
}

impl ModelConfig {
    pub fn q_dim(&self) -> usize {
        self.n_heads as usize * self.head_dim as usize
    }

    pub fn kv_dim(&self) -> usize {
        self.n_kv_heads as usize * self.head_dim as usize
    }

    pub fn d(&self) -> usize {
        self.d_model as usize
    }

    pub fn ffn(&self) -> usize {
        self.ffn_dim as usize
    }

    pub fn vocab(&self) -> usize {
        self.vocab_size as usize
    }

    pub fn context(&self) -> usize {
        self.context_len as usize
    }

    pub fn group_size(&self) -> usize {
        (self.n_heads / self.n_kv_heads) as usize
    }

    pub fn expected_tensor_count(&self) -> usize {
        2 + self.n_layers as usize * 9 + if self.tied_embeddings { 0 } else { 1 }
    }

    pub fn validate(&self) -> Result<(), LoadError> {
        let d = self.d_model as u64;
        let layers = self.n_layers as u64;
        if layers == 0 || layers > MAX_LAYERS as u64 {
            return Err(LoadError::BadConfig {
                field: "n_layers",
                value: layers,
            });
        }
        if d == 0 || d > MAX_D_MODEL as u64 {
            return Err(LoadError::BadConfig {
                field: "d_model",
                value: d,
            });
        }
        if self.n_heads == 0 || self.n_kv_heads == 0 {
            return Err(LoadError::BadConfig {
                field: "n_heads/n_kv_heads",
                value: 0,
            });
        }
        if self.n_heads % self.n_kv_heads != 0 {
            return Err(LoadError::BadConfig {
                field: "n_heads % n_kv_heads",
                value: self.n_heads as u64,
            });
        }
        if self.head_dim == 0 || self.head_dim % 2 != 0 {
            return Err(LoadError::BadConfig {
                field: "head_dim",
                value: self.head_dim as u64,
            });
        }
        if self.n_heads as u64 * self.head_dim as u64 != d {
            return Err(LoadError::BadConfig {
                field: "n_heads*head_dim == d_model",
                value: self.n_heads as u64 * self.head_dim as u64,
            });
        }
        let ffn = self.ffn_dim as u64;
        if ffn == 0 || ffn > MAX_FFN as u64 {
            return Err(LoadError::BadConfig {
                field: "ffn_dim",
                value: ffn,
            });
        }
        let vocab = self.vocab_size as u64;
        if vocab < 258 || vocab > MAX_VOCAB as u64 {
            return Err(LoadError::BadConfig {
                field: "vocab_size",
                value: vocab,
            });
        }
        let context = self.context_len as u64;
        if context == 0 || context > MAX_CONTEXT as u64 {
            return Err(LoadError::BadConfig {
                field: "context_len",
                value: context,
            });
        }
        if !self.rope_theta.is_finite() || self.rope_theta <= 0.0 {
            return Err(LoadError::BadConfig {
                field: "rope_theta",
                value: self.rope_theta.to_bits() as u64,
            });
        }
        if !self.rms_eps.is_finite() || self.rms_eps <= 0.0 {
            return Err(LoadError::BadConfig {
                field: "rms_eps",
                value: self.rms_eps.to_bits() as u64,
            });
        }
        // Architecture v1 fixes the tokenizer layout: id 0 is BOS, id 1 is EOS.
        if self.bos_id != 0 || self.eos_id != 1 {
            return Err(LoadError::BadConfig {
                field: "bos_id/eos_id",
                value: self.bos_id as u64,
            });
        }
        if self.pad_id != u32::MAX && self.pad_id >= self.vocab_size {
            return Err(LoadError::BadConfig {
                field: "pad_id",
                value: self.pad_id as u64,
            });
        }
        if self.int4_group_size != 0
            && (self.int4_group_size < 2
                || self.int4_group_size > self.d_model
                || self.d_model % self.int4_group_size != 0)
        {
            return Err(LoadError::BadConfig {
                field: "int4_group_size",
                value: self.int4_group_size as u64,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DType {
    F32,
    Int4,
}

impl DType {
    fn from_u32(value: u32) -> Result<Self, LoadError> {
        match value {
            0 => Ok(Self::F32),
            1 => Ok(Self::Int4),
            _ => Err(LoadError::BadTable),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Weight<'a> {
    F32(&'a [f32]),
    /// Row-wise symmetric INT4. `group` is 0 for one scale per output row,
    /// or a group size whose scales are laid out `[out, groups]`.
    Int4 {
        packed: &'a [u8],
        scales: &'a [f32],
        group: u32,
    },
}

impl<'a> Weight<'a> {
    pub fn is_int4(&self) -> bool {
        matches!(self, Self::Int4 { .. })
    }
}

#[derive(Debug)]
pub struct LayerWeights<'a> {
    pub attn_norm: &'a [f32],
    pub q_proj: Weight<'a>,
    pub k_proj: Weight<'a>,
    pub v_proj: Weight<'a>,
    pub o_proj: Weight<'a>,
    pub ffn_norm: &'a [f32],
    pub gate_proj: Weight<'a>,
    pub up_proj: Weight<'a>,
    pub down_proj: Weight<'a>,
}

pub struct Model<'a> {
    pub config: ModelConfig,
    pub tokenizer: Tokenizer,
    pub tok_embed: &'a [f32],
    pub final_norm: &'a [f32],
    pub lm_head: &'a [f32],
    pub layers: Vec<LayerWeights<'a>>,
    pub rope_cos: Vec<f32>,
    pub rope_sin: Vec<f32>,
    pub sha256: [u8; 32],
    pub checkpoint_len: usize,
    pub quantized_linears: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Role {
    TokEmbed,
    FinalNorm,
    LmHead,
    AttnNorm(u32),
    QProj(u32),
    KProj(u32),
    VProj(u32),
    OProj(u32),
    FfnNorm(u32),
    GateProj(u32),
    UpProj(u32),
    DownProj(u32),
}

impl Role {
    fn label(self) -> &'static str {
        match self {
            Self::TokEmbed => "tok_embed",
            Self::FinalNorm => "final_norm",
            Self::LmHead => "lm_head",
            Self::AttnNorm(_) => "attn_norm",
            Self::QProj(_) => "q_proj",
            Self::KProj(_) => "k_proj",
            Self::VProj(_) => "v_proj",
            Self::OProj(_) => "o_proj",
            Self::FfnNorm(_) => "ffn_norm",
            Self::GateProj(_) => "gate_proj",
            Self::UpProj(_) => "up_proj",
            Self::DownProj(_) => "down_proj",
        }
    }

    fn layer(self) -> Option<u32> {
        match self {
            Self::AttnNorm(l)
            | Self::QProj(l)
            | Self::KProj(l)
            | Self::VProj(l)
            | Self::OProj(l)
            | Self::FfnNorm(l)
            | Self::GateProj(l)
            | Self::UpProj(l)
            | Self::DownProj(l) => Some(l),
            _ => None,
        }
    }
}

#[derive(Clone, Default)]
struct LayerBuilder<'a> {
    attn_norm: Option<&'a [f32]>,
    q_proj: Option<Weight<'a>>,
    k_proj: Option<Weight<'a>>,
    v_proj: Option<Weight<'a>>,
    o_proj: Option<Weight<'a>>,
    ffn_norm: Option<&'a [f32]>,
    gate_proj: Option<Weight<'a>>,
    up_proj: Option<Weight<'a>>,
    down_proj: Option<Weight<'a>>,
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, LoadError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(LoadError::TooShort)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, LoadError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(LoadError::TooShort)?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_f32(bytes: &[u8], offset: usize) -> Result<f32, LoadError> {
    Ok(f32::from_bits(read_u32(bytes, offset)?))
}

fn usize_from_u64(value: u64, what: &'static str) -> Result<usize, LoadError> {
    usize::try_from(value).map_err(|_| LoadError::Overflow { what })
}

fn parse_name(table: &[u8], index: usize) -> Result<&[u8], LoadError> {
    let start = index
        .checked_mul(TENSOR_ENTRY_LEN)
        .ok_or(LoadError::Overflow { what: "tensor table" })?;
    let raw = table
        .get(start..start + TENSOR_NAME_LEN)
        .ok_or(LoadError::BadTable)?;
    let end = raw.iter().position(|&b| b == 0).ok_or(LoadError::BadTensorName)?;
    if end == 0 {
        return Err(LoadError::BadTensorName);
    }
    if raw[end..].iter().any(|&b| b != 0) {
        return Err(LoadError::BadTensorName);
    }
    let name = &raw[..end];
    if !name.iter().all(|&b| (0x20..=0x7e).contains(&b)) {
        return Err(LoadError::BadTensorName);
    }
    Ok(name)
}

fn role_from_name(name: &[u8], layers: u32) -> Result<Role, LoadError> {
    match name {
        b"tok_embed" => return Ok(Role::TokEmbed),
        b"final_norm" => return Ok(Role::FinalNorm),
        b"lm_head" => return Ok(Role::LmHead),
        _ => {}
    }
    if name.first() != Some(&b'l') {
        return Err(LoadError::UnexpectedTensor);
    }
    let dot = name.iter().position(|&b| b == b'.').ok_or(LoadError::BadTensorName)?;
    if dot < 2 {
        return Err(LoadError::BadTensorName);
    }
    let mut layer = 0u32;
    for &b in &name[1..dot] {
        if !b.is_ascii_digit() {
            return Err(LoadError::BadTensorName);
        }
        layer = layer
            .checked_mul(10)
            .and_then(|v| v.checked_add((b - b'0') as u32))
            .ok_or(LoadError::BadTensorName)?;
    }
    if layer >= layers {
        return Err(LoadError::UnexpectedTensor);
    }
    let suffix = &name[dot + 1..];
    Ok(match suffix {
        b"attn_norm" => Role::AttnNorm(layer),
        b"q_proj" => Role::QProj(layer),
        b"k_proj" => Role::KProj(layer),
        b"v_proj" => Role::VProj(layer),
        b"o_proj" => Role::OProj(layer),
        b"ffn_norm" => Role::FfnNorm(layer),
        b"gate_proj" => Role::GateProj(layer),
        b"up_proj" => Role::UpProj(layer),
        b"down_proj" => Role::DownProj(layer),
        _ => return Err(LoadError::UnexpectedTensor),
    })
}

fn is_norm(role: Role) -> bool {
    matches!(role, Role::AttnNorm(_) | Role::FfnNorm(_) | Role::FinalNorm)
}

fn expected_dims(cfg: &ModelConfig, role: Role) -> Option<(usize, usize)> {
    let d = cfg.d();
    let vocab = cfg.vocab();
    match role {
        Role::TokEmbed | Role::LmHead => Some((vocab, d)),
        Role::QProj(_) | Role::OProj(_) => Some((d, d)),
        Role::KProj(_) | Role::VProj(_) => Some((cfg.kv_dim(), d)),
        Role::GateProj(_) | Role::UpProj(_) => Some((cfg.ffn(), d)),
        Role::DownProj(_) => Some((d, cfg.ffn())),
        Role::AttnNorm(_) | Role::FfnNorm(_) | Role::FinalNorm => None,
    }
}

fn f32_view<'a>(
    bytes: &'a [u8],
    offset: u64,
    len: u64,
    alignment: usize,
    label: &'static str,
    trailer_start: usize,
) -> Result<&'a [f32], LoadError> {
    if len == 0 || len % 4 != 0 {
        return Err(LoadError::BadRange { name: label });
    }
    let start = usize_from_u64(offset, label)?;
    let byte_len = usize_from_u64(len, label)?;
    let end = checked_add(start, byte_len).ok_or(LoadError::Overflow { what: label })?;
    if end > trailer_start {
        return Err(LoadError::BadRange { name: label });
    }
    let raw = bytes
        .get(start..end)
        .ok_or(LoadError::BadRange { name: label })?;
    // SAFETY: `raw` is in-bounds, `len` is a multiple of 4, and the pointer
    // alignment is checked here before forming an f32 slice.
    let ptr = raw.as_ptr();
    if (ptr as usize) % alignment != 0 {
        return Err(LoadError::Misaligned { name: label });
    }
    let slice = unsafe { core::slice::from_raw_parts(ptr.cast::<f32>(), byte_len / 4) };
    Ok(slice)
}

fn u8_view<'a>(
    bytes: &'a [u8],
    offset: u64,
    len: u64,
    alignment: usize,
    label: &'static str,
    trailer_start: usize,
) -> Result<&'a [u8], LoadError> {
    if len == 0 {
        return Err(LoadError::BadRange { name: label });
    }
    let start = usize_from_u64(offset, label)?;
    let byte_len = usize_from_u64(len, label)?;
    let end = checked_add(start, byte_len).ok_or(LoadError::Overflow { what: label })?;
    if end > trailer_start {
        return Err(LoadError::BadRange { name: label });
    }
    let raw = bytes
        .get(start..end)
        .ok_or(LoadError::BadRange { name: label })?;
    if (raw.as_ptr() as usize) % alignment != 0 {
        return Err(LoadError::Misaligned { name: label });
    }
    Ok(raw)
}

fn validate_finite(slice: &[f32], label: &'static str) -> Result<(), LoadError> {
    for &v in slice {
        if !v.is_finite() || v.abs() > MAX_ABS_WEIGHT {
            return Err(LoadError::NumericInvalid { name: label });
        }
    }
    Ok(())
}

fn validate_int4_scales(scales: &[f32], label: &'static str) -> Result<(), LoadError> {
    for &v in scales {
        if !v.is_finite() || v <= 0.0 || v > MAX_ABS_WEIGHT {
            return Err(LoadError::BadScale { name: label });
        }
    }
    Ok(())
}

fn ranges_overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

impl<'a> Model<'a> {
    pub fn load(payload: &'a [u8]) -> Result<Self, LoadError> {
        if payload.len() < HEADER_LEN + TRAILER_LEN {
            return Err(LoadError::TooShort);
        }
        if payload.get(0..8) != Some(&VDLM_MAGIC) {
            return Err(LoadError::BadMagic);
        }
        let version = read_u32(payload, 8)?;
        if version != VDLM_VERSION {
            return Err(LoadError::UnsupportedVersion { got: version });
        }
        let arch = read_u32(payload, 12)?;
        if arch != ARCH_VERIDIAN_LLAMA1 {
            return Err(LoadError::UnsupportedArch { got: arch });
        }
        let flags = read_u32(payload, 16)?;
        if flags & !KNOWN_FLAGS != 0 {
            return Err(LoadError::BadHeader { field: "flags" });
        }
        let tied_embeddings = flags & FLAG_TIED_EMBEDDINGS != 0;
        let int4_group_size = read_u32(payload, 76)?;

        let cfg = ModelConfig {
            n_layers: read_u32(payload, 20)?,
            d_model: read_u32(payload, 24)?,
            n_heads: read_u32(payload, 28)?,
            n_kv_heads: read_u32(payload, 32)?,
            head_dim: read_u32(payload, 36)?,
            ffn_dim: read_u32(payload, 40)?,
            vocab_size: read_u32(payload, 44)?,
            context_len: read_u32(payload, 48)?,
            rope_theta: read_f32(payload, 52)?,
            rms_eps: read_f32(payload, 56)?,
            bos_id: read_u32(payload, 60)?,
            eos_id: read_u32(payload, 64)?,
            pad_id: read_u32(payload, 68)?,
            int4_group_size,
            tied_embeddings,
        };
        cfg.validate()?;

        let tensor_count = read_u32(payload, 72)? as usize;
        let table_offset = read_u64(payload, 80)?;
        let tokenizer_offset = read_u64(payload, 88)?;
        let data_offset = read_u64(payload, 96)?;
        let tokenizer_len = read_u64(payload, 104)?;
        let file_len = read_u64(payload, 112)?;
        let reserved64 = read_u64(payload, 120)?;

        if reserved64 != 0 {
            return Err(LoadError::BadHeader { field: "reserved" });
        }
        if file_len > MAX_MODEL_BYTES {
            return Err(LoadError::FileTooLarge {
                len: file_len,
                max: MAX_MODEL_BYTES,
            });
        }
        if file_len != payload.len() as u64 {
            return Err(LoadError::BadFileLen {
                header: file_len,
                payload: payload.len(),
            });
        }
        if tokenizer_len > MAX_TOKENIZER_BYTES {
            return Err(LoadError::BadHeader {
                field: "tokenizer_len",
            });
        }
        if table_offset != HEADER_LEN as u64 {
            return Err(LoadError::BadTable);
        }
        if tensor_count == 0 || tensor_count > MAX_TENSORS {
            return Err(LoadError::BadTable);
        }
        let table_end = HEADER_LEN
            .checked_add(
                tensor_count
                    .checked_mul(TENSOR_ENTRY_LEN)
                    .ok_or(LoadError::Overflow {
                        what: "tensor table",
                    })?,
            )
            .ok_or(LoadError::Overflow {
                what: "tensor table",
            })?;
        let tok_start = usize_from_u64(tokenizer_offset, "tokenizer_offset")?;
        let tok_len = usize_from_u64(tokenizer_len, "tokenizer_len")?;
        let tok_end = checked_add(tok_start, tok_len).ok_or(LoadError::Overflow {
            what: "tokenizer",
        })?;
        let data_start = usize_from_u64(data_offset, "data_offset")?;
        let trailer_start = payload.len() - TRAILER_LEN;
        if tok_start < table_end || tok_end > data_start || data_start > trailer_start {
            return Err(LoadError::BadTable);
        }
        if data_start % 32 != 0 || tok_start % 8 != 0 {
            return Err(LoadError::BadHeader {
                field: "alignment",
            });
        }
        let table = payload
            .get(HEADER_LEN..table_end)
            .ok_or(LoadError::BadTable)?;

        // Names and range bookkeeping. O(n^2) is fine for the bounded
        // tensor count and keeps the loader allocation-free in this pass.
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        ranges
            .try_reserve_exact(tensor_count * 2)
            .map_err(|_| LoadError::OutOfMemory)?;
        for i in 0..tensor_count {
            let name_i = parse_name(table, i)?;
            for j in 0..i {
                if parse_name(table, j)? == name_i {
                    return Err(LoadError::DuplicateTensor);
                }
            }
            let base = i * TENSOR_ENTRY_LEN;
            let dtype = DType::from_u32(read_u32(table, base + 32)?)?;
            let ndim = read_u32(table, base + 36)?;
            let mut dims = [0u32; 4];
            for d in 0..4 {
                dims[d] = read_u32(table, base + 40 + d * 4)?;
            }
            let d_off = read_u64(table, base + 56)?;
            let d_len = read_u64(table, base + 64)?;
            let s_off = read_u64(table, base + 72)?;
            let s_len = read_u64(table, base + 80)?;
            let reserved = read_u64(table, base + 88)?;
            if reserved != 0 {
                return Err(LoadError::BadTable);
            }
            let role = role_from_name(name_i, cfg.n_layers)?;
            let label = role.label();

            // Structural dtype/dimension rules.
            if let Some((n, k)) = expected_dims(&cfg, role) {
                if ndim != 2 || dims[0] as usize != n || dims[1] as usize != k {
                    return Err(LoadError::BadDims { name: label });
                }
                let _ = checked_mul(n, k).ok_or(LoadError::Overflow { what: label })?;
                match dtype {
                    DType::F32 => {
                        let expected = checked_mul(n, k)
                            .and_then(|v| v.checked_mul(4))
                            .ok_or(LoadError::Overflow { what: label })?
                            as u64;
                        if d_len != expected || s_len != 0 {
                            return Err(LoadError::BadRange { name: label });
                        }
                    }
                    DType::Int4 => {
                        if is_norm(role) || role == Role::TokEmbed || role == Role::LmHead {
                            return Err(LoadError::BadDtype { name: label });
                        }
                        let expected = checked_mul(n, (k + 1) / 2)
                            .ok_or(LoadError::Overflow { what: label })?
                            as u64;
                        let group = if cfg.int4_group_size == 0 {
                            1
                        } else {
                            cfg.int4_group_size as usize
                        };
                        let groups = (k + group - 1) / group;
                        let expected_scales = checked_mul(n, groups)
                            .and_then(|v| v.checked_mul(4))
                            .ok_or(LoadError::Overflow { what: label })?
                            as u64;
                        if d_len != expected || s_len != expected_scales {
                            return Err(LoadError::BadRange { name: label });
                        }
                        if s_off == 0 {
                            return Err(LoadError::BadScale { name: label });
                        }
                    }
                }
            } else {
                if ndim != 1 || dims[0] as usize != cfg.d() {
                    return Err(LoadError::BadDims { name: label });
                }
                if dtype != DType::F32 {
                    return Err(LoadError::BadDtype { name: label });
                }
                let expected = (cfg.d() * 4) as u64;
                if d_len != expected || s_len != 0 {
                    return Err(LoadError::BadRange { name: label });
                }
            }

            let d_start = usize_from_u64(d_off, label)?;
            let d_end = checked_add(d_start, usize_from_u64(d_len, label)?)
                .ok_or(LoadError::Overflow { what: label })?;
            if d_start < data_start || d_end > trailer_start {
                return Err(LoadError::BadRange { name: label });
            }
            let required_align = match dtype {
                DType::F32 => 4,
                DType::Int4 => 8,
            };
            if d_start % required_align != 0 {
                return Err(LoadError::Misaligned { name: label });
            }
            let range = (d_start, d_end);
            for &other in &ranges {
                if ranges_overlap(range, other) {
                    return Err(LoadError::BadRange { name: label });
                }
            }
            ranges.push(range);

            if dtype == DType::Int4 {
                let s_start = usize_from_u64(s_off, label)?;
                let s_end = checked_add(s_start, usize_from_u64(s_len, label)?)
                    .ok_or(LoadError::Overflow { what: label })?;
                if s_start < data_start || s_end > trailer_start || s_start % 4 != 0 {
                    return Err(LoadError::BadRange { name: label });
                }
                let range = (s_start, s_end);
                for &other in &ranges {
                    if ranges_overlap(range, other) {
                        return Err(LoadError::BadRange { name: label });
                    }
                }
                ranges.push(range);
            }
        }

        let tokenizer_section = payload
            .get(tok_start..tok_end)
            .ok_or(LoadError::BadHeader {
                field: "tokenizer_offset",
            })?;
        let (tokenizer, consumed) =
            Tokenizer::parse(tokenizer_section, cfg.vocab_size, cfg.bos_id, cfg.eos_id)?;
        if consumed != tok_len {
            return Err(LoadError::BadVocab);
        }

        // Second pass: build typed views and assign every required role.
        let mut layers: Vec<LayerBuilder<'a>> = try_vec_default(cfg.n_layers as usize)
            .ok_or(LoadError::OutOfMemory)?;
        let mut tok_embed: Option<&'a [f32]> = None;
        let mut final_norm: Option<&'a [f32]> = None;
        let mut lm_head: Option<&'a [f32]> = None;
        let mut quantized_linears = 0usize;

        for i in 0..tensor_count {
            let name = parse_name(table, i)?;
            let role = role_from_name(name, cfg.n_layers)?;
            let base = i * TENSOR_ENTRY_LEN;
            let dtype = DType::from_u32(read_u32(table, base + 32)?)?;
            let d_off = read_u64(table, base + 56)?;
            let d_len = read_u64(table, base + 64)?;
            let s_off = read_u64(table, base + 72)?;
            let s_len = read_u64(table, base + 80)?;
            let label = role.label();

            let weight: Option<Weight<'a>> = if expected_dims(&cfg, role).is_some() {
                Some(match dtype {
                    DType::F32 => {
                        let slice = f32_view(payload, d_off, d_len, 4, label, trailer_start)?;
                        validate_finite(slice, label)?;
                        Weight::F32(slice)
                    }
                    DType::Int4 => {
                        let packed = u8_view(payload, d_off, d_len, 8, label, trailer_start)?;
                        let scales = f32_view(payload, s_off, s_len, 4, label, trailer_start)?;
                        validate_int4_scales(scales, label)?;
                        quantized_linears += 1;
                        Weight::Int4 {
                            packed,
                            scales,
                            group: cfg.int4_group_size,
                        }
                    }
                })
            } else {
                None
            };

            let norm: Option<&'a [f32]> = if expected_dims(&cfg, role).is_none() {
                let slice = f32_view(payload, d_off, d_len, 4, label, trailer_start)?;
                validate_finite(slice, label)?;
                Some(slice)
            } else {
                None
            };

            let layer_idx = role.layer().map(|v| v as usize);
            match role {
                Role::TokEmbed => {
                    let slice = match weight.ok_or(LoadError::BadTable)? {
                        Weight::F32(slice) => slice,
                        Weight::Int4 { .. } => return Err(LoadError::BadDtype { name: label }),
                    };
                    if tok_embed.replace(slice).is_some() {
                        return Err(LoadError::DuplicateTensor);
                    }
                }
                Role::FinalNorm => {
                    if final_norm.replace(norm.ok_or(LoadError::BadTable)?).is_some() {
                        return Err(LoadError::DuplicateTensor);
                    }
                }
                Role::LmHead => {
                    if cfg.tied_embeddings {
                        return Err(LoadError::UnexpectedTensor);
                    }
                    let slice = match weight.ok_or(LoadError::BadTable)? {
                        Weight::F32(slice) => slice,
                        Weight::Int4 { .. } => return Err(LoadError::BadDtype { name: label }),
                    };
                    if lm_head.replace(slice).is_some() {
                        return Err(LoadError::DuplicateTensor);
                    }
                }
                Role::AttnNorm(_) => {
                    let slot = &mut layers[layer_idx.unwrap()].attn_norm;
                    if slot.replace(norm.ok_or(LoadError::BadTable)?).is_some() {
                        return Err(LoadError::DuplicateTensor);
                    }
                }
                Role::FfnNorm(_) => {
                    let slot = &mut layers[layer_idx.unwrap()].ffn_norm;
                    if slot.replace(norm.ok_or(LoadError::BadTable)?).is_some() {
                        return Err(LoadError::DuplicateTensor);
                    }
                }
                Role::QProj(_) => assign_weight(&mut layers[layer_idx.unwrap()].q_proj, weight)?,
                Role::KProj(_) => assign_weight(&mut layers[layer_idx.unwrap()].k_proj, weight)?,
                Role::VProj(_) => assign_weight(&mut layers[layer_idx.unwrap()].v_proj, weight)?,
                Role::OProj(_) => assign_weight(&mut layers[layer_idx.unwrap()].o_proj, weight)?,
                Role::GateProj(_) => {
                    assign_weight(&mut layers[layer_idx.unwrap()].gate_proj, weight)?
                }
                Role::UpProj(_) => assign_weight(&mut layers[layer_idx.unwrap()].up_proj, weight)?,
                Role::DownProj(_) => {
                    assign_weight(&mut layers[layer_idx.unwrap()].down_proj, weight)?
                }
            }
        }

        let tok_embed = tok_embed.ok_or(LoadError::MissingTensor)?;
        let final_norm = final_norm.ok_or(LoadError::MissingTensor)?;
        let lm_head = if cfg.tied_embeddings {
            tok_embed
        } else {
            lm_head.ok_or(LoadError::MissingTensor)?
        };

        let mut built_layers: Vec<LayerWeights<'a>> = Vec::new();
        built_layers
            .try_reserve_exact(layers.len())
            .map_err(|_| LoadError::OutOfMemory)?;
        for layer in layers {
            built_layers.push(LayerWeights {
                attn_norm: layer.attn_norm.ok_or(LoadError::MissingTensor)?,
                q_proj: layer.q_proj.ok_or(LoadError::MissingTensor)?,
                k_proj: layer.k_proj.ok_or(LoadError::MissingTensor)?,
                v_proj: layer.v_proj.ok_or(LoadError::MissingTensor)?,
                o_proj: layer.o_proj.ok_or(LoadError::MissingTensor)?,
                ffn_norm: layer.ffn_norm.ok_or(LoadError::MissingTensor)?,
                gate_proj: layer.gate_proj.ok_or(LoadError::MissingTensor)?,
                up_proj: layer.up_proj.ok_or(LoadError::MissingTensor)?,
                down_proj: layer.down_proj.ok_or(LoadError::MissingTensor)?,
            });
        }

        // RoPE tables. `head_dim` is even (validated), so half is exact.
        let half = (cfg.head_dim / 2) as usize;
        let table_len = checked_mul(cfg.context(), half).ok_or(LoadError::Overflow {
            what: "rope table",
        })?;
        let mut rope_cos = try_vec(table_len, 0.0f32).ok_or(LoadError::OutOfMemory)?;
        let mut rope_sin = try_vec(table_len, 0.0f32).ok_or(LoadError::OutOfMemory)?;
        for pos in 0..cfg.context() {
            for i in 0..half {
                let exponent = -2.0 * i as f32 / cfg.head_dim as f32;
                let inv_freq = libm::powf(cfg.rope_theta, exponent);
                let angle = pos as f32 * inv_freq;
                rope_cos[pos * half + i] = libm::cosf(angle);
                rope_sin[pos * half + i] = libm::sinf(angle);
            }
        }

        // Integrity is checked last so that structural and numeric errors
        // report their precise cause, and the hash remains the catch-all
        // for undetected bit flips.
        let mut hasher = Sha256::new();
        hasher.update(&payload[..trailer_start]);
        let digest = hasher.finalize();
        let trailer = payload
            .get(trailer_start..)
            .ok_or(LoadError::HashMismatch)?;
        if digest != trailer {
            return Err(LoadError::HashMismatch);
        }

        Ok(Self {
            config: cfg,
            tokenizer,
            tok_embed,
            final_norm,
            lm_head,
            layers: built_layers,
            rope_cos,
            rope_sin,
            sha256: digest,
            checkpoint_len: payload.len(),
            quantized_linears,
        })
    }

    pub fn int4_linear_count(&self) -> usize {
        self.quantized_linears
    }

    pub fn f32_bytes(&self) -> usize {
        self.checkpoint_len
    }

    pub fn rope_cos_at(&self, pos: usize) -> &[f32] {
        let half = (self.config.head_dim / 2) as usize;
        &self.rope_cos[pos * half..pos * half + half]
    }

    pub fn rope_sin_at(&self, pos: usize) -> &[f32] {
        let half = (self.config.head_dim / 2) as usize;
        &self.rope_sin[pos * half..pos * half + half]
    }
}

fn assign_weight<'a>(
    slot: &mut Option<Weight<'a>>,
    weight: Option<Weight<'a>>,
) -> Result<(), LoadError> {
    if slot
        .replace(weight.ok_or(LoadError::BadTable)?)
        .is_some()
    {
        return Err(LoadError::DuplicateTensor);
    }
    Ok(())
}

/// Read a little-endian u32 at `offset` from a raw payload. Public for the
/// host tooling header dump; all model parsing goes through `Model::load`.
pub fn peek_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    read_u32(bytes, offset).ok()
}

pub fn config_from_payload(payload: &[u8]) -> Result<ModelConfig, LoadError> {
    if payload.len() < HEADER_LEN {
        return Err(LoadError::TooShort);
    }
    if payload.get(0..8) != Some(&VDLM_MAGIC) {
        return Err(LoadError::BadMagic);
    }
    let flags = read_u32(payload, 16)?;
    Ok(ModelConfig {
        n_layers: read_u32(payload, 20)?,
        d_model: read_u32(payload, 24)?,
        n_heads: read_u32(payload, 28)?,
        n_kv_heads: read_u32(payload, 32)?,
        head_dim: read_u32(payload, 36)?,
        ffn_dim: read_u32(payload, 40)?,
        vocab_size: read_u32(payload, 44)?,
        context_len: read_u32(payload, 48)?,
        rope_theta: read_f32(payload, 52)?,
        rms_eps: read_f32(payload, 56)?,
        bos_id: read_u32(payload, 60)?,
        eos_id: read_u32(payload, 64)?,
        pad_id: read_u32(payload, 68)?,
        int4_group_size: read_u32(payload, 76)?,
        tied_embeddings: flags & FLAG_TIED_EMBEDDINGS != 0,
    })
}

