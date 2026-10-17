//! Bounded UI intents. No renderer/model reference crosses an input thread.
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Open(crate::actions::App),
    Files,
    Terminal,
    Launcher,
    Overview,
    Activity,
    DocumentNext(bool),
    History(bool),
    Text(crate::text_navigation::Command, bool),
    Click(usize, usize),
    Pointer(crate::pointer_events::Intent),
    Key(u8),
    Navigate(crate::keyboard::Navigation),
    Edit(crate::keyboard::Edit),
    SelectEdit(crate::keyboard::Edit),
    SelectNavigate(crate::keyboard::Navigation),
}

pub struct Events {
    cells: UnsafeCell<[Event; 16]>,
    head: AtomicUsize,
    tail: AtomicUsize,
    producer: AtomicBool,
    consumer: AtomicBool,
}

// SAFETY: separate nonblocking leases serialize each side. Release/Acquire
// indices transfer disjoint slots; raw slot accesses never borrow the array.
unsafe impl Sync for Events {}

impl Events {
    /// Called by the input owner before reading a physical packet. Two slots
    /// cover a flushed pointer motion followed by its keyboard/button edge.
    pub fn room_for_packet(&self) -> bool {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Acquire);
        (tail + 16 - head - 1) % 16 >= 2
    }
    pub const fn new() -> Self {
        Self {
            cells: UnsafeCell::new([Event::Terminal; 16]),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            producer: AtomicBool::new(false),
            consumer: AtomicBool::new(false),
        }
    }

    /// Refuse contention/full capacity before publishing anything. Fifteen slots.
    pub fn push(&self, event: Event) -> bool {
        if self.producer.swap(true, Ordering::Acquire) {
            return false;
        }
        let head = self.head.load(Ordering::Relaxed);
        let next = (head + 1) % 16;
        let accepted = next != self.tail.load(Ordering::Acquire);
        if accepted {
            // SAFETY: this slot is free and this is the leased producer.
            unsafe { self.cells.get().cast::<Event>().add(head).write(event) };
            self.head.store(next, Ordering::Release);
        }
        self.producer.store(false, Ordering::Release);
        accepted
    }

    #[allow(dead_code)] // Consumers without backpressure may dequeue unconditionally.
    pub fn pop(&self) -> Option<Event> {
        self.pop_when(|_| true)
    }

    /// Leave a blocked head in place; the predicate only sees a copied intent.
    pub fn pop_when(&self, accept: impl FnOnce(Event) -> bool) -> Option<Event> {
        if self.consumer.swap(true, Ordering::Acquire) {
            return None;
        }
        let tail = self.tail.load(Ordering::Relaxed);
        let value = if tail == self.head.load(Ordering::Acquire) {
            None
        } else {
            // SAFETY: published slot, leased consumer, copied before reuse.
            let event = unsafe { self.cells.get().cast::<Event>().add(tail).read() };
            if accept(event) {
                self.tail.store((tail + 1) % 16, Ordering::Release);
                Some(event)
            } else {
                None
            }
        };
        self.consumer.store(false, Ordering::Release);
        value
    }
}
