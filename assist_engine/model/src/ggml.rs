//! The `ggml` tensor element types this reader models. Only the layouts a
//! Track-G candidate actually needs are decoded; anything else is
//! fail-closed (`UnsupportedGgmlType`) rather than guessed.

use crate::error::GgufError;

/// Elements per Q4_0/Q4_1/Q5_*/Q8_0 block.
pub const QK4_0: usize = 32;
/// Same block extent for Q8_0.
pub const QK8_0: usize = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GgmlType {
    F32,
    F16,
    /// 32 elems/block: f16 scale + 16 packed bytes (lo nibble = elem i, hi = i+16).
    Q4_0,
    /// 32 elems/block: f16 scale + f16 min + 16 packed bytes.
    Q4_1,
    /// 32 elems/block: f16 scale + 4B hi-bits + 16 packed bytes.
    Q5_0,
    /// 32 elems/block: f16 scale + f16 min + 4B hi-bits + 16 packed bytes.
    Q5_1,
    /// 32 elems/block: f16 scale + 32 i8.
    Q8_0,
    I8,
    I16,
    I32,
    I64,
    F64,
}

impl GgmlType {
    /// Map the on-disk type code; K-quants and later formats are rejected.
    pub fn from_code(code: u32) -> Result<Self, GgufError> {
        match code {
            0 => Ok(Self::F32),
            1 => Ok(Self::F16),
            2 => Ok(Self::Q4_0),
            3 => Ok(Self::Q4_1),
            6 => Ok(Self::Q5_0),
            7 => Ok(Self::Q5_1),
            8 => Ok(Self::Q8_0),
            16 => Ok(Self::I8),
            17 => Ok(Self::I16),
            18 => Ok(Self::I32),
            19 => Ok(Self::I64),
            20 => Ok(Self::F64),
            _ => Err(GgufError::UnsupportedGgmlType(code)),
        }
    }

    /// Elements per quant block (1 for unquantized).
    pub const fn block_elems(self) -> usize {
        match self {
            Self::Q4_0 | Self::Q4_1 | Self::Q5_0 | Self::Q5_1 | Self::Q8_0 => 32,
            _ => 1,
        }
    }

    /// Bytes per quant block (bytes/element for unquantized).
    pub const fn block_bytes(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::F16 => 2,
            Self::Q4_0 => 18,
            Self::Q4_1 => 20,
            Self::Q5_0 => 22,
            Self::Q5_1 => 24,
            Self::Q8_0 => 34,
            Self::I8 => 1,
            Self::I16 => 2,
            Self::I32 => 4,
            Self::I64 => 8,
            Self::F64 => 8,
        }
    }

    /// Byte size for `n_elements`; fails closed when `n` isn't a whole number
    /// of blocks.
    pub fn byte_size(self, n_elements: usize) -> Result<usize, GgufError> {
        let bs = self.block_elems();
        if n_elements % bs != 0 {
            return Err(GgufError::DimOverflow);
        }
        (n_elements / bs)
            .checked_mul(self.block_bytes())
            .ok_or(GgufError::DimOverflow)
    }

    /// `true` when `dequant_row` carries a typed decode arm for the
    /// type — F32/F16 + the five quant blocks. Direct-integer types
    /// (I8/I16/I32/I64/F64) size fine under `byte_size` but have no
    /// row dequant: bind must refuse them eagerly rather than let
    /// the refusal fire lazily mid-forward (F-LLM-1-13).
    pub const fn has_row_dequant(self) -> bool {
        matches!(
            self,
            Self::F32
                | Self::F16
                | Self::Q4_0
                | Self::Q4_1
                | Self::Q5_0
                | Self::Q5_1
                | Self::Q8_0
        )
    }
}

/// IEEE-754 half → f32 (exact, no std math).
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exp = ((bits >> 10) & 0x1f) as u32;
    let mant = (bits & 0x3ff) as u32;
    let v = match exp {
        // subnormal: mant * 2^-24 (exact constant)
        0 => (mant as f32) * 5.960_464_477_539_063e-8,
        0x1f => {
            if mant == 0 {
                f32::INFINITY
            } else {
                f32::NAN
            }
        }
        // normal: rebias exponent 15→127, shift mantissa 10→23
        _ => f32::from_bits(((exp + 112) << 23) | (mant << 13)),
    };
    if sign == 1 {
        -v
    } else {
        v
    }
}

/// One Q4_0 block: 32 int4 weights + an f16 scale.
#[derive(Clone, Copy, Debug)]
pub struct Q4_0Block {
    /// Scale, already decoded to f32.
    pub scale: f32,
    /// 16 packed bytes: element `i` is low nibble of `quads[i]` (i<16),
    /// element `i+16` the high nibble.
    pub quads: [u8; 16],
}

impl Q4_0Block {
    pub fn parse(buf: &[u8]) -> Result<Self, GgufError> {
        if buf.len() < GgmlType::Q4_0.block_bytes() {
            return Err(GgufError::Truncated);
        }
        let scale = f16_to_f32(u16::from_le_bytes([buf[0], buf[1]]));
        let mut quads = [0u8; 16];
        quads.copy_from_slice(&buf[2..18]);
        Ok(Self { scale, quads })
    }

    /// Dequantize into `out` (must hold 32 f32s).
    pub fn dequantize(&self, out: &mut [f32]) -> Result<(), GgufError> {
        if out.len() < QK4_0 {
            return Err(GgufError::Truncated);
        }
        for i in 0..16 {
            let lo = (self.quads[i] & 0x0f) as i32 - 8;
            let hi = (self.quads[i] >> 4) as i32 - 8;
            out[i] = lo as f32 * self.scale;
            out[i + 16] = hi as f32 * self.scale;
        }
        Ok(())
    }
}

