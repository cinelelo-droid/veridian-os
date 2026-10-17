//! Keep the debug-print transport in one place instead of cloning it at each call.
//! Same syscall, bytes and ordering; no formatting allocation or extra IPC.
#[inline(never)]
pub fn print(value: &str) {
    libveridian::syscalls::print(value);
}
