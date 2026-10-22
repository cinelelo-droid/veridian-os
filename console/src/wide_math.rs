//! Checked unsigned wide division, local to the console image.
//!
//! The agent linker retains every section from an extracted archive object.
//! Resolving one 128-bit division from compiler_builtins therefore also retains
//! its unused floating-point library. Supply the actual integer operation here,
//! following userland_rt's local-memory-libcall precedent, without changing it.

/// Quotient and remainder with no wide division, multiplication or allocation.
/// The aligned divisor never exceeds the numerator, including at u128::MAX.
pub fn divide(numerator: u128, denominator: u128) -> Option<(u128, u128)> {
    if denominator == 0 {
        return None;
    }
    if numerator < denominator {
        return Some((0, numerator));
    }
    if numerator <= u64::MAX as u128 {
        let (n, d) = (numerator as u64, denominator as u64);
        return Some((u128::from(n / d), u128::from(n % d)));
    }
    let mut divisor = denominator;
    let mut bit = 1u128;
    while divisor <= numerator >> 1 {
        divisor <<= 1;
        bit <<= 1;
    }
    let (mut quotient, mut remainder) = (0, numerator);
    loop {
        if remainder >= divisor {
            remainder -= divisor;
            quotient |= bit;
        }
        if bit == 1 {
            break;
        }
        divisor >>= 1;
        bit >>= 1;
    }
    Some((quotient, remainder))
}

// Host tests intentionally use the platform's independent division runtime as
// their oracle. Only the native console exports the compiler libcall names.
#[cfg(target_os = "none")]
#[allow(improper_ctypes_definitions)]
#[unsafe(no_mangle)]
pub extern "C" fn __udivti3(n: u128, d: u128) -> u128 {
    divide(n, d).expect("division by zero").0
}
#[cfg(target_os = "none")]
#[allow(improper_ctypes_definitions)]
#[unsafe(no_mangle)]
pub extern "C" fn __umodti3(n: u128, d: u128) -> u128 {
    divide(n, d).expect("division by zero").1
}

// Keep operator probes separate so LLVM emits each real wide operation instead
// of combining / and % into another archive libcall. Opaque callers also prevent
// constant-folding the test inputs or substituting the checked model directly.
#[cfg(target_os = "none")]
#[inline(never)]
fn quotient_probe(n: u128, d: u128) -> u128 {
    n / d
}
#[cfg(target_os = "none")]
#[inline(never)]
fn remainder_probe(n: u128, d: u128) -> u128 {
    n % d
}

/// Exercise the emitted C ABI once at native startup, through opaque pointers.
/// Algebraic expected values are independent of the operation under test.
#[cfg(target_os = "none")]
#[inline(never)]
pub fn native_self_check() -> bool {
    let cases = [
        (u128::MAX, 1, u128::MAX, 0),
        (u128::MAX, u128::MAX, 1, 0),
        (u128::MAX, 3, 0x55555555555555555555555555555555, 0),
        (u128::MAX, (1u128 << 64) + 1, u64::MAX as u128, 0),
        (1u128 << 127, 1u128 << 64, 1u128 << 63, 0),
        ((1u128 << 127) + 7, 1u128 << 127, 1, 7),
        (123, 100, 1, 23),
        (0, 1, 0, 0),
    ];
    let quotient = core::hint::black_box(__udivti3 as extern "C" fn(u128, u128) -> u128);
    let remainder = core::hint::black_box(__umodti3 as extern "C" fn(u128, u128) -> u128);
    let compiled_quotient = core::hint::black_box(quotient_probe as fn(u128, u128) -> u128);
    let compiled_remainder = core::hint::black_box(remainder_probe as fn(u128, u128) -> u128);
    cases.into_iter().all(|(n, d, q, r)| {
        quotient(core::hint::black_box(n), core::hint::black_box(d)) == q
            && remainder(core::hint::black_box(n), core::hint::black_box(d)) == r
            && compiled_quotient(core::hint::black_box(n), core::hint::black_box(d)) == q
            && compiled_remainder(core::hint::black_box(n), core::hint::black_box(d)) == r
    })
}
