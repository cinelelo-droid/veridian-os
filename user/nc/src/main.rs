//! `run nc <host> <port> <text>`: send one UDP datagram and print the
//! first reply (lane-19's `nc` verb as a program). Exits 1 on no reply.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::exit;
use veridian_net_client::{args, dec_arg, die, Line, Net};
use veridian_shared::netd_contract::*;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

userland_rt::domain_entry!();

const REPLY_WAIT_US: u64 = 5_000_000;

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let args = args();
    let (Some(host), Some(port @ 1..=65535), Some(text)) =
        (args.arg(1), dec_arg(args.arg(2)), args.arg(3))
    else {
        die("nc", "usage: run nc <host> <port> <text>  (UDP)", 2)
    };
    let net = Net::open("nc");
    let ip = net.resolve_or_die("nc", host.as_bytes());
    let result = exchange(&net, ip, port as u16, text.as_bytes());
    net.bye();
    match result {
        Ok(()) => exit(0),
        Err(status) => die("nc", net_status_name(status), 1),
    }
}

fn exchange(net: &Net, ip: u64, port: u16, text: &[u8]) -> Result<(), u16> {
    let mut sock = net.connect(NET_KIND_UDP, ip, port)?;
    sock.send(text, true)?;
    let mut line = Line::new();
    line.str("nc: sent ").dec(text.len() as u64).str(" bytes to ").ip(ip).str(":").dec(port as u64);
    line.end();
    line.str("nc: reply: ");
    loop {
        // UDP has no end of stream.
        let Some(chunk) = sock.recv(REPLY_WAIT_US)? else { break };
        if line.room() <= chunk.len {
            line.flush();
        }
        line.bytes(chunk.bytes.get(..chunk.len).unwrap_or(&[]));
        if chunk.last {
            break;
        }
    }
    line.end();
    sock.close();
    Ok(())
}
