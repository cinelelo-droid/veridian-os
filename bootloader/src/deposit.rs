//! Candidate ownership for the single-threaded, pre-ExitBootServices loader.
//! Selection is advisory; only successful address allocations confer ownership.

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ClaimOutcome {
    Claimed,
    Rejected { at: u64 },
}

/// Keep a successful candidate. On refusal, release only its own claimed
/// prefix, in reverse order. Propagate any release failure before a retry.
/// The caller supplies a nonempty, page-aligned range without address wrap.
pub(crate) fn claim_candidate<E>(
    base: u64,
    pages: usize,
    mut allocate: impl FnMut(u64) -> bool,
    mut release: impl FnMut(u64) -> Result<(), E>,
) -> Result<ClaimOutcome, E> {
    assert!(base != 0 && base % 4096 == 0 && pages != 0);
    let span = u64::try_from(pages).ok().and_then(|p| p.checked_mul(4096));
    assert!(span.and_then(|s| base.checked_add(s)).is_some());
    for index in 0..pages {
        let phys = base + index as u64 * 4096;
        if !allocate(phys) {
            for claimed in (0..index).rev() {
                release(base + claimed as u64 * 4096)?;
            }
            return Ok(ClaimOutcome::Rejected { at: phys });
        }
    }
    Ok(ClaimOutcome::Claimed)
}
