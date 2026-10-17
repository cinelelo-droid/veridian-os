//! File jobs have their own stamped channel; other applications cannot cancel them.
use crate::file_preview::Data;
use crate::files::{Root, Snapshot};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    List(Root),
    Read(Root, [u8; 32]),
    Inspect(Root, [u8; 32]),
}
#[derive(Clone, Copy)]
pub enum Content {
    Listing(Snapshot),
    Preview(Data),
    Inspection(crate::file_inspect::Report),
}
pub type Completion = crate::exchange::Completion<Content>;
pub type Exchange = crate::exchange::Exchange<Job, Content>;
impl Exchange {
    pub const fn new() -> Self {
        Self::with_initial(Job::List(Root::Disk))
    }
}
pub static EXCHANGE: Exchange = Exchange::new();
