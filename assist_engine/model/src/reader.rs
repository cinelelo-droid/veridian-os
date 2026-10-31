//! `GgufFile` — parse + validate a GGUF v3 blob, then expose lazy metadata
//! and tensor iterators. All bounds/alignment checks happen here; accessors
//! stay fail-closed.

use crate::error::GgufError;
use crate::ggml::GgmlType;
use crate::value::{
    read_str, read_u32, read_u64, GgufArray, GgufScalar, GgufValue, MetadataIter,
};

const MAGIC: u32 = 0x4655_4747; // "GGUF" little-endian
const SUPPORTED_VERSION: u32 = 3;
const DEFAULT_ALIGNMENT: u64 = 32;
/// Sanity bound on `general.alignment` — page-table territory, not weights.
const MAX_ALIGNMENT: u64 = 1 << 20;
/// ggml caps tensor rank at 4.
const MAX_DIMS: usize = 4;

pub struct GgufFile<'a> {
    file: &'a [u8],
    metadata_count: u64,
    tensor_count: u64,
    /// Byte offset where metadata KV pairs begin.
    meta_start: usize,
    /// Byte offset where tensor infos begin.
    tensor_info_start: usize,
    /// Byte offset where tensor data begins (aligned).
    data_start: usize,
    alignment: u64,
}

impl<'a> GgufFile<'a> {
    /// Parse and fully validate `data`. Metadata payloads and every tensor's
    /// bounds are walked once here so the iterators below can't hit a
    /// truncated structure later.
    pub fn parse(data: &'a [u8]) -> Result<Self, GgufError> {
        Self::parse_scoped(data, data.len())
    }

    /// G16: `parse` over a header scope — `data` carries only
    /// `[0, data_start)` (metadata + tensor infos, everything the
    /// iterators below ever touch); tensor *payload* ranges are
    /// validated against the file's real `file_len` instead of the
    /// scope's length. A source that reads payloads on demand (the
    /// decode crate's `WeightsSource`) stages nothing past the
    /// header — `data_start` bytes resident, never the blob.
    /// `Truncated` when the scope is shorter than `data_start`.
    pub fn parse_scoped(data: &'a [u8], file_len: usize) -> Result<Self, GgufError> {
        if data.len() < 24 {
            return Err(GgufError::Truncated);
        }
        let (magic, mut pos) = read_u32(data, 0)?;
        if magic != MAGIC {
            return Err(GgufError::BadMagic);
        }
        let (version, p) = read_u32(data, pos)?;
        pos = p;
        if version != SUPPORTED_VERSION {
            return Err(GgufError::UnsupportedVersion(version));
        }
        let (tensor_count, p) = read_u64(data, pos)?;
        pos = p;
        let (metadata_count, p) = read_u64(data, pos)?;
        pos = p;
        let meta_start = pos;

        // Walk metadata once: validates structure, finds the declared
        // alignment, records where tensor infos begin.
        let mut alignment = DEFAULT_ALIGNMENT;
        {
            let mut it = MetadataIter {
                file: data,
                pos,
                remaining: metadata_count,
            };
            for item in it.by_ref() {
                let (key, val) = item?;
                if key == b"general.alignment" {
                    alignment = match val {
                        GgufValue::Scalar(GgufScalar::U32(v)) => v as u64,
                        GgufValue::Scalar(GgufScalar::U64(v)) => v,
                        _ => return Err(GgufError::ValueTypeMismatch),
                    };
                }
            }
            pos = it.pos;
        }
        if alignment == 0 || !alignment.is_power_of_two() || alignment > MAX_ALIGNMENT {
            return Err(GgufError::BadAlignment(alignment));
        }
        let tensor_info_start = pos;

        // Walk tensor infos: validates each header and records where the
        // data section starts.
        let mut cursor = pos;
        for _ in 0..tensor_count {
            let (_, p) = read_str(data, cursor)?;
            let (n_dims, p) = read_u32(data, p)?;
            if n_dims as usize > MAX_DIMS {
                return Err(GgufError::TooManyDims(n_dims));
            }
            let mut p = p;
            for _ in 0..n_dims {
                let (_, q) = read_u64(data, p)?;
                p = q;
            }
            let (tcode, p) = read_u32(data, p)?;
            GgmlType::from_code(tcode)?;
            let (_off, p) = read_u64(data, p)?;
            cursor = p;
        }

        let data_start = align_up(cursor, alignment)?;
        if data_start > data.len() || data_start > file_len {
            // The scope didn't reach the payload boundary — a staged
            // header must cover the whole metadata+info section or the
            // parse refuses (never reads past what was staged).
            return Err(GgufError::Truncated);
        }

        // Second pass: resolve each tensor's data range, check alignment +
        // bounds + element/byte-size math.
        let mut cursor = tensor_info_start;
        // A tensor's declared offset must begin at or after the
        // previous region's end — producer convention, the same
        // sorted+disjoint order the offsets are emitted in — so two
        // regions can never share bytes (F-LLM-1-6(e)). Per-tensor
        // bounds stay out-of-bounds-checked; this adds the
        // cross-tensor disjointness the field layout already
        // promises.
        let mut prev_end = data_start;
        for _ in 0..tensor_count {
            let (info, p) = read_tensor_info(data, cursor, data_start, alignment)?;
            let byte_len = info.byte_len()?;
            if info.file_offset < prev_end {
                return Err(GgufError::TensorDataOverlap);
            }
            let end = info
                .file_offset
                .checked_add(byte_len)
                .ok_or(GgufError::OffsetOverflow)?;
            if end > file_len {
                return Err(GgufError::TensorDataOutOfBounds);
            }
            prev_end = end;
            cursor = p;
        }

        Ok(Self {
            file: data,
            metadata_count,
            tensor_count,
            meta_start,
            tensor_info_start,
            data_start,
            alignment,
        })
    }

