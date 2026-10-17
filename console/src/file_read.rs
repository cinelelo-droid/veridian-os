//! One streaming reader instantiation shared by previews, checksums and copies.
//! The callback runs synchronously on the existing I/O worker, once per chunk.
use userland_rt::streams::Error;

#[inline(never)]
pub fn read(path: &str, sink: &mut dyn FnMut(&[u8]) -> Result<(), Error>) -> Result<u64, Error> {
    userland_rt::services::read_file(path, sink)
}
