#![no_std]
#![no_main]
#[used]
#[unsafe(link_section = ".bss.oversized")]
static mut TOO_BIG: [u8; 64 * 1024 * 1024] = [0; 64 * 1024 * 1024];
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
pub extern "C" fn _start() -> ! {
    unsafe { core::ptr::write_volatile((&raw mut TOO_BIG).cast::<u8>(), 1); }
    loop { core::hint::spin_loop(); }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop { core::hint::spin_loop(); } }
