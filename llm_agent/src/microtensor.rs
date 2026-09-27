use alloc::alloc::{alloc, alloc_zeroed, dealloc, handle_alloc_error};
use alloc::vec::Vec;
use core::alloc::Layout;
use core::mem::{align_of, size_of};
use core::ptr::NonNull;
use libm::{expf, tanhf};

const F32_ALIGN: usize = 32;
const GEMM_TILE: usize = 64;

#[derive(Debug)]
pub struct AlignedF32Buf {
    ptr: NonNull<f32>,
    len: usize,
}

impl AlignedF32Buf {
    pub fn zeroed(len: usize) -> Self {
        Self::allocate(len, true)
    }

    pub fn from_slice(data: &[f32]) -> Self {
        let mut out = Self::allocate(data.len(), false);
        out.as_mut_slice().copy_from_slice(data);
        out
    }

    fn allocate(len: usize, zeroed: bool) -> Self {
        if len == 0 {
            return Self {
                ptr: NonNull::dangling(),
                len,
            };
        }

        let bytes = len
            .checked_mul(size_of::<f32>())
            .expect("AlignedF32Buf allocation size overflow");
        let layout = Layout::from_size_align(bytes, F32_ALIGN)
            .expect("AlignedF32Buf invalid allocation layout");
        let raw = unsafe {
            if zeroed {
                alloc_zeroed(layout)
            } else {
                alloc(layout)
            }
        };
        if raw.is_null() {
            handle_alloc_error(layout);
        }

        let ptr = NonNull::new(raw as *mut f32).expect("allocator returned null");
        debug_assert_eq!(ptr.as_ptr() as usize % F32_ALIGN, 0);
        Self { ptr, len }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_aligned_32(&self) -> bool {
        self.ptr.as_ptr() as usize % F32_ALIGN == 0
    }

    pub fn as_slice(&self) -> &[f32] {
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [f32] {
        unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
}

impl Clone for AlignedF32Buf {
    fn clone(&self) -> Self {
        Self::from_slice(self.as_slice())
    }
}

impl Drop for AlignedF32Buf {
    fn drop(&mut self) {
        if self.len == 0 {
            return;
        }
        let bytes = self
            .len
            .checked_mul(size_of::<f32>())
            .expect("AlignedF32Buf deallocation size overflow");
        let layout = Layout::from_size_align(bytes, F32_ALIGN)
            .expect("AlignedF32Buf invalid deallocation layout");
        unsafe { dealloc(self.ptr.as_ptr() as *mut u8, layout) };
    }
}

#[derive(Clone)]
pub enum Storage<'a> {
    Owned(AlignedF32Buf),
    Mapped(&'a [f32]),
}

/// A minimalist 2D/1D tensor library for bare-metal AI.
#[derive(Clone)]
pub struct Tensor<'a> {
    pub shape: Vec<usize>,
    pub data: Storage<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatmulBackend {
    Scalar,
    Avx2F32,
    Int4Scalar,
    Int4Avx2,
}

impl MatmulBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scalar => "scalar",
            Self::Avx2F32 => "avx2_f32",
            Self::Int4Scalar => "int4_scalar",
            Self::Int4Avx2 => "int4_avx2",
        }
    }
}

#[derive(Clone, Copy)]
pub enum QuantScale<'a> {
    PerTensor(f32),
    PerGroup {
        group_size: usize,
        scales: &'a [f32],
    },
}

pub struct QuantizedTensor<'a> {
    pub shape: Vec<usize>,
    pub bytes: &'a [u8],
    pub scales: QuantScale<'a>,
    pub zero_point: i8,
}

/// Typed refusals from [`Tensor::from_safetensors_window`] —
/// file-controlled values that failed a bound, reported as an error
/// rather than a wrong pointer or a fault (F-LLM-1-1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeightsError {
    /// The file's u64 header length wraps usize or runs past the
    /// staged extent — `data_ptr` never forms.
    HeaderOverrun,
    /// The declared tensor byte count does not fit inside
    /// `[data_off, staged_len)`.
    PayloadOverrun,
    /// The payload start is not f32-aligned.
    MisalignedPayload,
}

