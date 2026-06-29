use alloc::vec::Vec;
use libm::{expf, sqrtf, tanhf, sinf, cosf};

#[derive(Clone)]
pub enum Storage<'a> {
    Owned(Vec<f32>),
    Mapped(&'a [f32]),
}

/// A minimalist 2D/1D tensor library for Bare-Metal AI
#[derive(Clone)]
pub struct Tensor<'a> {
    pub shape: Vec<usize>,
    pub data: Storage<'a>,
}

impl<'a> Tensor<'a> {
    /// Para ler os dados independentemente de onde vêm
    pub fn as_slice(&self) -> &[f32] {
        match &self.data {
            Storage::Owned(vec) => vec.as_slice(),
            Storage::Mapped(slice) => slice,
        }
    }

    /// Para mutar os dados (só funciona se for Owned, senão faz panic)
    pub fn as_mut_slice(&mut self) -> &mut [f32] {
        match &mut self.data {
            Storage::Owned(vec) => vec.as_mut_slice(),
            Storage::Mapped(_) => panic!("Cannot mutate a mapped tensor!"),
        }
    }

    /// Create a new tensor with a given shape, filled with zeros
    pub fn zeros(shape: Vec<usize>) -> Self {
        let size: usize = shape.iter().product();
        Self {
            shape,
            data: Storage::Owned(alloc::vec![0.0; size]),
        }
    }

    /// Parse a safetensors file directly from memory (Zero-Copy)
    pub fn from_safetensors_ptr(base_ptr: *const u8, shape: Vec<usize>) -> Self {
        // O primeiro u64 (Little Endian) é o tamanho do JSON header
        let n = unsafe { core::ptr::read_unaligned(base_ptr as *const u64) } as usize;
        
        // O início dos dados f32 vem logo após o tamanho do header (8 bytes) + tamanho da string JSON (n)
        let data_ptr = unsafe { base_ptr.add(8 + n) };
        
        let num_elements: usize = shape.iter().product();
        
        // Casting direto para f32! Zero-Copy absoluto.
        let raw_floats = unsafe {
            core::slice::from_raw_parts(data_ptr as *const f32, num_elements)
        };
        
        Self {
            shape,
            data: Storage::Mapped(raw_floats),
        }
    }

    /// Create a new tensor with a given shape and data
    pub fn new(shape: Vec<usize>, data: Vec<f32>) -> Self {
        let size: usize = shape.iter().product();
        assert_eq!(data.len(), size, "Data length does not match shape");
        Self { shape, data: Storage::Owned(data) }
    }

    /// Matmul (2D x 2D)
    pub fn matmul(&self, other: &Self) -> Tensor<'static> {
        assert_eq!(self.shape.len(), 2);
        assert_eq!(other.shape.len(), 2);
        assert_eq!(self.shape[1], other.shape[0]);

        let m = self.shape[0];
        let k = self.shape[1];
        let n = other.shape[1];

        let mut result = Tensor::zeros(alloc::vec![m, n]);

        let a_slice = self.as_slice();
        let b_slice = other.as_slice();
        let c_slice = result.as_mut_slice();

        for i in 0..m {
            for j in 0..n {
                let mut sum = 0.0;
                for l in 0..k {
                    sum += a_slice[i * k + l] * b_slice[l * n + j];
                }
                c_slice[i * n + j] = sum;
            }
        }
        result
    }

    /// Add Bias (Broadcasting 1D -> 2D)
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

    /// ReLU
    pub fn relu_mut(&mut self) {
        for val in self.as_mut_slice().iter_mut() {
            if *val < 0.0 {
                *val = 0.0;
            }
        }
    }

    /// Sigmoid
    pub fn sigmoid_mut(&mut self) {
        for val in self.as_mut_slice().iter_mut() {
            *val = 1.0 / (1.0 + expf(-*val));
        }
    }

    /// Tanh
    pub fn tanh_mut(&mut self) {
        for val in self.as_mut_slice().iter_mut() {
            *val = tanhf(*val);
        }
    }
}
