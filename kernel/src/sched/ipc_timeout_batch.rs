pub struct IpcTimeoutBatch<const N: usize> {
    entries: [usize; N],
    len: usize,
}

impl<const N: usize> IpcTimeoutBatch<N> {
    pub const fn new() -> Self {
        Self {
            entries: [0; N],
            len: 0,
        }
    }

    pub fn push(&mut self, thread_idx: usize) {
        assert!(self.len < N, "IPC timeout batch capacity exceeded");
        self.entries[self.len] = thread_idx;
        self.len += 1;
    }

    pub fn for_each(&self, mut visit: impl FnMut(usize)) {
        for &thread_idx in &self.entries[..self.len] {
            visit(thread_idx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_more_than_the_former_eight_entry_limit() {
        let mut batch = IpcTimeoutBatch::<9>::new();
        for thread_idx in 0..9 {
            batch.push(thread_idx);
        }
        let mut visited = [usize::MAX; 9];
        let mut count = 0;
        batch.for_each(|thread_idx| {
            visited[count] = thread_idx;
            count += 1;
        });
        assert_eq!(visited, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(count, 9);
    }

    #[test]
    fn retains_a_full_timer_queue_without_truncation() {
        let mut batch = IpcTimeoutBatch::<256>::new();
        for thread_idx in 0..256 {
            batch.push(thread_idx);
        }
        let mut count = 0;
        batch.for_each(|thread_idx| {
            assert_eq!(thread_idx, count);
            count += 1;
        });
        assert_eq!(count, 256);
    }

    #[test]
    #[should_panic(expected = "IPC timeout batch capacity exceeded")]
    fn overflow_is_an_invariant_failure_not_silent_loss() {
        let mut batch = IpcTimeoutBatch::<1>::new();
        batch.push(7);
        batch.push(8);
    }
}
