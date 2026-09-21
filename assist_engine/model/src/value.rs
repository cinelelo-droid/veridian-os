//! GGUF metadata value model: scalar `GgufScalar`, lazy `GgufArray` view, and
//! the `MetadataIter`/`metadata_get` surface over the file bytes.

use crate::error::GgufError;

/// GGUF v3 metadata value-type codes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GgufValueType {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F32,
    Bool,
    String,
    Array,
    U64,
    I64,
    F64,
}

impl GgufValueType {
    pub fn from_code(code: u32) -> Result<Self, GgufError> {
        match code {
            0 => Ok(Self::U8),
            1 => Ok(Self::I8),
            2 => Ok(Self::U16),
            3 => Ok(Self::I16),
            4 => Ok(Self::U32),
            5 => Ok(Self::I32),
            6 => Ok(Self::F32),
            7 => Ok(Self::Bool),
            8 => Ok(Self::String),
            9 => Ok(Self::Array),
            10 => Ok(Self::U64),
            11 => Ok(Self::I64),
            12 => Ok(Self::F64),
            _ => Err(GgufError::BadValueType(code)),
        }
    }

    /// Fixed-size element width (non-array, non-string types only).
    pub fn scalar_size(self) -> Option<usize> {
        match self {
            Self::U8 | Self::I8 | Self::Bool => Some(1),
            Self::U16 | Self::I16 => Some(2),
            Self::U32 | Self::I32 | Self::F32 => Some(4),
            Self::U64 | Self::I64 | Self::F64 => Some(8),
            Self::String | Self::Array => None,
        }
    }
}

/// A scalar metadata value (strings borrow from the file).
#[derive(Clone, Copy, Debug)]
pub enum GgufScalar<'a> {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    F32(f32),
    Bool(bool),
    Str(&'a [u8]),
    U64(u64),
    I64(i64),
    F64(f64),
}

/// Lazy view over an array-typed metadata value — elements are read on
/// demand; nothing is copied or allocated.
#[derive(Clone, Copy)]
pub struct GgufArray<'a> {
    pub file: &'a [u8],
    /// Byte offset of the first element.
    pub start: usize,
    pub elem_type: GgufValueType,
    pub len: usize,
}

impl<'a> GgufArray<'a> {
    /// Iterate elements. For string arrays, items are `GgufScalar::Str`.
    pub fn iter(&self) -> ArrayIter<'a> {
        ArrayIter {
            arr: *self,
            pos: self.start,
            idx: 0,
        }
    }

    /// Collect a string array into a caller-provisioned `&[&[u8]]` arena —
    /// the shape `assistant-tokenizer`'s `BpeVocab::new` consumes.
    pub fn collect_str_into<'b>(
        &self,
        out: &'b mut [&'a [u8]],
    ) -> Result<&'b [&'a [u8]], GgufError>
    where
        'a: 'b,
    {
        if self.elem_type != GgufValueType::String {
            return Err(GgufError::ArrayTypeMismatch);
        }
        if out.len() < self.len {
            return Err(GgufError::Truncated);
        }
        for (i, item) in self.iter().enumerate() {
            match item? {
                GgufScalar::Str(s) => out[i] = s,
                _ => return Err(GgufError::ArrayTypeMismatch),
            }
        }
        Ok(&out[..self.len])
    }
}

pub struct ArrayIter<'a> {
    arr: GgufArray<'a>,
    /// Byte cursor into the file — `pub(crate)` so `MetadataIter` can learn
    /// where an array's payload ends.
    pub(crate) pos: usize,
    idx: usize,
}

impl<'a> Iterator for ArrayIter<'a> {
    type Item = Result<GgufScalar<'a>, GgufError>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.idx >= self.arr.len {
            return None;
        }
        self.idx += 1;
        match read_scalar(self.arr.file, self.pos, self.arr.elem_type) {
            Ok((v, next)) => {
                self.pos = next;
                Some(Ok(v))
            }
            Err(e) => {
                self.idx = self.arr.len; // stop on first error
                Some(Err(e))
            }
        }
    }
}

/// A metadata value: either a scalar or an array view.
#[derive(Clone, Copy)]
pub enum GgufValue<'a> {
    Scalar(GgufScalar<'a>),
    Array(GgufArray<'a>),
}

impl<'a> GgufValue<'a> {
    pub fn as_u64(&self) -> Result<u64, GgufError> {
        match self {
            Self::Scalar(s) => match s {
                GgufScalar::U8(v) => Ok(*v as u64),
                GgufScalar::U16(v) => Ok(*v as u64),
                GgufScalar::U32(v) => Ok(*v as u64),
                GgufScalar::U64(v) => Ok(*v),
                GgufScalar::I8(v) if *v >= 0 => Ok(*v as u64),
                GgufScalar::I16(v) if *v >= 0 => Ok(*v as u64),
                GgufScalar::I32(v) if *v >= 0 => Ok(*v as u64),
                GgufScalar::I64(v) if *v >= 0 => Ok(*v as u64),
                _ => Err(GgufError::ValueTypeMismatch),
            },
            _ => Err(GgufError::ValueTypeMismatch),
        }
    }

    pub fn as_f64(&self) -> Result<f64, GgufError> {
        match self {
            Self::Scalar(GgufScalar::F32(v)) => Ok(*v as f64),
            Self::Scalar(GgufScalar::F64(v)) => Ok(*v),
            _ => Err(GgufError::ValueTypeMismatch),
        }
    }

    pub fn as_str(&self) -> Result<&'a [u8], GgufError> {
        match self {
            Self::Scalar(GgufScalar::Str(s)) => Ok(s),
            _ => Err(GgufError::ValueTypeMismatch),
        }
    }

    pub fn as_array(&self) -> Result<GgufArray<'a>, GgufError> {
        match self {
            Self::Array(a) => Ok(*a),
            _ => Err(GgufError::ValueTypeMismatch),
        }
    }
}

