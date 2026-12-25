//! Client side of the `net` service (`shared::netd_contract`) for spawned
//! programs: connect, bounded polling, and line output.
//!
//! No slice indexing or formatting: a panic site drags `core::fmt` into
//! the image, and a spawned program has 24 pages.

#![no_std]

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{exit, print, sched_now_us, thread_arg0, yield_now};
use libveridian::types::{MessageRegisters, RecvOutput};
use userland_rt::{call_deadline_us, corroborate_ddenv_zero, ddenv_args, entry_rdi, lookup_service};
use veridian_shared::ddenv::DdenvArgs;
use veridian_shared::netd_contract::*;
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

/// netd answers every op without waiting; this only bounds a dead netd.
const CALL_TIMEOUT_US: u64 = 5_000_000;

/// One console line, written with a single print so other domains'
/// output cannot land inside it.
pub struct Line {
    buf: [u8; 160],
    len: usize,
}

impl Default for Line {
    fn default() -> Self {
        Self::new()
    }
}

impl Line {
    pub const fn new() -> Self {
        Self { buf: [0; 160], len: 0 }
    }
    /// Append one byte; anything that is not printable ASCII becomes `?`
    /// (network data must not reach the terminal as control codes).
    pub fn byte(&mut self, b: u8) -> &mut Self {
        let b = if (b' '..=b'~').contains(&b) || b == b'\n' || b == b'\t' { b } else { b'?' };
        if let Some(slot) = self.buf.get_mut(self.len) {
            *slot = b;
            self.len += 1;
        }
        self
    }
    pub fn bytes(&mut self, s: &[u8]) -> &mut Self {
        for b in s {
            self.byte(*b);
        }
        self
    }
    pub fn str(&mut self, s: &str) -> &mut Self {
        self.bytes(s.as_bytes())
    }
    pub fn dec(&mut self, mut v: u64) -> &mut Self {
        let mut digits = [0u8; 20];
        let mut n = 0usize;
        loop {
            if let Some(d) = digits.get_mut(n) {
                *d = b'0' + (v % 10) as u8;
            }
            n += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while n > 0 {
            n -= 1;
            self.byte(digits.get(n).copied().unwrap_or(b'?'));
        }
        self
    }
    pub fn hex(&mut self, v: u64, digits: u32) -> &mut Self {
        let mut i = digits;
        while i > 0 {
            i -= 1;
            let nib = (v >> (i * 4)) as u8 & 0xF;
            self.byte(if nib < 10 { b'0' + nib } else { b'a' + nib - 10 });
        }
        self
    }
    pub fn ip(&mut self, ip: u64) -> &mut Self {
        let mut shift = 32;
        while shift > 0 {
            shift -= 8;
            self.dec((ip >> shift) & 0xFF);
            if shift > 0 {
                self.byte(b'.');
            }
        }
        self
    }
    /// Milliseconds with three decimals.
    pub fn ms(&mut self, us: u64) -> &mut Self {
        self.dec(us / 1000).byte(b'.');
        let frac = us % 1000;
        self.dec(frac / 100).dec(frac / 10 % 10).dec(frac % 10).str(" ms")
    }
    pub fn room(&self) -> usize {
        self.buf.len() - self.len
    }
    /// Print and clear.
    pub fn flush(&mut self) {
        if let Some(Ok(s)) = self.buf.get(..self.len).map(core::str::from_utf8) {
            print(s);
        }
        self.len = 0;
    }
    /// Newline, then [`flush`](Self::flush).
    pub fn end(&mut self) {
        // Keep the newline even when the line was truncated.
        self.len = self.len.min(self.buf.len() - 1);
        self.byte(b'\n').flush();
    }
}

/// The spawn arguments, or exit: not started by the pm door.
pub fn args() -> &'static DdenvArgs {
    let rdi = entry_rdi();
    if rdi == DDENV_MAP_VADDR && thread_arg0() == DDENV_MAP_VADDR && corroborate_ddenv_zero(rdi) {
        if let Some(a) = ddenv_args(rdi) {
            return a;
        }
    }
    die("net", "not a program spawn", 125)
}

/// Print `who: why` and exit with `code`.
pub fn die(who: &str, why: &str, code: i32) -> ! {
    Line::new().str(who).str(": ").str(why).end();
    exit(code)
}

pub struct Net {
    ep: u64,
}

impl Net {
    /// Find the service. `None` when it is not registered (no NIC).
    pub fn find() -> Option<Net> {
        let ep = lookup_service(DOMAIN_SERVICE_REGISTRY_SLOT, NETD_SERVICE_NAME, 16);
        (ep != u64::MAX).then_some(Net { ep })
    }

    /// Find the service, wait for its address and open a session, or exit
    /// with a message.
    pub fn open(who: &str) -> Net {
        let Some(net) = Net::find() else {
            die(who, "no network service (no supported NIC)", 2)
        };
        if !net.wait_configured(15_000_000) {
            die(who, "network interface has no address", 2);
        }
        let hello = net.call(&[NET_OP_HELLO, 0, 0, 0, 0, 0, 0, 0]);
        if hello.status != NET_OK {
            die(who, net_status_name(hello.status), 2);
        }
        net
    }

    pub fn call(&self, words: &[u64; 8]) -> NetReply {
        let mut msg = MessageRegisters::new();
        msg.words = *words;
        msg.info.length = 8;
        let mut out = RecvOutput::new();
        let word = call_deadline_us(self.ep, &msg, &mut out, CALL_TIMEOUT_US);
        NetReply::from_wire(out.label, word)
    }

