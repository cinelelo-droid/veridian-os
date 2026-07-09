use crate::error::{MicroTensorError, MicroTensorResult};

#[inline]
pub fn groups_per_row(k: usize, group_size: usize) -> MicroTensorResult<usize> {
    if group_size == 0 {
        return Err(MicroTensorError::InvalidGroupSize { group_size });
    }

    Ok(k / group_size + usize::from(k % group_size != 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_per_row_rounds_up_and_rejects_zero_group_size() {
        assert_eq!(groups_per_row(0, 32), Ok(0));
        assert_eq!(groups_per_row(1, 32), Ok(1));
        assert_eq!(groups_per_row(32, 32), Ok(1));
        assert_eq!(groups_per_row(33, 32), Ok(2));
        assert_eq!(
            groups_per_row(16, 0),
            Err(MicroTensorError::InvalidGroupSize { group_size: 0 })
        );
    }
}
