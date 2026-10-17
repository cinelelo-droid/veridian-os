//! Complete binary copies, with source cleanup before exclusive destination creation.
//! This private worker buffer is independent of the preview's truncated prefix.
use crate::files::Root;
use userland_rt::{streams::Error, writer};
pub const MAX: usize = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    pub root: Root,
    pub name: [u8; 32],
    pub size: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Read(Error),
    Write(writer::Failure),
}
impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Self::Read(Error::TooLarge) => "Copia grafica: maximo de 4096 bytes.",
            Self::Read(error) => error.name(),
            Self::Write(failure) if failure.creation == writer::Creation::NotCreated => {
                failure.error.name()
            }
            Self::Write(_) => "Destino pode existir incompleto; atualiza antes de agir.",
        }
    }
}
pub trait Backend {
    fn read(
        &mut self,
        path: &str,
        sink: &mut dyn FnMut(&[u8]) -> Result<(), Error>,
    ) -> Result<u64, Error>;
    fn create(&mut self, path: &str, bytes: &[u8]) -> Result<u64, writer::Failure>;
}
pub struct Buffer {
    bytes: [u8; MAX],
    len: usize,
}
impl Buffer {
    pub const fn new() -> Self {
        Self {
            bytes: [0; MAX],
            len: 0,
        }
    }
}
fn path(root: Root, name: &[u8; 32], target: &mut [u8; 36]) -> Result<usize, Error> {
    let len = name.iter().position(|&b| b == 0).unwrap_or(32);
    if len == 0 || name[len..].iter().any(|&b| b != 0) {
        return Err(Error::Malformed);
    }
    target[..4].copy_from_slice(root.path().as_bytes());
    target[4..4 + len].copy_from_slice(&name[..len]);
    let value = core::str::from_utf8(&target[..4 + len]).map_err(|_| Error::Malformed)?;
    userland_rt::streams::path(value)?;
    Ok(4 + len)
}
pub fn copy(
    backend: &mut impl Backend,
    source: Source,
    destination: [u8; 32],
    buffer: &mut Buffer,
) -> Result<u64, Failure> {
    buffer.len = 0;
    let result = (|| {
        if source.size > MAX as u64 {
            return Err(Failure::Read(Error::TooLarge));
        }
        let (mut from, mut to) = ([0; 36], [0; 36]);
        let a = path(source.root, &source.name, &mut from).map_err(Failure::Read)?;
        let b = path(Root::Ram, &destination, &mut to).map_err(Failure::Read)?;
        if from[..a] == to[..b] {
            return Err(Failure::Read(Error::Malformed));
        }
        let from = core::str::from_utf8(&from[..a]).map_err(|_| Failure::Read(Error::Malformed))?;
        let to = core::str::from_utf8(&to[..b]).map_err(|_| Failure::Read(Error::Malformed))?;
        let count = backend
            .read(from, &mut |bytes| {
                if bytes.len() > MAX - buffer.len {
                    return Err(Error::TooLarge);
                }
                let end = buffer.len + bytes.len();
                buffer.bytes[buffer.len..end].copy_from_slice(bytes);
                buffer.len = end;
                Ok(())
            })
            .map_err(Failure::Read)?;
        if count != source.size || count != buffer.len as u64 {
            return Err(Failure::Read(Error::Protocol));
        }
        let written = backend
            .create(to, &buffer.bytes[..buffer.len])
            .map_err(Failure::Write)?;
        if written != count {
            return Err(Failure::Write(writer::Failure {
                error: Error::Protocol,
                creation: writer::Creation::Created,
                acknowledged: written,
                cleanup_complete: true,
            }));
        }
        Ok(written)
    })();
    buffer.bytes.fill(0);
    buffer.len = 0;
    result
}
