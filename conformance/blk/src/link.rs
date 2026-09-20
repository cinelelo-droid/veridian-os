#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinkError {
    Closed,
    Timeout,
}

pub trait D3Link {
    fn hello(&mut self) -> Result<(), LinkError>;
    fn send(&mut self, msg: &[u64; 8]) -> Result<(), LinkError>;
    fn recv(&mut self) -> Result<[u64; 8], LinkError>;
}