impl<'a> QuantizedTensor<'a> {
    /// class3-corr (F-C3C-3): refuses instead of panicking — `shape`
    /// rides the staged job descriptor, so a hostile dim must get a
    /// `None`, not a panic lever in the weights path.
    pub fn from_int4_parts(
        shape: Vec<usize>,
        bytes: &'a [u8],
        scales: QuantScale<'a>,
        zero_point: i8,
    ) -> Option<Self> {
        if shape.len() != 2 {
            return None;
        }
        let elems = checked_num_elements(&shape)?;
        if bytes.len() != (elems + 1) / 2 {
            return None;
        }

        if let QuantScale::PerGroup { group_size, scales } = scales {
            if group_size == 0 {
                return None;
            }
            let k = shape[0];
            let n = shape[1];
            // class3-r1-corr (R-CLASS3-3): the padded numerator is
            // checked too — a wrapping add yields `groups == 0`,
            // which a zero-length `scales` would satisfy.
            let padded = k.checked_add(group_size - 1)?;
            let groups = padded / group_size;
            if Some(scales.len()) != groups.checked_mul(n) {
                return None;
            }
        }

        Some(Self {
            shape,
            bytes,
            scales,
            zero_point,
        })
    }

    #[inline]
    fn signed_nibble(&self, idx: usize) -> i8 {
        let byte = self.bytes[idx / 2];
        // Even element index → LOW nibble — the microtensor-core /
        // GGML convention (element `i` is the low nibble), unified
        // from this domain's historical even→HIGH order (F-LLM-1-7).
        let nibble = if idx % 2 == 0 {
            byte & 0x0f
        } else {
            (byte >> 4) & 0x0f
        };
        if (nibble & 0x08) != 0 {
            (nibble as i8) - 16
        } else {
            nibble as i8
        }
    }

    #[inline]
    fn scale_for(&self, k_idx: usize, n_idx: usize, n: usize) -> f32 {
        match self.scales {
            QuantScale::PerTensor(scale) => scale,
            QuantScale::PerGroup { group_size, scales } => {
                let group = k_idx / group_size;
                scales[group * n + n_idx]
            }
        }
    }
}

impl<'a> Tensor<'a> {
    /// Read tensor data independent of storage source.
    pub fn as_slice(&self) -> &[f32] {
        match &self.data {
            Storage::Owned(buf) => buf.as_slice(),
            Storage::Mapped(slice) => slice,
        }
    }

    /// Mutate tensor data; mapped zero-copy tensors are read-only.
    pub fn as_mut_slice(&mut self) -> &mut [f32] {
        match &mut self.data {
            Storage::Owned(buf) => buf.as_mut_slice(),
            Storage::Mapped(_) => panic!("Cannot mutate a mapped tensor!"),
        }
    }

    pub fn is_aligned_32(&self) -> bool {
        ptr_aligned_32(self.as_slice().as_ptr())
    }

    /// Create a new tensor with a given shape, filled with zeros.
    pub fn zeros(shape: Vec<usize>) -> Self {
        let size = checked_num_elements(&shape)
            .expect("tensor shape element count overflow");
        Self {
            shape,
            data: Storage::Owned(AlignedF32Buf::zeroed(size)),
        }
    }

