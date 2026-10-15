//! Reply before optional painting. Receive failures never become service requests.
use veridian_shared::syscall_abi::is_lapse_word;
pub trait Door {
    fn receive(&mut self, out: &mut [u64; 16]) -> u64;
    fn reply(&mut self, word: u64) -> u64;
    fn failure(&mut self, word: u64);
}
pub trait Service {
    fn begin(&mut self);
    fn serve(&mut self, request: u64, out: &mut [u64; 16]) -> u64;
    fn finish(&mut self);
    fn paint(&mut self, request: u64);
}
/// Dispatch exactly once. A refused reply is reported, never replayed; the next
/// receive establishes fresh metadata. No caller reply remains owed during paint.
#[inline(never)]
pub fn step(
    door: &mut impl Door,
    service: &mut impl Service,
    request: u64,
    out: &mut [u64; 16],
) -> u64 {
    // Error-valued words can also be malformed but delivered requests. The
    // freshly cleared, complete receive metadata distinguishes those calls.
    let delivered = out[0] != 0 && (1..=8).contains(&out[2]) && out[4] == request;
    if is_lapse_word(request) && !delivered {
        door.failure(request);
        out.fill(0);
        return door.receive(out);
    }
    service.begin();
    let reply = service.serve(request, out);
    service.finish();
    let status = door.reply(reply);
    if status != 0 {
        door.failure(status);
        out.fill(0);
        return door.receive(out);
    }
    service.begin();
    service.paint(request);
    service.finish();
    out.fill(0);
    door.receive(out)
}
