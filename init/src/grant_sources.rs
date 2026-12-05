use core::sync::atomic::{AtomicUsize, Ordering};

pub(crate) fn try_retype_from_sources<F>(
    sources: &[u64],
    next_source: &AtomicUsize,
    mut retype: F,
) -> bool
where
    F: FnMut(u64) -> bool,
{
    if sources.is_empty() {
        return false;
    }
    let start = next_source.load(Ordering::Relaxed) % sources.len();
    for offset in 0..sources.len() {
        let source_idx = (start + offset) % sources.len();
        if retype(sources[source_idx]) {
            next_source.store(source_idx, Ordering::Relaxed);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::try_retype_from_sources;
    use core::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn retries_fallback_sources_then_starts_at_last_success() {
        let sources = [24, 25, 26, 27, 28];
        let next_source = AtomicUsize::new(0);
        let mut attempts = [u64::MAX; 5];
        let mut count = 0;

        assert!(try_retype_from_sources(&sources, &next_source, |source| {
            attempts[count] = source;
            count += 1;
            source == 26
        }));
        assert_eq!(&attempts[..count], &[24, 25, 26]);
        assert_eq!(next_source.load(Ordering::Relaxed), 2);

        count = 0;
        assert!(try_retype_from_sources(&sources, &next_source, |source| {
            attempts[count] = source;
            count += 1;
            source == 26
        }));
        assert_eq!(&attempts[..count], &[26]);
    }

    #[test]
    fn all_sources_failed_is_bounded_and_preserves_full_fallback() {
        let sources = [24, 25, 26, 27, 28];
        let next_source = AtomicUsize::new(3);
        let mut attempts = [u64::MAX; 5];
        let mut count = 0;

        assert!(!try_retype_from_sources(&sources, &next_source, |source| {
            attempts[count] = source;
            count += 1;
            false
        }));
        assert_eq!(&attempts, &[27, 28, 24, 25, 26]);
        assert_eq!(next_source.load(Ordering::Relaxed), 3);
    }
}
