//! Manual state model of the guard-to-mask gap at Wave 1 c1c46da607a1.
//! This does not execute kernel source, locks, syscalls, MMIO or a scheduler.
//! Each method is one abstract step; the caller chooses their interleaving.
//! In particular, `unbound_consult` ends before `mask` starts, as the current
//! irq_line_still_bound helper releases BOUND_INTERRUPTS before returning.

#[derive(Default)]
struct Line {
    binding: Option<u64>,
    masked: bool,
    acked: bool,
}

impl Line {
    fn dead_binding() -> Self {
        Self { binding: Some(1), masked: true, acked: false }
    }

    fn evict(&mut self) -> bool {
        assert_eq!(self.binding.take(), Some(1));
        true
    }

    fn bind(&mut self) {
        assert!(self.binding.replace(2).is_none());
        self.masked = true;
        self.acked = false;
    }

    fn ack(&mut self) {
        assert_eq!(self.binding, Some(2));
        self.masked = false;
        self.acked = true;
    }

    fn unbound_consult(&self) -> bool {
        self.binding.is_none()
    }

    fn mask(&mut self) {
        self.masked = true;
    }

    fn check(&self, label: &str, acked: bool, masked: bool) {
        assert_eq!(self.binding, Some(2));
        assert_eq!((self.acked, self.masked), (acked, masked));
        println!("[{label}] binding=2 acked={acked} masked={masked}");
    }
}

fn main() {
    let mut line = Line::dead_binding();
    line.evict();
    let should_mask = line.unbound_consult(); // BOUND hold has ended
    line.bind();
    line.ack();
    if should_mask { line.mask(); }
    line.check("guard-gap", true, true); // surviving guard still permits harm

    let mut line = Line::dead_binding();
    line.evict();
    line.bind();
    line.ack();
    if line.unbound_consult() { line.mask(); }
    line.check("before-consult", true, false); // guard does protect this order

    let mut line = Line::dead_binding();
    let evicted = line.evict(); // drain's successful identity-exact eviction
    line.bind();
    line.ack();
    if evicted { line.mask(); }
    line.check("drain-evicted", true, true); // provenance does not imply freshness

    let mut line = Line::dead_binding();
    line.evict();
    if line.unbound_consult() { line.mask(); }
    line.bind();
    line.ack();
    line.check("mask-before-rebind", true, false);

    let mut line = Line::dead_binding();
    line.evict();
    let should_mask = line.unbound_consult();
    line.bind();
    if should_mask { line.mask(); }
    line.check("without-ack", false, true); // binding intentionally starts masked

    let mut line = Line::dead_binding();
    line.evict();
    line.bind();
    line.ack();
    // A proposed shape, modeled as ONE indivisible consult+effect step.
    // This says nothing about whether a real kernel implementation satisfies
    // the necessary IRQ/lock ordering, shared-line, authority or lifetime rules.
    if line.unbound_consult() { line.mask(); }
    line.check("serialized-shape-model-only", true, false);
}
