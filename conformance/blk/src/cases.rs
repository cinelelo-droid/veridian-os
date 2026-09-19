use veridian_shared::{d3_contract as d3, g3_contract as g3};

use crate::link::{D3Link, LinkError};

pub const CASE_COUNT: usize = 10;

pub struct Config {
    pub scratch_lba: u64,
    pub backing_sectors: u64,
    pub fresh_provider: bool,
}

pub struct Verdict {
    pub case: &'static str,
    pub outcome: Outcome,
}

pub enum Outcome {
    Pass,
    Fail(&'static str),
    Skip(&'static str),
}

fn pass(case: &'static str) -> Verdict {
    Verdict {
        case,
        outcome: Outcome::Pass,
    }
}

fn fail(case: &'static str, reason: &'static str) -> Verdict {
    Verdict {
        case,
        outcome: Outcome::Fail(reason),
    }
}

fn skip(case: &'static str, reason: &'static str) -> Verdict {
    Verdict {
        case,
        outcome: Outcome::Skip(reason),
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

fn expect_err<L: D3Link>(link: &mut L) -> Result<(), &'static str> {
    let msg = expect_opcode(link, d3::D3_OP_ERR, "expected ERR")?;
    if msg[1..].iter().any(|word| *word != 0) {
        return Err("ERR payload was not zero");
    }
    match link.recv() {
        Err(LinkError::Timeout) => Ok(()),
        Err(LinkError::Closed) => Err("link closed after ERR"),
        Ok(_) => Err("extra message after ERR"),
    }
}

fn expect_done<L: D3Link>(link: &mut L) -> Result<(), &'static str> {
    let msg = expect_opcode(link, d3::D3_OP_DONE, "expected DONE")?;
    if msg[1..].iter().any(|word| *word != 0) {
        return Err("DONE payload was not zero");
    }
    match link.recv() {
        Err(LinkError::Timeout) => Ok(()),
        Err(LinkError::Closed) => Err("link closed after DONE"),
        Ok(_) => Err("extra message after DONE"),
    }
}

fn validate_chunk(
    msg: &[u64; 8],
    byte_off: usize,
    total_bytes: usize,
    output: &mut [u8; 2048],
) -> Result<(), &'static str> {
    if msg[0] != d3::D3_OP_CHUNK {
        return Err("expected CHUNK");
    }
    if msg[1] as usize != byte_off {
        return Err("chunk offset mismatch");
    }
    for i in 0..d3::D3_CHUNK_DATA_WORDS {
        let start = byte_off + i * 8;
        let bytes = msg[2 + i].to_le_bytes();
        if start >= total_bytes {
            if bytes.iter().any(|byte| *byte != 0) {
                return Err("chunk padding was not zero");
            }
            continue;
        }
        let copy_len = core::cmp::min(8, total_bytes - start);
        output[start..start + copy_len].copy_from_slice(&bytes[..copy_len]);
        if bytes[copy_len..].iter().any(|byte| *byte != 0) {
            return Err("chunk tail padding was not zero");
        }
    }
    Ok(())
}

fn load_range<L: D3Link>(
    link: &mut L,
    lba: u64,
    count: u64,
    output: &mut [u8; 2048],
) -> Result<(), &'static str> {
    let total_bytes = (count as usize) * 512;
    let expected_chunks = total_bytes.div_ceil(d3::D3_CHUNK_BYTES);
    send(link, [d3::D3_OP_LOAD_RANGE, lba, count, 0, 0, 0, 0, 0])?;
    for chunk in 0..expected_chunks {
        let msg = recv(link)?;
        validate_chunk(&msg, chunk * d3::D3_CHUNK_BYTES, total_bytes, output)?;
    }
    expect_done(link)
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
                (Ok(()), Ok(()), Ok(())) => pass("no-hello"),
                (Err(reason), _, _) => fail("no-hello", reason),
                (_, Err(_), _) => fail("no-hello", "HELLO failed"),
                (_, _, Err(reason)) => fail("no-hello", reason),
            }
        };
        let hello = if hello_result.is_ok() {
            pass("hello")
        } else {
            fail("hello", "HELLO failed")
        };
        (no_hello, hello)
    };

    let load_single = {
        let mut output = [0u8; 2048];
        match load_range(link, 0, 1, &mut output) {
            Ok(()) => pass("load-single-sector"),
            Err(reason) => fail("load-single-sector", reason),
        }
    };

    let load_max = {
        let mut output = [0u8; 2048];
        match load_range(link, 0, g3::D3_MAX_SECTORS, &mut output) {
            Ok(()) => pass("load-max-range"),
            Err(reason) => fail("load-max-range", reason),
        }
    };

    let load_zero = {
        let result =
            send(link, [d3::D3_OP_LOAD_RANGE, 0, 0, 0, 0, 0, 0, 0]).and_then(|_| expect_err(link));
        match result {
            Ok(()) => pass("load-zero-count"),
            Err(reason) => fail("load-zero-count", reason),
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
        .and_then(|_| expect_err(link));
        match result {
            Ok(()) => pass("load-oversized"),
            Err(reason) => fail("load-oversized", reason),
        }
    };

    let store_readback = {
        let mut pattern = [0u8; 512];
        for (i, byte) in pattern.iter_mut().enumerate() {
            *byte = (i * 7 + cfg.scratch_lba as usize) as u8;
        }
        let mut result = Ok(());
        for byte_off in (0..pattern.len()).step_by(d3::D3_CHUNK_BYTES) {
            if result.is_ok() {
                result = send(link, store_chunk_message(&pattern, byte_off));
            }
        }
        if result.is_ok() {
            result = send(
                link,
                [d3::D3_OP_STORE_RANGE, cfg.scratch_lba, 1, 0, 0, 0, 0, 0],
            )
            .and_then(|_| expect_done(link));
        }
        if result.is_ok() {
            let mut output = [0u8; 2048];
            result = load_range(link, cfg.scratch_lba, 1, &mut output).and_then(|_| {
                if output[..pattern.len()] == pattern {
                    Ok(())
                } else {
                    Err("readback differed from pattern")
                }
            });
        }
        match result {
            Ok(()) => pass("store-readback"),
            Err(reason) => fail("store-readback", reason),
        }
    };

    let store_chunk_oversized = {
        let result = send(link, [d3::D3_OP_STORE_CHUNK, 2048, 0, 0, 0, 0, 0, 0])
            .and_then(|_| expect_err(link));
        match result {
            Ok(()) => pass("store-chunk-oversized"),
            Err(reason) => fail("store-chunk-oversized", reason),
        }
    };

    let unknown = {
        let result = send(link, [0x99, 0, 0, 0, 0, 0, 0, 0]).and_then(|_| expect_err(link));
        match result {
            Ok(()) => pass("unknown-op"),
            Err(reason) => fail("unknown-op", reason),
        }
    };

    let device_io = if cfg.backing_sectors == 0 {
        skip("device-io", "backing size unknown")
    } else {
        let result = send(
            link,
            [d3::D3_OP_LOAD_RANGE, cfg.backing_sectors, 1, 0, 0, 0, 0, 0],
        )
        .and_then(|_| expect_err(link));
        match result {
            Ok(()) => pass("device-io"),
            Err(reason) => fail("device-io", reason),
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
