use crate::planner::KvStorageType;

#[repr(transparent)]
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub struct F16Bits(pub u16);

impl F16Bits {
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }
    pub const fn to_bits(self) -> u16 {
        self.0
    }
}

#[repr(transparent)]
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub struct Bf16Bits(pub u16);

impl Bf16Bits {
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }
    pub const fn to_bits(self) -> u16 {
        self.0
    }
}

#[repr(transparent)]
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub struct I8Kv(pub i8);

impl I8Kv {
    pub const fn new(value: i8) -> Self {
        Self(value)
    }
    pub const fn get(self) -> i8 {
        self.0
    }
}

#[repr(transparent)]
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub struct U8Kv(pub u8);

impl U8Kv {
    pub const fn new(value: u8) -> Self {
        Self(value)
    }
    pub const fn get(self) -> u8 {
        self.0
    }
}

pub trait KvElement: Copy + Default {
    const STORAGE_TYPE: KvStorageType;
    const BYTES_PER_ELEMENT: usize;
}

impl KvElement for f32 {
    const STORAGE_TYPE: KvStorageType = KvStorageType::F32;
    const BYTES_PER_ELEMENT: usize = 4;
}

impl KvElement for F16Bits {
    const STORAGE_TYPE: KvStorageType = KvStorageType::F16;
    const BYTES_PER_ELEMENT: usize = 2;
}

impl KvElement for Bf16Bits {
    const STORAGE_TYPE: KvStorageType = KvStorageType::Bf16;
    const BYTES_PER_ELEMENT: usize = 2;
}

impl KvElement for I8Kv {
    const STORAGE_TYPE: KvStorageType = KvStorageType::I8;
    const BYTES_PER_ELEMENT: usize = 1;
}

impl KvElement for U8Kv {
    const STORAGE_TYPE: KvStorageType = KvStorageType::U8;
    const BYTES_PER_ELEMENT: usize = 1;
}
