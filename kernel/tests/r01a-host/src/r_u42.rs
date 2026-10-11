//! Execute the actual U42 native shared-arena storage tests.
//! The provider/copy integration driver additionally executes the real
//! dispatcher, session table, client codec and bounded pull machinery.

#[path = "../../../../tmpfs/src/storage.rs"]
mod storage;
