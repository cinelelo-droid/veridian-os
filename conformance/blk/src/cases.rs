use veridian_shared::{d3_contract as d3, g3_contract as g3};

use crate::link::{D3Link, LinkError, Observability};

pub const CASE_COUNT: usize = 10;

/// 29.7b (29-rev F-29-02): bits reported as `n/a-wire` on the verdict
/// cell — the sub-assertions the transport could not carry (P29-R4:
/// honest marking over vacuous assertion).
pub const NA_CHUNK_OFFSET: u8 = 0x1;
pub const NA_CHUNK_PAD: u8 = 0x2;
pub const NA_TERMINATOR_PAYLOAD: u8 = 0x4;
pub const NA_POST_TERMINAL: u8 = 0x8;

/// The (bit, name) pairs `table::render` expands into the
/// `n/a-wire:<csv>` verdict field.
pub const NA_NAMES: [(u8, &'static str); 4] = [
    (NA_CHUNK_OFFSET, "chunk-offset"),
    (NA_CHUNK_PAD, "chunk-pad"),
    (NA_TERMINATOR_PAYLOAD, "term-payload"),
    (NA_POST_TERMINAL, "post-term"),
];

pub struct Config {
    pub scratch_lba: u64,
    pub backing_sectors: u64,
    pub fresh_provider: bool,
    /// 29.7b (F-29-02): the deterministic LBA-0 image prefix the
    /// `load-*` cases verify byte-for-byte — the wire CAN observe the
    /// returned payload, so a passing load carries the image, not just
    /// the framing. `None` where the image content isn't known.
    pub lba0_prefix: Option<&'static [u8]>,
    /// 29.7b: a byte generator for a fully deterministic image — when
    /// set, `load-*` checks EVERY returned byte for any LBA (loopback;
    /// the real D1 image gets the prefix + non-trivial-body check).
    pub expected_image_byte: Option<fn(usize) -> u8>,
}

pub struct Verdict {
    pub case: &'static str,
    pub outcome: Outcome,
    /// `NA_*` bits — sub-assertions skipped as unobservable.
    pub wire_na: u8,
}

pub enum Outcome {
    Pass,
    Fail(&'static str),
    Skip(&'static str),
}

fn pass(case: &'static str, wire_na: u8) -> Verdict {
    Verdict {
        case,
        outcome: Outcome::Pass,
        wire_na,
    }
}

fn fail(case: &'static str, reason: &'static str, wire_na: u8) -> Verdict {
    Verdict {
        case,
        outcome: Outcome::Fail(reason),
        wire_na,
    }
}

fn skip(case: &'static str, reason: &'static str) -> Verdict {
    Verdict {
        case,
        outcome: Outcome::Skip(reason),
        wire_na: 0,
    }
}

fn send<L: D3Link>(link: &mut L, msg: [u64; 8]) -> Result<(), &'static str> {
    link.send(&msg).map_err(|_| "link send failed")
}

fn recv<L: D3Link>(link: &mut L) -> Result<[u64; 8], &'static str> {
    link.recv().map_err(|_| "link receive failed")
}

fn expect_opcode<L: D3Link>(
    link: &mut L,
    opcode: u64,
    reason: &'static str,
) -> Result<[u64; 8], &'static str> {
    let msg = recv(link)?;
    if msg[0] == opcode {
        Ok(msg)
    } else {
        Err(reason)
    }
}

/// Returns the `NA_*` bits for the sub-assertions the transport
/// couldn't carry — unobservable fields are reported, not asserted.
fn expect_err<L: D3Link>(
    link: &mut L,
    obs: Observability,
) -> Result<u8, &'static str> {
    let msg = expect_opcode(link, d3::D3_OP_ERR, "expected ERR")?;
    let mut na = 0u8;
    if obs.terminator_payload {
        if msg[1..].iter().any(|word| *word != 0) {
            return Err("ERR payload was not zero");
        }
    } else {
        na |= NA_TERMINATOR_PAYLOAD;
    }
    if obs.post_terminal {
        match link.recv() {
            Err(LinkError::Timeout) => {}
            Err(LinkError::Closed) => return Err("link closed after ERR"),
            Ok(_) => return Err("extra message after ERR"),
        }
    } else {
        na |= NA_POST_TERMINAL;
    }
    Ok(na)
}

/// Returns the `NA_*` bits for the sub-assertions the transport
/// couldn't carry — unobservable fields are reported, not asserted.
fn expect_done<L: D3Link>(
    link: &mut L,
    obs: Observability,
) -> Result<u8, &'static str> {
    let msg = expect_opcode(link, d3::D3_OP_DONE, "expected DONE")?;
    let mut na = 0u8;
    if obs.terminator_payload {
        if msg[1..].iter().any(|word| *word != 0) {
            return Err("DONE payload was not zero");
        }
    } else {
        na |= NA_TERMINATOR_PAYLOAD;
    }
    if obs.post_terminal {
        match link.recv() {
            Err(LinkError::Timeout) => {}
            Err(LinkError::Closed) => return Err("link closed after DONE"),
            Ok(_) => return Err("extra message after DONE"),
        }
    } else {
        na |= NA_POST_TERMINAL;
    }
    Ok(na)
}