pub(crate) fn read_u32(b: &[u8], pos: usize) -> Result<(u32, usize), GgufError> {
    if b.len() < pos + 4 {
        return Err(GgufError::Truncated);
    }
    Ok((
        u32::from_le_bytes([b[pos], b[pos + 1], b[pos + 2], b[pos + 3]]),
        pos + 4,
    ))
}

pub(crate) fn read_u64(b: &[u8], pos: usize) -> Result<(u64, usize), GgufError> {
    if b.len() < pos + 8 {
        return Err(GgufError::Truncated);
    }
    let mut v = [0u8; 8];
    v.copy_from_slice(&b[pos..pos + 8]);
    Ok((u64::from_le_bytes(v), pos + 8))
}

pub(crate) fn read_str<'a>(b: &'a [u8], pos: usize) -> Result<(&'a [u8], usize), GgufError> {
    let (len, p) = read_u64(b, pos)?;
    let len = len as usize;
    let end = p.checked_add(len).ok_or(GgufError::OffsetOverflow)?;
    if b.len() < end {
        return Err(GgufError::Truncated);
    }
    Ok((&b[p..end], end))
}

pub(crate) fn read_scalar<'a>(
    b: &'a [u8],
    pos: usize,
    t: GgufValueType,
) -> Result<(GgufScalar<'a>, usize), GgufError> {
    macro_rules! fix {
        ($n:expr, $conv:expr) => {{
            let n = $n;
            if b.len() < pos + n {
                return Err(GgufError::Truncated);
            }
            let mut v = [0u8; 8];
            v[..n].copy_from_slice(&b[pos..pos + n]);
            ($conv(v), pos + n)
        }};
    }
    Ok(match t {
        GgufValueType::U8 => fix!(1, |v: [u8; 8]| GgufScalar::U8(v[0])),
        GgufValueType::I8 => fix!(1, |v: [u8; 8]| GgufScalar::I8(v[0] as i8)),
        GgufValueType::Bool => fix!(1, |v: [u8; 8]| GgufScalar::Bool(v[0] != 0)),
        GgufValueType::U16 => fix!(2, |v: [u8; 8]| GgufScalar::U16(u16::from_le_bytes([
            v[0], v[1],
        ]))),
        GgufValueType::I16 => fix!(2, |v: [u8; 8]| GgufScalar::I16(i16::from_le_bytes([
            v[0], v[1],
        ]))),
        GgufValueType::U32 => fix!(4, |v: [u8; 8]| GgufScalar::U32(u32::from_le_bytes([
            v[0], v[1], v[2], v[3],
        ]))),
        GgufValueType::I32 => fix!(4, |v: [u8; 8]| GgufScalar::I32(i32::from_le_bytes([
            v[0], v[1], v[2], v[3],
        ]))),
        GgufValueType::F32 => fix!(4, |v: [u8; 8]| GgufScalar::F32(f32::from_le_bytes([
            v[0], v[1], v[2], v[3],
        ]))),
        GgufValueType::U64 => fix!(8, |v: [u8; 8]| GgufScalar::U64(u64::from_le_bytes(v))),
        GgufValueType::I64 => fix!(8, |v: [u8; 8]| GgufScalar::I64(i64::from_le_bytes(v))),
        GgufValueType::F64 => fix!(8, |v: [u8; 8]| GgufScalar::F64(f64::from_le_bytes(v))),
        GgufValueType::String => {
            let (s, next) = read_str(b, pos)?;
            (GgufScalar::Str(s), next)
        }
        GgufValueType::Array => return Err(GgufError::ValueTypeMismatch),
    })
}

/// Lazily iterate `(key, value)` metadata pairs.
pub struct MetadataIter<'a> {
    pub(crate) file: &'a [u8],
    pub(crate) pos: usize,
    pub(crate) remaining: u64,
}

impl<'a> Iterator for MetadataIter<'a> {
    type Item = Result<(&'a [u8], GgufValue<'a>), GgufError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let res = (|| -> Result<(&'a [u8], GgufValue<'a>), GgufError> {
            let (key, p) = read_str(self.file, self.pos)?;
            let (vtc, p) = read_u32(self.file, p)?;
            let vt = GgufValueType::from_code(vtc)?;
            if vt == GgufValueType::Array {
                let (etc, p) = read_u32(self.file, p)?;
                let et = GgufValueType::from_code(etc).map_err(|_| GgufError::BadArrayType(etc))?;
                if et == GgufValueType::Array {
                    return Err(GgufError::BadArrayType(etc));
                }
                let (len, p) = read_u64(self.file, p)?;
                let len = usize::try_from(len).map_err(|_| GgufError::OffsetOverflow)?;
                let arr = GgufArray {
                    file: self.file,
                    start: p,
                    elem_type: et,
                    len,
                };
                // validate the whole array is in-bounds by walking it once
                let mut it = arr.iter();
                loop {
                    match it.next() {
                        Some(Ok(_)) => {}
                        Some(Err(e)) => return Err(e),
                        None => break,
                    }
                }
                self.pos = it.pos;
                Ok((key, GgufValue::Array(arr)))
            } else {
                let (v, next) = read_scalar(self.file, p, vt)?;
                self.pos = next;
                Ok((key, GgufValue::Scalar(v)))
            }
        })();
        match res {
            Ok(v) => Some(Ok(v)),
            Err(e) => {
                self.remaining = 0;
                Some(Err(e))
            }
        }
    }
}
