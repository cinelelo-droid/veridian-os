//! `run ping <host> [count]`: ICMP echo through the `net` service. Exits 0
//! when at least one reply came back.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::{exit, sched_now_us, yield_now};
use veridian_net_client::{args, dec_arg, die, Line, Net};
use veridian_shared::netd_contract::*;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

userland_rt::domain_entry!();

const PAYLOAD: u64 = 56;
const INTERVAL_US: u64 = 1_000_000;

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let args = args();
    let Some(host) = args.arg(1) else {
        die("ping", "usage: run ping <host> [count]", 2)
    };
    let count = match args.arg(2) {
        None => 4,
        a => match dec_arg(a) {
            Some(n @ 1..=100) => n,
            _ => die("ping", "count must be 1..100", 2),
        },
    };
    let net = Net::open("ping");
    let ip = net.resolve_or_die("ping", host.as_bytes());

    Line::new()
        .str("PING ")
        .str(host)
        .str(" (")
        .ip(ip)
        .str("): ")
        .dec(PAYLOAD)
        .str(" data bytes")
        .end();
    let (mut received, mut sum) = (0u64, 0u64);
    let mut seq = 0;
    while seq < count {
        seq += 1;
        let start = sched_now_us();
        let mut r = net.call(&[NET_OP_PING, ip, seq, PAYLOAD, 0, 0, 0, 0]);
        if r.status == NET_OK {
            r = net.poll(&[NET_OP_PING_POLL, 0, 0, 0, 0, 0, 0, 0], 10_000_000);
        }
        let mut line = Line::new();
        if r.status == NET_OK {
            received += 1;
            sum += r.word;
            line.str("reply from ").ip(ip).str(": seq=").dec(seq).str(" time=").ms(r.word);
        } else {
            line.str("seq=").dec(seq).str(": ").str(net_status_name(r.status));
        }
        line.end();
        while seq < count && sched_now_us().saturating_sub(start) < INTERVAL_US {
            yield_now();
        }
    }
    net.bye();
    let mut line = Line::new();
    line.str("ping: sent=").dec(count).str(" received=").dec(received);
    line.str(" lost=").dec(count - received);
    if received > 0 {
        line.str(" avg=").ms(sum / received);
    }
    line.end();
    exit(if received > 0 { 0 } else { 1 })
}