    pub fn info(&self, field: u64) -> u64 {
        let r = self.call(&[NET_OP_INFO, field, 0, 0, 0, 0, 0, 0]);
        if r.status == NET_OK { r.word } else { 0 }
    }

    pub fn wait_configured(&self, budget_us: u64) -> bool {
        let end = sched_now_us().saturating_add(budget_us);
        while self.info(NET_INFO_STATE) & NET_STATE_CONFIGURED == 0 {
            if sched_now_us() >= end {
                return false;
            }
            yield_now();
        }
        true
    }

    /// Repeat an op while it answers PENDING, for at most `budget_us`.
    pub fn poll(&self, words: &[u64; 8], budget_us: u64) -> NetReply {
        let end = sched_now_us().saturating_add(budget_us);
        loop {
            let r = self.call(words);
            if r.status != NET_PENDING {
                return r;
            }
            if sched_now_us() >= end {
                return NetReply::err(NET_ERR_TIMEOUT);
            }
            yield_now();
        }
    }

    /// Dotted quad, or a DNS A query.
    pub fn resolve(&self, host: &[u8]) -> Result<u64, u16> {
        if let Some(ip) = parse_ipv4_text(host) {
            return Ok(ip as u64);
        }
        if host.len() > NET_NAME_MAX {
            return Err(NET_ERR_BAD_REQUEST);
        }
        let [a, b, c, d, e, f] = pack_bytes::<6>(host);
        let r = self.call(&[NET_OP_RESOLVE, host.len() as u64, a, b, c, d, e, f]);
        if r.status != NET_OK {
            return Err(r.status);
        }
        let r = self.poll(&[NET_OP_RESOLVE_POLL, 0, 0, 0, 0, 0, 0, 0], 30_000_000);
        if r.status == NET_OK { Ok(r.word) } else { Err(r.status) }
    }

    /// Resolve or exit with a message naming the host.
    pub fn resolve_or_die(&self, who: &str, host: &[u8]) -> u64 {
        match self.resolve(host) {
            Ok(ip) => ip,
            Err(status) => {
                Line::new()
                    .str(who)
                    .str(": ")
                    .bytes(host)
                    .str(": ")
                    .str(net_status_name(status))
                    .end();
                self.bye();
                exit(1)
            }
        }
    }

    /// Open a socket and wait until it is usable.
    pub fn connect(&self, kind: u64, ip: u64, port: u16) -> Result<Sock<'_>, u16> {
        let r = self.call(&[NET_OP_OPEN, kind, ip, port as u64, 0, 0, 0, 0]);
        if r.status != NET_OK {
            return Err(r.status);
        }
        let sock = Sock { net: self, id: r.word, sent: 0, received: 0 };
        let s = self.poll(&[NET_OP_STATUS, sock.id, 0, 0, 0, 0, 0, 0], 30_000_000);
        if s.status == NET_OK { Ok(sock) } else { Err(s.status) }
    }

    pub fn bye(&self) {
        let _ = self.call(&[NET_OP_BYE, 0, 0, 0, 0, 0, 0, 0]);
    }
}

pub struct Sock<'a> {
    net: &'a Net,
    id: u64,
    sent: u64,
    received: u64,
}

/// One received chunk.
pub struct Chunk {
    pub bytes: [u8; NET_RECV_CHUNK],
    pub len: usize,
    /// UDP: the datagram ends here.
    pub last: bool,
}

impl Sock<'_> {
    /// Send everything, in order. `datagram` stages the chunks as one UDP
    /// datagram.
    pub fn send(&mut self, data: &[u8], datagram: bool) -> Result<(), u16> {
        let mut rest = data;
        while !rest.is_empty() {
            let n = rest.len().min(NET_SEND_CHUNK);
            let (chunk, tail) = rest.split_at_checked(n).unwrap_or((rest, &[]));
            let more = if datagram && !tail.is_empty() { NET_SEND_MORE } else { 0 };
            let [a, b, c, d] = pack_bytes::<4>(chunk);
            let words = [NET_OP_SEND, self.id, self.sent, n as u64 | more, a, b, c, d];
            let r = self.net.poll(&words, 30_000_000);
            if r.status != NET_OK {
                return Err(r.status);
            }
            // TCP may take part of a chunk.
            let taken = r.word.saturating_sub(self.sent) as usize;
            self.sent = r.word;
            rest = rest.get(taken..).unwrap_or(&[]);
        }
        Ok(())
    }

    /// Next bytes, or `Ok(None)` at an orderly end of stream.
    pub fn recv(&mut self, budget_us: u64) -> Result<Option<Chunk>, u16> {
        let words = [NET_OP_RECV, self.id, self.received, 0, 0, 0, 0, 0];
        let r = self.net.poll(&words, budget_us);
        match r.status {
            NET_OK => {
                let len = ((r.aux & 0xFF) as usize).min(NET_RECV_CHUNK);
                self.received += len as u64;
                Ok(Some(Chunk {
                    bytes: r.word.to_le_bytes(),
                    len,
                    last: r.aux & NET_AUX_LAST != 0,
                }))
            }
            NET_EOF => Ok(None),
            e => Err(e),
        }
    }

    pub fn close(self) {
        let _ = self.net.call(&[NET_OP_CLOSE, self.id, 0, 0, 0, 0, 0, 0]);
    }
}

/// Decimal argument, `None` when absent or malformed.
pub fn dec_arg(a: Option<&str>) -> Option<u64> {
    let text = a?;
    if text.is_empty() || text.len() > 9 {
        return None;
    }
    let mut v = 0u64;
    for b in text.bytes() {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (b - b'0') as u64;
    }
    Some(v)
}
