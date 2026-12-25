//! `run netinfo [host]`: interface status, and optionally a DNS lookup.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::exit;
use veridian_net_client::{args, die, Line, Net};
use veridian_shared::netd_contract::*;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

userland_rt::domain_entry!();

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let args = args();
    let Some(net) = Net::find() else {
        die("netinfo", "no network service (no supported NIC)", 2)
    };
    // DHCP may still be running right after boot.
    let configured = net.wait_configured(10_000_000);
    let state = net.info(NET_INFO_STATE);
    let mut line = Line::new();
    line.str("net0: link=").str(if state & NET_STATE_LINK != 0 { "up" } else { "down" });
    line.str(" mac=");
    let mac = net.info(NET_INFO_MAC);
    let mut shift = 48;
    while shift > 0 {
        shift -= 8;
        line.hex(mac >> shift & 0xFF, 2);
        if shift > 0 {
            line.byte(b':');
        }
    }
    line.end();
    if configured {
        line.str("net0: ip=").ip(net.info(NET_INFO_IP)).str("/").dec(net.info(NET_INFO_PREFIX));
        line.str(" gateway=").ip(net.info(NET_INFO_GATEWAY));
        line.str(" dns=").ip(net.info(NET_INFO_DNS)).end();
    } else {
        line.str("net0: ip=none (no DHCP lease)").end();
    }
    line.str("net0: rx=").dec(net.info(NET_INFO_RX_FRAMES));
    line.str(" tx=").dec(net.info(NET_INFO_TX_FRAMES));
    line.str(" rx-dropped=").dec(net.info(NET_INFO_RX_DROPPED));
    line.str(" sessions=").dec(net.info(NET_INFO_SESSIONS)).end();
    if let Some(host) = args.arg(1) {
        let net = Net::open("netinfo");
        let ip = net.resolve_or_die("netinfo", host.as_bytes());
        line.str(host).str(" -> ").ip(ip).end();
        net.bye();
    }
    exit(if configured { 0 } else { 1 })
}
