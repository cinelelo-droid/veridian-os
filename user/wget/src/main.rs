//! `run wget http://host[:port]/path`: HTTP/1.0 GET over TCP, body on the
//! console. Arguments are joined, because the spawn door carries at most 31
//! bytes per argument: `run wget http://10.0.2.2:8000 /long/path`.
//!
//! Exit 0 only for a complete 2xx body; 1 otherwise. The summary carries
//! the byte count and CRC-32 of the raw body, since unprintable bytes are
//! shown as `?`.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::exit;
use veridian_net_client::{args, die, Line, Net, Sock};
use veridian_net_core::http::{parse_url, Head, HeadParser, Url};
use veridian_shared::netd_contract::*;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

userland_rt::domain_entry!();

const URL_MAX: usize = 7 * 31;
/// Silence longer than this ends the transfer.
const STALL_US: u64 = 20_000_000;

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let args = args();
    let mut buf = [0u8; URL_MAX];
    let mut len = 0usize;
    let mut i = 1;
    while let Some(a) = args.arg(i) {
        for b in a.bytes() {
            if let Some(slot) = buf.get_mut(len) {
                *slot = b;
                len += 1;
            }
        }
        i += 1;
    }
    let Some(url) = buf.get(..len).and_then(parse_url) else {
        die("wget", "usage: run wget http://host[:port]/path", 2)
    };
    let net = Net::open("wget");
    let ip = net.resolve_or_die("wget", url.host);
    let mut line = Line::new();
    line.str("wget: connecting to ").ip(ip).str(":").dec(url.port as u64).end();
    let result = fetch(&net, ip, &url);
    net.bye();
    match result {
        Ok(true) => exit(0),
        Ok(false) => exit(1),
        Err(why) => die("wget", why, 1),
    }
}

fn fetch(net: &Net, ip: u64, url: &Url<'_>) -> Result<bool, &'static str> {
    let mut sock = net.connect(NET_KIND_TCP, ip, url.port).map_err(net_status_name)?;
    let r = transfer(&mut sock, url);
    sock.close();
    r
}

fn transfer(sock: &mut Sock<'_>, url: &Url<'_>) -> Result<bool, &'static str> {
    for part in [
        &b"GET "[..],
        url.path,
        b" HTTP/1.0\r\nHost: ",
        url.host,
        b"\r\nUser-Agent: veridian-wget\r\nConnection: close\r\n\r\n",
    ] {
        sock.send(part, false).map_err(net_status_name)?;
    }

    let mut head = HeadParser::new();
    let mut reply: Option<(u16, Option<u64>)> = None;
    let mut line = Line::new();
    let (mut body, mut crc) = (0u64, !0u32);
    'stream: while let Some(chunk) = sock.recv(STALL_US).map_err(net_status_name)? {
        for b in chunk.bytes.iter().take(chunk.len) {
            let Some((_, expect)) = reply else {
                match head.push(*b) {
                    Head::More => {}
                    Head::Bad => return Err("not an HTTP response"),
                    Head::Done { chunked: true, .. } => return Err("chunked body not supported"),
                    Head::Done { status, content_length, .. } => {
                        line.str("wget: HTTP status ").dec(status as u64).end();
                        reply = Some((status, content_length));
                        if content_length == Some(0) {
                            break 'stream;
                        }
                    }
                }
                continue;
            };
            body += 1;
            crc = crc32(crc, *b);
            line.byte(*b);
            if *b == b'\n' || line.room() == 0 {
                line.flush();
            }
            if expect == Some(body) {
                break 'stream;
            }
        }
    }
    let Some((status, expect)) = reply else {
        return Err("connection closed before a response");
    };
    if line.room() != Line::new().room() {
        line.end();
    }
    line.str("wget: ").dec(body).str(" bytes, crc32=").hex(!crc as u64, 8).end();
    if expect.is_some_and(|n| n != body) {
        return Err("transfer truncated");
    }
    Ok((200..300).contains(&status))
}

/// CRC-32 (IEEE), one byte.
fn crc32(crc: u32, b: u8) -> u32 {
    let mut c = crc ^ b as u32;
    let mut i = 0;
    while i < 8 {
        c = if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 };
        i += 1;
    }
    c
}
