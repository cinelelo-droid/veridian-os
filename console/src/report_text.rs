//! Checked report construction shared by the native workflow models.
use crate::buffer::Buffer;
pub type Output = Buffer<1024>;
pub fn push(out: &mut Output, bytes: &[u8]) -> Result<(), &'static str> {
    if out.insert(bytes) {
        Ok(())
    } else {
        Err("Resultado excede 1024 bytes; origem mantida.")
    }
}
pub fn number(out: &mut Output, n: i64) -> Result<(), &'static str> {
    let mut digits = [0; 21];
    push(out, crate::calculator::number(n, &mut digits))
}
pub fn metric(out: &mut Output, name: &[u8], n: usize) -> Result<(), &'static str> {
    push(out, name)?;
    number(out, n as i64)?;
    push(out, b"\n")
}