    /// Map the f32 payload window of a staged safetensors image —
    /// `staged_len` is the loader-reported extent of the mapping at
    /// `base_ptr` (the domain's descriptor probe). Checked arithmetic
    /// end-to-end: `8 + n` via `checked_add`, `data_ptr` bounded
    /// inside `[base_ptr, base_ptr + staged_len)`, the declared tensor
    /// byte count bounded inside `[data_off, staged_len)` — every
    /// `+`/`*` on file-controlled values goes through `checked_*` and
    /// any violation is a typed refusal, never a wrong pointer or a
    /// fault (F-LLM-1-1). The f32-alignment gate stands. This is a
    /// payload window, not a header parse — the JSON block is skipped
    /// by length, never walked (F-LLM-1-6(a)).
    pub fn from_safetensors_window(
        base_ptr: *const u8,
        staged_len: usize,
        shape: Vec<usize>,
    ) -> Result<Self, WeightsError> {
        if staged_len < size_of::<u64>() {
            return Err(WeightsError::HeaderOverrun);
        }
        let n = unsafe { core::ptr::read_unaligned(base_ptr as *const u64) } as usize;
        let data_off = 8usize
            .checked_add(n)
            .ok_or(WeightsError::HeaderOverrun)?;
        if data_off > staged_len {
            return Err(WeightsError::HeaderOverrun);
        }
        let num_elements = shape
            .iter()
            .try_fold(1usize, |acc, &d| acc.checked_mul(d))
            .ok_or(WeightsError::PayloadOverrun)?;
        let tensor_bytes = num_elements
            .checked_mul(size_of::<f32>())
            .ok_or(WeightsError::PayloadOverrun)?;
        if tensor_bytes > staged_len - data_off {
            return Err(WeightsError::PayloadOverrun);
        }
        let data_ptr = unsafe { base_ptr.add(data_off) };
        if data_ptr as usize % align_of::<f32>() != 0 {
            return Err(WeightsError::MisalignedPayload);
        }
        let raw_floats =
            unsafe { core::slice::from_raw_parts(data_ptr as *const f32, num_elements) };
        Ok(Self {
            shape,
            data: Storage::Mapped(raw_floats),
        })
    }

    /// Create a new tensor with a given shape and data.
    pub fn new(shape: Vec<usize>, data: Vec<f32>) -> Self {
        let size = checked_num_elements(&shape)
            .expect("tensor shape element count overflow");
        assert_eq!(data.len(), size, "Data length does not match shape");
        Self {
            shape,
            data: Storage::Owned(AlignedF32Buf::from_slice(data.as_slice())),
        }
    }

    /// Matmul (2D x 2D), automatically selecting the safest backend.
    pub fn matmul(&self, other: &Self) -> Tensor<'static> {
        self.matmul_auto_with_backend(other).0
    }

    pub fn matmul_auto_with_backend(&self, other: &Self) -> (Tensor<'static>, MatmulBackend) {
        let (m, k, n) = checked_matmul_dims(&self.shape, &other.shape);
        let mut result = Tensor::zeros(alloc::vec![m, n]);

        let a = self.as_slice();
        let b = other.as_slice();
        let c = result.as_mut_slice();

        let backend = if can_use_avx2_f32(b, c, n) {
            unsafe { matmul_f32_avx2_tiled(a, b, c, m, k, n) };
            MatmulBackend::Avx2F32
        } else {
            matmul_scalar_into(a, b, c, m, k, n);
            MatmulBackend::Scalar
        };

        (result, backend)
    }

    pub fn matmul_scalar(&self, other: &Self) -> Tensor<'static> {
        let (m, k, n) = checked_matmul_dims(&self.shape, &other.shape);
        let mut result = Tensor::zeros(alloc::vec![m, n]);
        matmul_scalar_into(
            self.as_slice(),
            other.as_slice(),
            result.as_mut_slice(),
            m,
            k,
            n,
        );
        result
    }

    pub fn matmul_int4(&self, other: &QuantizedTensor<'_>) -> Tensor<'static> {
        self.matmul_int4_auto_with_backend(other).0
    }

    pub fn matmul_int4_auto_with_backend(
        &self,
        other: &QuantizedTensor<'_>,
    ) -> (Tensor<'static>, MatmulBackend) {
        assert_eq!(self.shape.len(), 2);
        assert_eq!(other.shape.len(), 2);
        assert_eq!(self.shape[1], other.shape[0]);

        let m = self.shape[0];
        let k = self.shape[1];
        let n = other.shape[1];
        checked_product3(m, k, n);

        let mut result = Tensor::zeros(alloc::vec![m, n]);
        let a = self.as_slice();
        let c = result.as_mut_slice();

        let backend = if can_use_avx2_int4(c, n) {
            unsafe { matmul_int4_avx2_tiled(a, other, c, m, k, n) };
            MatmulBackend::Int4Avx2
        } else {
            matmul_int4_scalar_into(a, other, c, m, k, n);
            MatmulBackend::Int4Scalar
        };

        (result, backend)
    }

    /// Add Bias (Broadcasting 1D -> 2D).
    pub fn add_bias(&mut self, bias: &Self) {
        assert_eq!(self.shape.len(), 2);
        assert_eq!(bias.shape.len(), 1);
        assert_eq!(self.shape[1], bias.shape[0]);

        let m = self.shape[0];
        let n = self.shape[1];

        let a_slice = self.as_mut_slice();
        let b_slice = bias.as_slice();

        for i in 0..m {
            for j in 0..n {
                a_slice[i * n + j] += b_slice[j];
            }
        }
    }

    pub fn relu_mut(&mut self) {
        for val in self.as_mut_slice().iter_mut() {
            if *val < 0.0 {
                *val = 0.0;
            }
        }
    }

    pub fn sigmoid_mut(&mut self) {
        for val in self.as_mut_slice().iter_mut() {
            *val = 1.0 / (1.0 + expf(-*val));
        }
    }

    pub fn tanh_mut(&mut self) {
        for val in self.as_mut_slice().iter_mut() {
            *val = tanhf(*val);
        }
    }
}

