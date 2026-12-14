//! Quiet filter for the shell's `[SHELL] ...` harness rows.
//!
//! The rows are written in pieces (`print(a); print(b); print("\n")`)
//! and the newline can arrive after the command's own console output,
//! so on a human terminal they splice into the data. With quiet on,
//! every print that starts a `[SHELL]` row is swallowed up to and
//! including the newline that ends that row.

/// One print segment (at most one trailing `\n`) in, a verdict out.
#[derive(Clone, Copy)]
pub struct Quiet {
    on: bool,
    open: bool,
}

impl Quiet {
    pub const fn new() -> Self {
        Quiet { on: false, open: false }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn set(&mut self, on: bool) {
        self.on = on;
        self.open = false;
    }

    /// `true` = swallow this segment. Off: never swallows.
    pub fn swallow(&mut self, seg: &str) -> bool {
        if !self.on {
            return false;
        }
        let hide = self.open || seg.starts_with("[SHELL]");
        self.open = hide && !seg.ends_with('\n');
        hide
    }
}

impl Default for Quiet {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Quiet;

    #[test]
    fn off_passes_everything() {
        let mut q = Quiet::new();
        assert!(!q.swallow("[SHELL] x\n"));
        assert!(!q.swallow("data"));
    }

    #[test]
    fn split_marker_row_is_swallowed_to_its_newline() {
        let mut q = Quiet::new();
        q.set(true);
        assert!(q.swallow("[SHELL] head name="));
        assert!(q.swallow("e"));
        assert!(q.swallow(" n="));
        assert!(q.swallow("1"));
        assert!(q.swallow("\n"));
        // the next non-marker print is user-visible again
        assert!(!q.swallow("one"));
        assert!(!q.swallow(" lines=1\n"));
    }

    #[test]
    fn whole_row_and_midline_marker() {
        let mut q = Quiet::new();
        q.set(true);
        assert!(q.swallow("[SHELL] cmd=ls\n"));
        assert!(!q.swallow("data\n"));
        assert!(!q.swallow("partial"));
        assert!(q.swallow("[SHELL] vfs epoch released\n"));
        assert!(!q.swallow("after\n"));
    }

    #[test]
    fn turning_off_closes_an_open_row() {
        let mut q = Quiet::new();
        q.set(true);
        assert!(q.swallow("[SHELL] a"));
        q.set(false);
        assert!(!q.swallow("tail\n"));
        assert!(!q.is_on());
    }
}