    pub fn tensor_count(&self) -> u64 {
        self.tensor_count
    }
    pub fn metadata_count(&self) -> u64 {
        self.metadata_count
    }
    pub fn alignment(&self) -> u64 {
        self.alignment
    }
    pub fn data_start(&self) -> usize {
        self.data_start
    }

    /// Iterate `(key, value)` metadata pairs, lazily.
    pub fn metadata(&self) -> MetadataIter<'a> {
        MetadataIter {
            file: self.file,
            pos: self.meta_start,
            remaining: self.metadata_count,
        }
    }

    /// Look up one metadata key (linear scan — the section is small).
    pub fn get(&self, key: &[u8]) -> Result<Option<GgufValue<'a>>, GgufError> {
        for item in self.metadata() {
            let (k, v) = item?;
            if k == key {
                return Ok(Some(v));
            }
        }
        Ok(None)
    }

    /// Unsigned-integer convenience getter (`as_u64` coercion).
    pub fn get_u64(&self, key: &[u8]) -> Result<Option<u64>, GgufError> {
        match self.get(key)? {
            Some(v) => v.as_u64().map(Some),
            None => Ok(None),
        }
    }

    /// u32 convenience getter (fails closed if it doesn't fit).
    pub fn get_u32(&self, key: &[u8]) -> Result<Option<u32>, GgufError> {
        match self.get_u64(key)? {
            Some(v) => u32::try_from(v).map(Some).map_err(|_| GgufError::ValueTypeMismatch),
            None => Ok(None),
        }
    }

    pub fn get_f64(&self, key: &[u8]) -> Result<Option<f64>, GgufError> {
        match self.get(key)? {
            Some(v) => v.as_f64().map(Some),
            None => Ok(None),
        }
    }

    pub fn get_str(&self, key: &[u8]) -> Result<Option<&'a [u8]>, GgufError> {
        match self.get(key)? {
            Some(v) => v.as_str().map(Some),
            None => Ok(None),
        }
    }

    pub fn get_array(&self, key: &[u8]) -> Result<Option<GgufArray<'a>>, GgufError> {
        match self.get(key)? {
            Some(v) => v.as_array().map(Some),
            None => Ok(None),
        }
    }

    /// Iterate validated tensor infos.
    pub fn tensors(&self) -> TensorIter<'a> {
        TensorIter {
            file: self.file,
            pos: self.tensor_info_start,
            remaining: self.tensor_count,
            data_start: self.data_start,
            alignment: self.alignment,
        }
    }

    /// Look up a tensor by name.
    pub fn tensor(&self, name: &[u8]) -> Result<Option<TensorInfo<'a>>, GgufError> {
        for t in self.tensors() {
            let t = t?;
            if t.name == name {
                return Ok(Some(t));
            }
        }
        Ok(None)
    }

    /// The `tokenizer.ggml.*` group as a struct — the vocab handoff to
    /// `assistant-tokenizer`.
    pub fn tokenizer(&self) -> Result<GgufTokenizer<'a>, GgufError> {
        Ok(GgufTokenizer {
            model: self.get_str(b"tokenizer.ggml.model")?,
            pre: self.get_str(b"tokenizer.ggml.pre")?,
            tokens: self.get_array(b"tokenizer.ggml.tokens")?,
            merges: self.get_array(b"tokenizer.ggml.merges")?,
            token_types: self.get_array(b"tokenizer.ggml.token_type")?,
            bos: self.get_u32(b"tokenizer.ggml.bos_token_id")?,
            eos: self.get_u32(b"tokenizer.ggml.eos_token_id")?,
        })
    }
}

/// The `tokenizer.ggml.*` fields of a model file.
#[derive(Clone, Copy)]
pub struct GgufTokenizer<'a> {
    pub model: Option<&'a [u8]>,
    pub pre: Option<&'a [u8]>,
    pub tokens: Option<GgufArray<'a>>,
    pub merges: Option<GgufArray<'a>>,
    pub token_types: Option<GgufArray<'a>>,
    pub bos: Option<u32>,
    pub eos: Option<u32>,
}

