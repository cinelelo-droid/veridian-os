use alloc::vec::Vec;
use core::mem::size_of;

pub fn try_vec<T: Clone>(len: usize, value: T) -> Option<Vec<T>> {
    if len == 0 {
        return Some(Vec::new());
    }
    len.checked_mul(size_of::<T>())?;
    let mut out = Vec::new();
    out.try_reserve_exact(len).ok()?;
    out.resize(len, value);
    Some(out)
}

pub fn try_vec_default<T: Default + Clone>(len: usize) -> Option<Vec<T>> {
    try_vec(len, T::default())
}

pub fn checked_mul(a: usize, b: usize) -> Option<usize> {
    a.checked_mul(b)
}

pub fn checked_add(a: usize, b: usize) -> Option<usize> {
    a.checked_add(b)
}