/// One Q4_1 block: 32 int4 weights + an f16 scale and f16 offset.
/// Element values are unsigned quanta: `y = q * scale + min`.
#[derive(Clone, Copy, Debug)]
pub struct Q4_1Block {
    pub scale: f32,
    pub min: f32,
    /// Same packing as Q4_0: element `i` is the low nibble of
    /// `quads[i]` (i<16), element `i+16` the high nibble.
    pub quads: [u8; 16],
}

impl Q4_1Block {
    pub fn parse(buf: &[u8]) -> Result<Self, GgufError> {
        if buf.len() < GgmlType::Q4_1.block_bytes() {
            return Err(GgufError::Truncated);
        }
        let scale = f16_to_f32(u16::from_le_bytes([buf[0], buf[1]]));
        let min = f16_to_f32(u16::from_le_bytes([buf[2], buf[3]]));
        let mut quads = [0u8; 16];
        quads.copy_from_slice(&buf[4..20]);
        Ok(Self {
            scale,
            min,
            quads,
        })
    }

    pub fn dequantize(&self, out: &mut [f32]) -> Result<(), GgufError> {
        if out.len() < QK4_0 {
            return Err(GgufError::Truncated);
        }
        for i in 0..16 {
            let lo = (self.quads[i] & 0x0f) as f32;
            let hi = (self.quads[i] >> 4) as f32;
            out[i] = lo * self.scale + self.min;
            out[i + 16] = hi * self.scale + self.min;
        }
        Ok(())
    }
}

/// One Q5_0 block: 32 int5 weights + an f16 scale. The fifth bit of
/// element `i` is `qh` bit `i` (i<16) / bit `i+16` (i≥16); quanta are
/// offset by −16 like Q4_0.
#[derive(Clone, Copy, Debug)]
pub struct Q5_0Block {
    pub scale: f32,
    /// High bits, little-endian u32: bit j → element j, bit j+16 → j+16.
    pub qh: u32,
    pub quads: [u8; 16],
}

impl Q5_0Block {
    pub fn parse(buf: &[u8]) -> Result<Self, GgufError> {
        if buf.len() < GgmlType::Q5_0.block_bytes() {
            return Err(GgufError::Truncated);
        }
        let scale = f16_to_f32(u16::from_le_bytes([buf[0], buf[1]]));
        let qh = u32::from_le_bytes([buf[2], buf[3], buf[4], buf[5]]);
        let mut quads = [0u8; 16];
        quads.copy_from_slice(&buf[6..22]);
        Ok(Self { scale, qh, quads })
    }

    pub fn dequantize(&self, out: &mut [f32]) -> Result<(), GgufError> {
        if out.len() < QK4_0 {
            return Err(GgufError::Truncated);
        }
        for i in 0..16 {
            let lo = ((self.quads[i] & 0x0f) as u32 | (((self.qh >> i) & 1) << 4)) as i32 - 16;
            let hi =
                ((self.quads[i] >> 4) as u32 | (((self.qh >> (i + 16)) & 1) << 4)) as i32 - 16;
            out[i] = lo as f32 * self.scale;
            out[i + 16] = hi as f32 * self.scale;
        }
        Ok(())
    }
}

/// One Q5_1 block: 32 int5 weights + an f16 scale and f16 offset —
/// Q5_0's bit layout with Q4_1's `y = q * scale + min` semantics.
#[derive(Clone, Copy, Debug)]
pub struct Q5_1Block {
    pub scale: f32,
    pub min: f32,
    pub qh: u32,
    pub quads: [u8; 16],
}

impl Q5_1Block {
    pub fn parse(buf: &[u8]) -> Result<Self, GgufError> {
        if buf.len() < GgmlType::Q5_1.block_bytes() {
            return Err(GgufError::Truncated);
        }
        let scale = f16_to_f32(u16::from_le_bytes([buf[0], buf[1]]));
        let min = f16_to_f32(u16::from_le_bytes([buf[2], buf[3]]));
        let qh = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let mut quads = [0u8; 16];
        quads.copy_from_slice(&buf[8..24]);
        Ok(Self {
            scale,
            min,
            qh,
            quads,
        })
    }

    pub fn dequantize(&self, out: &mut [f32]) -> Result<(), GgufError> {
        if out.len() < QK4_0 {
            return Err(GgufError::Truncated);
        }
        for i in 0..16 {
            let lo = (self.quads[i] & 0x0f) as u32 | (((self.qh >> i) & 1) << 4);
            let hi = (self.quads[i] >> 4) as u32 | (((self.qh >> (i + 16)) & 1) << 4);
            out[i] = lo as f32 * self.scale + self.min;
            out[i + 16] = hi as f32 * self.scale + self.min;
        }
        Ok(())
    }
}

/// One Q8_0 block: 32 int8 weights + an f16 scale.
#[derive(Clone, Copy, Debug)]
pub struct Q8_0Block {
    pub scale: f32,
    pub quads: [i8; 32],
}

impl Q8_0Block {
    pub fn parse(buf: &[u8]) -> Result<Self, GgufError> {
        if buf.len() < GgmlType::Q8_0.block_bytes() {
            return Err(GgufError::Truncated);
        }
        let scale = f16_to_f32(u16::from_le_bytes([buf[0], buf[1]]));
        let mut quads = [0i8; 32];
        for i in 0..32 {
            quads[i] = buf[2 + i] as i8;
        }
        Ok(Self { scale, quads })
    }

    pub fn dequantize(&self, out: &mut [f32]) -> Result<(), GgufError> {
        if out.len() < QK8_0 {
            return Err(GgufError::Truncated);
        }
        for i in 0..QK8_0 {
            out[i] = self.quads[i] as f32 * self.scale;
        }
        Ok(())
    }
}
