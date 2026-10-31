use core::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MicroTensorError {
    DimensionOverflow {
        lhs: usize,
        rhs: usize,
        name: &'static str,
    },
    InvalidLength {
        name: &'static str,
        got: usize,
        expected: usize,
    },
    InvalidGroupSize {
        group_size: usize,
    },
    InvalidIndex {
        name: &'static str,
        index: usize,
        extent: usize,
    },
    InvalidTileShape {
        m: usize,
        n: usize,
        k: usize,
    },
    InvalidValue {
        name: &'static str,
        value: i64,
        min: i64,
        max: i64,
    },
    SelfTest {
        name: &'static str,
    },
    UnsupportedKernel {
        name: &'static str,
    },
}

impl fmt::Display for MicroTensorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionOverflow { lhs, rhs, name } => {
                write!(
                    f,
                    "dimension overflow for {name}: {lhs} * {rhs} exceeds usize"
                )
            }
            Self::InvalidLength {
                name,
                got,
                expected,
            } => {
                write!(f, "invalid {name} length: got {got}, expected {expected}")
            }
            Self::InvalidGroupSize { group_size } => {
                write!(f, "invalid group size: got {group_size}, expected non-zero")
            }
            Self::InvalidIndex {
                name,
                index,
                extent,
            } => {
                write!(f, "invalid {name} index: got {index}, extent {extent}")
            }
            Self::InvalidTileShape { m, n, k } => {
                write!(
                    f,
                    "invalid tile shape: m={m}, n={n}, k={k}; expected all dimensions to be non-zero"
                )
            }
            Self::InvalidValue {
                name,
                value,
                min,
                max,
            } => {
                write!(f, "invalid {name} value: got {value}, expected [{min}, {max}]")
            }
            Self::SelfTest { name } => {
                write!(f, "self-test failure: {name}")
            }
            Self::UnsupportedKernel { name } => {
                write!(f, "unsupported kernel: {name}")
            }
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for MicroTensorError {}

pub type MicroTensorResult<T> = Result<T, MicroTensorError>;

#[inline]
pub fn checked_mul_len(lhs: usize, rhs: usize, name: &'static str) -> MicroTensorResult<usize> {
    lhs.checked_mul(rhs)
        .ok_or(MicroTensorError::DimensionOverflow { lhs, rhs, name })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(feature = "std"))]
    extern crate alloc;
    #[cfg(not(feature = "std"))]
    use alloc::string::ToString;

    #[test]
    fn checked_mul_len_rejects_overflow() {
        let result = checked_mul_len(usize::MAX, 2, "overflow-test");

        assert_eq!(
            result,
            Err(MicroTensorError::DimensionOverflow {
                lhs: usize::MAX,
                rhs: 2,
                name: "overflow-test",
            })
        );
    }

    #[test]
    fn checked_mul_len_accepts_valid_product() {
        assert_eq!(checked_mul_len(8, 16, "test"), Ok(128));
    }

    #[test]
    fn display_invalid_length_is_stable() {
        let err = MicroTensorError::InvalidLength {
            name: "packed_w",
            got: 3,
            expected: 4,
        };

        assert_eq!(
            err.to_string(),
            "invalid packed_w length: got 3, expected 4"
        );
    }

    #[test]
    fn display_invalid_group_size_is_stable() {
        let err = MicroTensorError::InvalidGroupSize { group_size: 0 };

        assert_eq!(
            err.to_string(),
            "invalid group size: got 0, expected non-zero"
        );
    }

    #[test]
    fn display_invalid_tile_shape_is_stable() {
        let err = MicroTensorError::InvalidTileShape { m: 0, n: 4, k: 64 };

        assert_eq!(
            err.to_string(),
            "invalid tile shape: m=0, n=4, k=64; expected all dimensions to be non-zero"
        );
    }
}