/// A validated tensor header. `dims` is stored in GGUF order — `dims[0]` is
/// the innermost (fastest-varying) axis, the transpose of Rust row-major.
#[derive(Clone, Copy, Debug)]
pub struct TensorInfo<'a> {
    pub name: &'a [u8],
    pub n_dims: usize,
    pub dims: [u64; MAX_DIMS],
    pub gtype: GgmlType,
    /// Absolute byte offset of the tensor data within the file.
    pub file_offset: usize,
}

impl<'a> TensorInfo<'a> {
    /// Total element count (checked product).
    pub fn n_elements(&self) -> Result<usize, GgufError> {
        let mut n = 1usize;
        for &d in &self.dims[..self.n_dims] {
            n = n
                .checked_mul(usize::try_from(d).map_err(|_| GgufError::DimOverflow)?)
                .ok_or(GgufError::DimOverflow)?;
        }
        Ok(n)
    }

    /// Byte size of the tensor payload under its quant layout.
    pub fn byte_len(&self) -> Result<usize, GgufError> {
        self.gtype.byte_size(self.n_elements()?)
    }

    /// The tensor payload slice within `file` — use the same buffer the
    /// `GgufFile` was parsed from.
    pub fn data<'f>(&self, file: &'f [u8]) -> Result<&'f [u8], GgufError> {
        let end = self
            .file_offset
            .checked_add(self.byte_len()?)
            .ok_or(GgufError::OffsetOverflow)?;
        if end > file.len() {
            return Err(GgufError::TensorDataOutOfBounds);
        }
        Ok(&file[self.file_offset..end])
    }

    /// Iterate Q4_0 blocks; fails closed if the tensor isn't Q4_0.
    pub fn q4_0_blocks<'f>(
        &self,
        file: &'f [u8],
    ) -> Result<Q40Iter<'f>, GgufError> {
        if self.gtype != GgmlType::Q4_0 {
            return Err(GgufError::ValueTypeMismatch);
        }
        Ok(Q40Iter {
            data: self.data(file)?,
            pos: 0,
        })
    }
}

/// Iterator over the 18-byte blocks of a Q4_0 tensor.
pub struct Q40Iter<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Iterator for Q40Iter<'a> {
    type Item = Result<crate::ggml::Q4_0Block, GgufError>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.data.len() {
            return None;
        }
        let end = self.pos + 18;
        let r = crate::ggml::Q4_0Block::parse(&self.data[self.pos..end]);
        self.pos = end;
        Some(r)
    }
}

fn align_up(v: usize, a: u64) -> Result<usize, GgufError> {
    let a = usize::try_from(a).map_err(|_| GgufError::BadAlignment(a))?;
    let rem = v % a;
    if rem == 0 {
        Ok(v)
    } else {
        v.checked_add(a - rem).ok_or(GgufError::OffsetOverflow)
    }
}

fn read_tensor_info<'a>(
    data: &'a [u8],
    pos: usize,
    data_start: usize,
    alignment: u64,
) -> Result<(TensorInfo<'a>, usize), GgufError> {
    let (name, p) = read_str(data, pos)?;
    let (n_dims, p) = read_u32(data, p)?;
    if n_dims as usize > MAX_DIMS {
        return Err(GgufError::TooManyDims(n_dims));
    }
    let mut dims = [0u64; MAX_DIMS];
    let mut p = p;
    for d in dims.iter_mut().take(n_dims as usize) {
        let (v, q) = read_u64(data, p)?;
        *d = v;
        p = q;
    }
    let (tcode, p) = read_u32(data, p)?;
    let gtype = GgmlType::from_code(tcode)?;
    let (offset, p) = read_u64(data, p)?;
    if offset % alignment != 0 {
        return Err(GgufError::TensorOffsetUnaligned);
    }
    let file_offset = usize::try_from(offset)
        .ok()
        .and_then(|o| data_start.checked_add(o))
        .ok_or(GgufError::OffsetOverflow)?;
    Ok((
        TensorInfo {
            name,
            n_dims: n_dims as usize,
            dims,
            gtype,
            file_offset,
        },
        p,
    ))
}

/// Iterator over tensor info records (all pre-validated by `parse`).
pub struct TensorIter<'a> {
    file: &'a [u8],
    pos: usize,
    remaining: u64,
    data_start: usize,
    alignment: u64,
}

impl<'a> Iterator for TensorIter<'a> {
    type Item = Result<TensorInfo<'a>, GgufError>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        match read_tensor_info(self.file, self.pos, self.data_start, self.alignment) {
            Ok((info, next)) => {
                self.pos = next;
                Some(Ok(info))
            }
            Err(e) => {
                self.remaining = 0;
                Some(Err(e))
            }
        }
    }
}