pub fn matmul_scalar_into(a: &[f32], b: &[f32], c: &mut [f32], m: usize, k: usize, n: usize) {
    assert_eq!(a.len(), m * k);
    assert_eq!(b.len(), k * n);
    assert_eq!(c.len(), m * n);

    for i in 0..m {
        for j in 0..n {
            let mut sum = 0.0;
            for l in 0..k {
                sum += a[i * k + l] * b[l * n + j];
            }
            c[i * n + j] = sum;
        }
    }
}

pub fn matmul_rows_auto_into(
    a: &[f32],
    b: &[f32],
    c: &mut [f32],
    m: usize,
    k: usize,
    n: usize,
    row_start: usize,
    row_end: usize,
) -> MatmulBackend {
    assert!(row_start <= row_end && row_end <= m);
    assert_eq!(a.len(), m * k);
    assert_eq!(b.len(), k * n);
    assert_eq!(c.len(), m * n);

    let rows = row_end - row_start;
    let a_part = &a[row_start * k..row_end * k];
    let c_part = &mut c[row_start * n..row_end * n];
    matmul_chunk_auto_into(a_part, b, c_part, rows, k, n)
}

pub fn matmul_chunk_auto_into(
    a: &[f32],
    b: &[f32],
    c: &mut [f32],
    rows: usize,
    k: usize,
    n: usize,
) -> MatmulBackend {
    assert_eq!(a.len(), rows * k);
    assert_eq!(b.len(), k * n);
    assert_eq!(c.len(), rows * n);

    if can_use_avx2_f32(b, c, n) {
        unsafe { matmul_f32_avx2_tiled(a, b, c, rows, k, n) };
        MatmulBackend::Avx2F32
    } else {
        matmul_scalar_into(a, b, c, rows, k, n);
        MatmulBackend::Scalar
    }
}

pub fn matmul_int4_scalar_into(
    a: &[f32],
    b: &QuantizedTensor<'_>,
    c: &mut [f32],
    m: usize,
    k: usize,
    n: usize,
) {
    assert_eq!(a.len(), m * k);
    assert_eq!(c.len(), m * n);

    for i in 0..m {
        for j in 0..n {
            let mut sum = 0.0;
            for l in 0..k {
                let idx = l * n + j;
                // Widen before subtracting — `nibble − zero_point`
                // is computed in i32, never i8 (F-LLM-1-4); matches
                // the upstream GGML dequant semantics.
                let q = (i32::from(b.signed_nibble(idx)) - i32::from(b.zero_point)) as f32;
                sum += a[i * k + l] * q * b.scale_for(l, j, n);
            }
            c[i * n + j] = sum;
        }
    }
}

pub fn matmul_int4_rows_auto_into(
    a: &[f32],
    b: &QuantizedTensor<'_>,
    c: &mut [f32],
    m: usize,
    k: usize,
    n: usize,
    row_start: usize,
    row_end: usize,
) -> MatmulBackend {
    assert!(row_start <= row_end && row_end <= m);
    assert_eq!(a.len(), m * k);
    assert_eq!(c.len(), m * n);

    let rows = row_end - row_start;
    let a_part = &a[row_start * k..row_end * k];
    let c_part = &mut c[row_start * n..row_end * n];
    matmul_int4_chunk_auto_into(a_part, b, c_part, rows, k, n)
}