fn validate_chunk(
    msg: &[u64; 8],
    byte_off: usize,
    total_bytes: usize,
    output: &mut [u8; 2048],
    obs: Observability,
) -> Result<u8, &'static str> {
    if msg[0] != d3::D3_OP_CHUNK {
        return Err("expected CHUNK");
    }
    let mut na = 0u8;
    if obs.chunk_offset {
        if msg[1] as usize != byte_off {
            return Err("chunk offset mismatch");
        }
    } else {
        na |= NA_CHUNK_OFFSET;
    }
    for i in 0..d3::D3_CHUNK_DATA_WORDS {
        let start = byte_off + i * 8;
        let bytes = msg[2 + i].to_le_bytes();
        if start >= total_bytes {
            if obs.chunk_pad && bytes.iter().any(|byte| *byte != 0) {
                return Err("chunk padding was not zero");
            }
            continue;
        }
        let copy_len = core::cmp::min(8, total_bytes - start);
        output[start..start + copy_len].copy_from_slice(&bytes[..copy_len]);
        if obs.chunk_pad && bytes[copy_len..].iter().any(|byte| *byte != 0) {
            return Err("chunk tail padding was not zero");
        }
    }
    if !obs.chunk_pad {
        na |= NA_CHUNK_PAD;
    }
    Ok(na)
}

fn load_range<L: D3Link>(
    link: &mut L,
    lba: u64,
    count: u64,
    output: &mut [u8; 2048],
    obs: Observability,
) -> Result<u8, &'static str> {
    let total_bytes = (count as usize) * 512;
    let expected_chunks = total_bytes.div_ceil(d3::D3_CHUNK_BYTES);
    let mut na = 0u8;
    send(link, [d3::D3_OP_LOAD_RANGE, lba, count, 0, 0, 0, 0, 0])?;
    for chunk in 0..expected_chunks {
        let msg = recv(link)?;
        na |= validate_chunk(&msg, chunk * d3::D3_CHUNK_BYTES, total_bytes, output, obs)?;
    }
    na |= expect_done(link, obs)?;
    Ok(na)
}

/// 29.7b (F-29-02): the `load-*` payload-content check — the wire CAN
/// observe the returned bytes, so a passing load carries the image,
/// not just well-formed framing. A byte generator checks every byte;
/// otherwise the LBA-0 loads verify the deterministic prefix and a
/// non-trivial body (a zeroed or absent stream satisfies neither).
fn check_load_content(
    cfg: &Config,
    lba: u64,
    output: &[u8],
    total_bytes: usize,
) -> Result<(), &'static str> {
    if let Some(expected) = cfg.expected_image_byte {
        let base = (lba as usize) * 512;
        if output[..total_bytes]
            .iter()
            .enumerate()
            .any(|(i, byte)| *byte != expected(base + i))
        {
            return Err("load payload diverged from the image");
        }
        return Ok(());
    }
    if lba == 0 {
        if let Some(prefix) = cfg.lba0_prefix {
            if total_bytes < prefix.len() {
                return Err("load shorter than the pinned prefix");
            }
            if output[..prefix.len()] != *prefix {
                return Err("load payload diverged from the LBA-0 prefix");
            }
            if output[prefix.len()..total_bytes]
                .iter()
                .all(|byte| *byte == 0)
            {
                return Err("load payload is zero past the pinned prefix");
            }
        }
    }
    Ok(())
}

fn store_chunk_message(pattern: &[u8; 512], byte_off: usize) -> [u64; 8] {
    let mut msg = [0u64; 8];
    msg[0] = d3::D3_OP_STORE_CHUNK;
    msg[1] = byte_off as u64;
    for i in 0..d3::D3_CHUNK_DATA_WORDS {
        let start = byte_off + i * 8;
        if start + 8 <= pattern.len() {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&pattern[start..start + 8]);
            msg[2 + i] = u64::from_le_bytes(bytes);
        }
    }
    msg
}

pub fn run_all<L: D3Link>(link: &mut L, cfg: &Config) -> [Verdict; CASE_COUNT] {
    let obs = link.observability();
    let (no_hello, hello) = {
        let sent = if cfg.fresh_provider {
            send(link, [d3::D3_OP_LOAD_RANGE, 0, 1, 0, 0, 0, 0, 0])
        } else {
            Ok(())
        };
        let hello_result = link.hello();
        let received = if hello_result.is_ok() && cfg.fresh_provider {
            match link.recv() {
                Ok(msg) if msg[0] == d3::D3_OP_ERR => Ok(()),
                Ok(_) => Err("expected ERR after HELLO"),
                Err(_) => Err("missing pending ERR"),
            }
        } else if hello_result.is_ok() {
            Ok(())
        } else {
            Err("HELLO failed")
        };
        let no_hello = if !cfg.fresh_provider && hello_result.is_ok() {
            skip("no-hello", "provider already has a requester")
        } else {
            match (sent, &hello_result, received) {
                (Ok(()), Ok(()), Ok(())) => pass("no-hello", 0),
                (Err(reason), _, _) => fail("no-hello", reason, 0),
                (_, Err(_), _) => fail("no-hello", "HELLO failed", 0),
                (_, _, Err(reason)) => fail("no-hello", reason, 0),
            }
        };
        let hello = if hello_result.is_ok() {
            pass("hello", 0)
        } else {
            fail("hello", "HELLO failed", 0)
        };
        (no_hello, hello)
    };

    let load_single = {
        let mut output = [0u8; 2048];
        match load_range(link, 0, 1, &mut output, obs)
            .and_then(|na| check_load_content(cfg, 0, &output, 512).map(|()| na))
        {
            Ok(na) => pass("load-single-sector", na),
            Err(reason) => fail("load-single-sector", reason, 0),
        }
    };

    let load_max = {
        let mut output = [0u8; 2048];
        match load_range(link, 0, g3::D3_MAX_SECTORS, &mut output, obs).and_then(|na| {
            check_load_content(cfg, 0, &output, g3::D3_MAX_SECTORS as usize * 512).map(|()| na)
        }) {
            Ok(na) => pass("load-max-range", na),
            Err(reason) => fail("load-max-range", reason, 0),
        }
    };

    let load_zero = {
        let result = send(link, [d3::D3_OP_LOAD_RANGE, 0, 0, 0, 0, 0, 0, 0])
            .and_then(|_| expect_err(link, obs));
        match result {
            Ok(na) => pass("load-zero-count", na),
            Err(reason) => fail("load-zero-count", reason, 0),
        }
    };

    let load_oversized = {
        let result = send(
            link,
            [
                d3::D3_OP_LOAD_RANGE,
                0,
                g3::D3_MAX_SECTORS + 1,
                0,
                0,
                0,
                0,
                0,
            ],
        )
        .and_then(|_| expect_err(link, obs));
        match result {
            Ok(na) => pass("load-oversized", na),
            Err(reason) => fail("load-oversized", reason, 0),
        }
    };

    let store_readback = {
        let mut pattern = [0u8; 512];
        for (i, byte) in pattern.iter_mut().enumerate() {
            *byte = (i * 7 + cfg.scratch_lba as usize) as u8;
        }
        let mut result = Ok(0u8);
        for byte_off in (0..pattern.len()).step_by(d3::D3_CHUNK_BYTES) {
            if result.is_ok() {
                if let Err(reason) = send(link, store_chunk_message(&pattern, byte_off)) {
                    result = Err(reason);
                }
            }
        }
        if result.is_ok() {
            result = send(
                link,
                [d3::D3_OP_STORE_RANGE, cfg.scratch_lba, 1, 0, 0, 0, 0, 0],
            )
            .and_then(|_| expect_done(link, obs));
        }
        if let Ok(na) = result.as_mut() {
            let mut output = [0u8; 2048];
            match load_range(link, cfg.scratch_lba, 1, &mut output, obs) {
                Ok(load_na) => {
                    *na |= load_na;
                    if output[..pattern.len()] != pattern {
                        result = Err("readback differed from pattern");
                    }
                }
                Err(reason) => result = Err(reason),
            }
        }
        match result {
            Ok(na) => pass("store-readback", na),
            Err(reason) => fail("store-readback", reason, 0),
        }
    };

    let store_chunk_oversized = {
        let result = send(link, [d3::D3_OP_STORE_CHUNK, 2048, 0, 0, 0, 0, 0, 0])
            .and_then(|_| expect_err(link, obs));
        match result {
            Ok(na) => pass("store-chunk-oversized", na),
            Err(reason) => fail("store-chunk-oversized", reason, 0),
        }
    };

    let unknown = {
        let result = send(link, [0x99, 0, 0, 0, 0, 0, 0, 0]).and_then(|_| expect_err(link, obs));
        match result {
            Ok(na) => pass("unknown-op", na),
            Err(reason) => fail("unknown-op", reason, 0),
        }
    };

    let device_io = if cfg.backing_sectors == 0 {
        skip("device-io", "backing size unknown")
    } else {
        let result = send(
            link,
            [d3::D3_OP_LOAD_RANGE, cfg.backing_sectors, 1, 0, 0, 0, 0, 0],
        )
        .and_then(|_| expect_err(link, obs));
        match result {
            Ok(na) => pass("device-io", na),
            Err(reason) => fail("device-io", reason, 0),
        }
    };

    [
        no_hello,
        hello,
        load_single,
        load_max,
        load_zero,
        load_oversized,
        store_readback,
        store_chunk_oversized,
        unknown,
        device_io,
    ]
}