pub fn matmul_int4_chunk_auto_into(
    a: &[f32],
    b: &QuantizedTensor<'_>,
    c: &mut [f32],
    rows: usize,
    k: usize,
    n: usize,
) -> MatmulBackend {
    assert_eq!(a.len(), rows * k);
    assert_eq!(c.len(), rows * n);

    if can_use_avx2_int4(c, n) {
        unsafe { matmul_int4_avx2_tiled(a, b, c, rows, k, n) };
        MatmulBackend::Int4Avx2
    } else {
        matmul_int4_scalar_into(a, b, c, rows, k, n);
        MatmulBackend::Int4Scalar
    }
}

pub fn rdtsc() -> u64 {
    let lo: u32;
    let hi: u32;
    unsafe {
        core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack));
    }
    ((hi as u64) << 32) | lo as u64
}

pub fn checksum(tensor: &Tensor<'_>) -> f32 {
    tensor.as_slice().iter().fold(0.0, |acc, val| acc + *val)
}

// class3-corr (F-C3C-3): Option-returning — the staged path propagates
// refusal; internal callers keep `.expect` on shapes already bounded by
// a parse-time refusal (`from_safetensors_window` proves num_elements
// fits, so downstream products of the same dims cannot wrap).
fn checked_num_elements(shape: &[usize]) -> Option<usize> {
    shape.iter().try_fold(1usize, |acc, &d| acc.checked_mul(d))
}

fn checked_matmul_dims(a_shape: &[usize], b_shape: &[usize]) -> (usize, usize, usize) {
    assert_eq!(a_shape.len(), 2);
    assert_eq!(b_shape.len(), 2);
    assert_eq!(a_shape[1], b_shape[0]);

    let m = a_shape[0];
    let k = a_shape[1];
    let n = b_shape[1];
    checked_product3(m, k, n);
    (m, k, n)
}

fn checked_product3(m: usize, k: usize, n: usize) {
    m.checked_mul(k).expect("matmul m*k overflow");
    k.checked_mul(n).expect("matmul k*n overflow");
    m.checked_mul(n).expect("matmul m*n overflow");
}

fn ptr_aligned_32<T>(ptr: *const T) -> bool {
    ptr as usize % F32_ALIGN == 0
}

fn can_use_avx2_f32(b: &[f32], c: &[f32], n: usize) -> bool {
    n % 8 == 0 && ptr_aligned_32(b.as_ptr()) && ptr_aligned_32(c.as_ptr()) && avx2_fma_available()
}

fn can_use_avx2_int4(c: &[f32], n: usize) -> bool {
    n % 8 == 0 && ptr_aligned_32(c.as_ptr()) && avx2_fma_available()
}

#[cfg(target_arch = "x86_64")]
fn avx2_fma_available() -> bool {
    let leaf1 = core::arch::x86_64::__cpuid(1);
    let has_fma = (leaf1.ecx & (1 << 12)) != 0;
    let has_xsave = (leaf1.ecx & (1 << 26)) != 0;
    let has_osxsave = (leaf1.ecx & (1 << 27)) != 0;
    let has_avx = (leaf1.ecx & (1 << 28)) != 0;
    if !(has_fma && has_xsave && has_osxsave && has_avx) {
        return false;
    }

    let xcr0 = unsafe { core::arch::x86_64::_xgetbv(0) };
    if (xcr0 & 0b110) != 0b110 {
        return false;
    }

    let leaf7 = core::arch::x86_64::__cpuid_count(7, 0);
    (leaf7.ebx & (1 << 5)) != 0
}

#[cfg(not(target_arch = "x86_64"))]
fn avx2_fma_available() -> bool {
    false
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn matmul_f32_avx2_tiled(a: &[f32], b: &[f32], c: &mut [f32], m: usize, k: usize, n: usize) {
    use core::arch::x86_64::{_mm256_fmadd_ps, _mm256_load_ps, _mm256_set1_ps, _mm256_store_ps};

    for ii in (0..m).step_by(GEMM_TILE) {
        let i_end = (ii + GEMM_TILE).min(m);
        for jj in (0..n).step_by(GEMM_TILE) {
            let j_end = (jj + GEMM_TILE).min(n);
            for kk in (0..k).step_by(GEMM_TILE) {
                let k_end = (kk + GEMM_TILE).min(k);
                for i in ii..i_end {
                    let mut j = jj;
                    while j + 8 <= j_end {
                        let mut acc = unsafe { _mm256_load_ps(c.as_ptr().add(i * n + j)) };
                        for l in kk..k_end {
                            let av = _mm256_set1_ps(a[i * k + l]);
                            let bv = unsafe { _mm256_load_ps(b.as_ptr().add(l * n + j)) };
                            acc = _mm256_fmadd_ps(av, bv, acc);
                        }
                        unsafe { _mm256_store_ps(c.as_mut_ptr().add(i * n + j), acc) };
                        j += 8;
                    }
                }
            }
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
unsafe fn matmul_f32_avx2_tiled(
    _a: &[f32],
    _b: &[f32],
    _c: &mut [f32],
    _m: usize,
    _k: usize,
    _n: usize,
) {
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn matmul_int4_avx2_tiled(
    a: &[f32],
    b: &QuantizedTensor<'_>,
    c: &mut [f32],
    m: usize,
    k: usize,
    n: usize,
) {
    use core::arch::x86_64::{
        _mm256_cvtepi32_ps, _mm256_fmadd_ps, _mm256_load_ps, _mm256_mul_ps, _mm256_set1_ps,
        _mm256_setr_epi32, _mm256_setr_ps, _mm256_store_ps,
    };

    for ii in (0..m).step_by(GEMM_TILE) {
        let i_end = (ii + GEMM_TILE).min(m);
        for jj in (0..n).step_by(GEMM_TILE) {
            let j_end = (jj + GEMM_TILE).min(n);
            for kk in (0..k).step_by(GEMM_TILE) {
                let k_end = (kk + GEMM_TILE).min(k);
                for i in ii..i_end {
                    let mut j = jj;
                    while j + 8 <= j_end {
                        let mut acc = unsafe { _mm256_load_ps(c.as_ptr().add(i * n + j)) };
                        for l in kk..k_end {
                            let base = l * n + j;
                            // i32 widening like the scalar leg
                            // (F-LLM-1-4) — the i8 subtract wraps
                            // for |nibble − zp| > 127.
                            let zp = i32::from(b.zero_point);
                            let q = _mm256_setr_epi32(
                                i32::from(b.signed_nibble(base)) - zp,
                                i32::from(b.signed_nibble(base + 1)) - zp,
                                i32::from(b.signed_nibble(base + 2)) - zp,
                                i32::from(b.signed_nibble(base + 3)) - zp,
                                i32::from(b.signed_nibble(base + 4)) - zp,
                                i32::from(b.signed_nibble(base + 5)) - zp,
                                i32::from(b.signed_nibble(base + 6)) - zp,
                                i32::from(b.signed_nibble(base + 7)) - zp,
                            );
                            let qf = _mm256_cvtepi32_ps(q);
                            let scales = match b.scales {
                                QuantScale::PerTensor(scale) => _mm256_set1_ps(scale),
                                QuantScale::PerGroup { .. } => _mm256_setr_ps(
                                    b.scale_for(l, j, n),
                                    b.scale_for(l, j + 1, n),
                                    b.scale_for(l, j + 2, n),
                                    b.scale_for(l, j + 3, n),
                                    b.scale_for(l, j + 4, n),
                                    b.scale_for(l, j + 5, n),
                                    b.scale_for(l, j + 6, n),
                                    b.scale_for(l, j + 7, n),
                                ),
                            };
                            let w = _mm256_mul_ps(qf, scales);
                            let av = _mm256_set1_ps(a[i * k + l]);
                            acc = _mm256_fmadd_ps(av, w, acc);
                        }
                        unsafe { _mm256_store_ps(c.as_mut_ptr().add(i * n + j), acc) };
                        j += 8;
                    }
                }
            }
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
unsafe fn matmul_int4_avx2_tiled(
    _a: &[f32],
    _b: &QuantizedTensor<'_>,
    _c: &mut [f32],
    _m: usize,
    _k: usize,
    _n: usize,
) {
}
