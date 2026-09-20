use veridian_shared::{d3_contract as d3, g3_contract as g3};

use crate::link::{D3Link, LinkError, Observability};

/// v1's pinned 10 + v2's additive 11 + v3's seven close/lapse legs
/// (P30-R7 — no v1/v2 row is weakened or re-speced; the new legs
/// append after `device-err-recovery` in the rendered table).
pub const CASE_COUNT: usize = 28;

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
    /// 30.5: second writable scratch — the interleave/torn legs write
    /// here so their staged-state claims never depend on the v1
    /// store-readback residue at `scratch_lba`.
    pub scratch_lba_b: u64,
    /// 30.5: third writable scratch — the rejected-commit leg lands the
    /// surviving stage here before checking the refused target (a
    /// readback of the target itself would restage and destroy the
    /// bytes under test).
    pub scratch_lba_c: u64,
    /// 30.5 (i): expected payload bytes per LBA, derived from the leg's
    /// backing image — `tools/build_d1_disk.py`'s layout on the TCG leg,
    /// the loopback model's synthetic image on host.
    pub content_pins: &'static [ContentPin],
    /// 30.5: deterministic backing byte at an absolute image index —
    /// the torn/interleave legs' stage-prior and restage expectations.
    /// Only needs to cover the ranges the cases touch (the pinned LBAs
    /// and the scratch LBAs). Distinct from `expected_image_byte`: that
    /// one gates the v1 legs' every-byte check (unset on TCG where only
    /// a prefix of the image is pinned); this one fabricates the short
    /// torn-prefix tails and is always set.
    pub image_byte: fn(usize) -> u8,
}

/// One content-pinned load leg (30.5): `LOAD_RANGE(lba, sectors)` must
/// stream bytes that match `expect` exactly (`expect.len() <=
/// sectors*512` — a prefix pin is allowed, byte-for-byte preferred).
pub struct ContentPin {
    pub lba: u64,
    pub sectors: u64,
    pub expect: &'static [u8],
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

/// 30.5: the requester's stream must be idle — no unsolicited word
/// is contract-conformant after a terminal reply. On the door wire
/// nothing arrives unasked (post-terminal traffic is unobservable),
/// so the check reports its `NA_POST_TERMINAL` bit instead of running.
fn expect_idle<L: D3Link>(
    link: &mut L,
    obs: Observability,
    reason: &'static str,
) -> Result<u8, &'static str> {
    if !obs.post_terminal {
        return Ok(NA_POST_TERMINAL);
    }
    match link.recv() {
        Err(LinkError::Timeout) => Ok(0),
        Err(LinkError::Closed) => Err("link closed"),
        Ok(_) => Err(reason),
    }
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
/// 30.5: `LOAD_RANGE(lba, count)` then verify exactly `expect.len()`
/// leading payload bytes, leaving the rest of the stream unpulled —
/// `expect` is a *prefix* pin (`expect.len() <= count*512`). The
/// requester hangs up with `abandon_stream`; the provider's pull
/// cursor resets on the next LOAD_RANGE (contract-silent — README).
/// `expect == &[]` is a stage-only load: the device bytes land in the
/// provider's staging buffer without any pull at all. The chunk
/// framing checks ride `validate_chunk` — its `NA_*` bits accumulate.
fn load_prefix<L: D3Link>(
    link: &mut L,
    lba: u64,
    count: u64,
    expect: &[u8],
    obs: Observability,
) -> Result<u8, &'static str> {
    if count == 0 || count > g3::D3_MAX_SECTORS {
        return Err("pin declares invalid sector count");
    }
    if expect.len() > count as usize * 512 {
        return Err("pin expectation exceeds range");
    }
    let total_bytes = count as usize * 512;
    send(link, [d3::D3_OP_LOAD_RANGE, lba, count, 0, 0, 0, 0, 0])?;
    let mut na = 0u8;
    let mut output = [0u8; 2048];
    let mut covered = 0usize;
    while covered < expect.len() {
        let msg = recv(link)?;
        na |= validate_chunk(&msg, covered, total_bytes, &mut output, obs)?;
        covered += d3::D3_CHUNK_BYTES;
    }
    link.abandon_stream();
    if output[..expect.len()] != *expect {
        return Err("content pin mismatch");
    }
    Ok(na)
}

/// The pinned prefix length for the v2 legs' byte-compare probes —
/// two CHUNKs span a full STORE_CHUNK-sized fill (48 B) plus 48 B of
/// whatever the stage held before it.
const PREFIX_LEN: usize = 96;

/// Expected bytes of `[fill; 48] ++ image[lba*512+48 .. lba*512+96]` —
/// the shape a torn-commit readback takes when the stage was a fresh
/// sector load plus one 48-byte STORE_CHUNK.
fn torn_expect(cfg: &Config, lba: u64, fill: u8) -> [u8; PREFIX_LEN] {
    let mut expect = [fill; PREFIX_LEN];
    for (i, byte) in expect.iter_mut().enumerate().skip(d3::D3_CHUNK_BYTES) {
        *byte = (cfg.image_byte)(lba as usize * 512 + i);
    }
    expect
}

/// Expected bytes of `image[lba*512 .. lba*512+96]` — a restaged
/// sector's leading bytes.
fn image_prefix(cfg: &Config, lba: u64) -> [u8; PREFIX_LEN] {
    let mut expect = [0u8; PREFIX_LEN];
    for (i, byte) in expect.iter_mut().enumerate() {
        *byte = (cfg.image_byte)(lba as usize * 512 + i);
    }
    expect
}

fn store_range<L: D3Link>(
    link: &mut L,
    lba: u64,
    count: u64,
    obs: Observability,
) -> Result<u8, &'static str> {
    send(link, [d3::D3_OP_STORE_RANGE, lba, count, 0, 0, 0, 0, 0])
        .and_then(|_| expect_done(link, obs))
}

/// The v2 scratch-sector patterns — never the v1 pattern's shape, and
/// never a word equal to DONE/ERR/MAX/MAX-1 (the F-7 wire restriction
/// on the NEXT pull applies to staged bytes a later load streams).
const PAT_A: u8 = 0xa5;
const PAT_B: u8 = 0x5a;

/// Bare `NEXT` pull — the cheapest serve probe on the reply-bound
/// wire (one call, one terminal word).
const NEXT_MSG: [u64; 8] = [d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0];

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

    // ── v2 legs (30.5, P30-R7 — additive; v1 rows untouched) ───────
    // Execution order: the NEXT-probe legs run while no pull is armed
    // (the provider's pull cursor survives interleaved ops — contract
    // silence, see README); the arm-leaving legs follow; the two
    // device-fault legs run LAST — a real device error can poison
    // provider state, so nothing after them can be smeared.

    // (ii) reconnect/epoch: the wire defines no close op — "close →
    // re-HELLO" reduces to the same-sender idempotent re-HELLO, which
    // must ACK and leave the bound epoch serving. The serve probe is
    // a NEXT pull (cheapest op on the reply-bound wire). The absent
    // close op is a named contract-silence finding — see README.
    let reconnect_re_hello = {
        let result = link
            .hello()
            .map_err(|_| "re-HELLO failed")
            .and_then(|_| send(link, NEXT_MSG).and_then(|_| expect_done(link, obs)));
        match result {
            Ok(na) => pass("reconnect-re-hello", na),
            Err(reason) => fail("reconnect-re-hello", reason, 0),
        }
    };

    // (ii) foreign-tid on the bound epoch: a HELLO from any other
    // sender must get the typed busy ERR, and the bound session must
    // be unaffected by the rejected attempt (the NEXT probe answers
    // DONE — the epoch still serves the bound sender).
    let foreign_tid_hello = {
        let result = link
            .foreign_hello()
            .map_err(|_| "foreign HELLO leg failed")
            .and_then(|word| {
                if word == d3::D3_OP_ERR {
                    Ok(())
                } else {
                    Err("foreign HELLO not rejected")
                }
            })
            .and_then(|_| send(link, NEXT_MSG).and_then(|_| expect_done(link, obs)));
        match result {
            Ok(na) => pass("foreign-tid-hello", na),
            Err(reason) => fail("foreign-tid-hello", reason, 0),
        }
    };

    // (iii) NEXT with no armed stream: the pull cursor sits at its
    // end, so the answer is the terminator — DONE, and DONE again.
    let adv_next_idle = {
        let result = send(link, NEXT_MSG)
            .and_then(|_| expect_done(link, obs))
            .and_then(|_| send(link, NEXT_MSG))
            .and_then(|_| expect_done(link, obs));
        match result {
            Ok(na) => pass("adv-next-idle", na),
            Err(reason) => fail("adv-next-idle", reason, 0),
        }
    };

    // (iii) ops after terminal words: a foreign-family op gets the
    // typed ERR, and the session keeps serving after it — an ERR is
    // not a poisoned session (NEXT answers DONE).
    let adv_ops_after_terminal = {
        let result = send(link, [d3::D3_VFS_READ, 0, 0, 0, 0, 0, 0, 0])
            .and_then(|_| expect_err(link, obs))
            .and_then(|_| send(link, NEXT_MSG))
            .and_then(|_| expect_done(link, obs));
        match result {
            Ok(na) => pass("adv-ops-after-terminal", na),
            Err(reason) => fail("adv-ops-after-terminal", reason, 0),
        }
    };

    // (iii) malformed/oversized HELLO: the contract shape is `[op]` +
    // one cap; the merged door dispatches on word0 only, so a
    // payload-bearing HELLO from the bound sender still ACKs — the
    // payload-blindness is pinned as *observed* behavior (README
    // records the lax-shape note for the architect).
    let adv_hello_malformed = {
        let result = send(
            link,
            [
                d3::D3_OP_HELLO,
                0xdead_beef,
                0xffff_ffff,
                u64::MAX,
                0x4242_4242_4242_4242,
                0x99,
                0,
                u64::MAX - 1,
            ],
        )
        .and_then(|_| expect_idle(link, obs, "extra message after HELLO"))
        .and_then(|na| {
            send(link, NEXT_MSG)
                .and_then(|_| expect_done(link, obs))
                .map(|na2| na | na2)
        });
        match result {
            Ok(na) => pass("adv-hello-malformed", na),
            Err(reason) => fail("adv-hello-malformed", reason, 0),
        }
    };

    // (i) content-pinned load: every pin's staged bytes must equal the
    // backing image's own bytes — v1 verified framing, never content.
    let load_content_pinned = {
        let mut result = Ok(0u8);
        for pin in cfg.content_pins {
            match result.and_then(|na| {
                load_prefix(link, pin.lba, pin.sectors, pin.expect, obs)
                    .map(|pin_na| na | pin_na)
            }) {
                Ok(na) => result = Ok(na),
                Err(reason) => {
                    result = Err(reason);
                    break;
                }
            }
        }
        match result {
            Ok(na) => pass("load-content-pinned", na),
            Err(reason) => fail("load-content-pinned", reason, 0),
        }
    };

    // (iii) interleaved op families: the staging buffer is shared —
    // a STORE_CHUNK prefix followed by a LOAD_RANGE restages it, so
    // the next STORE_RANGE commits the *loaded* bytes, not the
    // interrupted store prefix.
    let adv_interleave_restages = {
        let fill = [PAT_A; 512];
        let result = send(link, store_chunk_message(&fill, 0))
            // Stage-only load: the pull is abandoned (the stream's own
            // bytes are proven by the content pins) — what matters is
            // that LOAD_RANGE restaged the buffer.
            .and_then(|_| load_prefix(link, 0, 1, &[], obs))
            .and_then(|na| {
                store_range(link, cfg.scratch_lba_b, 1, obs).map(|na2| na | na2)
            })
            .and_then(|na| {
                load_prefix(link, cfg.scratch_lba_b, 1, &image_prefix(cfg, 0), obs)
                    .map(|na2| na | na2)
            });
        match result {
            Ok(na) => pass("adv-interleave-restages", na),
            Err(reason) => fail("adv-interleave-restages", reason, 0),
        }
    };

    // (iv) torn-STORE, wire level: a partially filled stage commits
    // verbatim — the unfilled tail is whatever the stage held (a
    // pull-free LBA0 load — the pinned superblock — keeps the stage
    // source deterministic no matter what earlier legs wrote).
    // Partial-store visibility IS the contract's literal shape:
    // STORE_RANGE writes staging[..count*512], whatever is staged. The
    // readback is a 96-byte prefix pin spanning the fill/tail boundary.
    let torn_store_partial = {
        let fill = [PAT_A; 512];
        let result = load_prefix(link, 0, 1, &[], obs)
            .and_then(|na| send(link, store_chunk_message(&fill, 0)).map(|()| na))
            .and_then(|na| {
                store_range(link, cfg.scratch_lba_b, 1, obs).map(|na2| na | na2)
            })
            .and_then(|na| {
                load_prefix(link, cfg.scratch_lba_b, 1, &torn_expect(cfg, 0, PAT_A), obs)
                    .map(|na2| na | na2)
            });
        match result {
            Ok(na) => pass("torn-store-partial", na),
            Err(reason) => fail("torn-store-partial", reason, 0),
        }
    };

    // (iv) torn-STORE, rejected commit: an oversized STORE_RANGE is
    // refused before the device write — the target keeps its bytes
    // (no partial store is visible) and the stage survives the ERR:
    // a valid commit to a *different* sector must land the staged
    // prefix. (A readback of the target before the retry would restage
    // and destroy the very bytes under test, so the surviving stage
    // goes to `scratch_lba_c` first. The target's "unchanged" witness
    // is `torn-store-partial`'s committed bytes — the legs run in a
    // fixed order and `scratch_lba_b` is written nowhere else.)
    let torn_store_commit_rejected = {
        let fill = [PAT_B; 512];
        let result = load_prefix(link, 0, 1, &[], obs)
            .and_then(|na| send(link, store_chunk_message(&fill, 0)).map(|()| na))
            .and_then(|na| {
                send(
                    link,
                    [
                        d3::D3_OP_STORE_RANGE,
                        cfg.scratch_lba_b,
                        g3::D3_MAX_SECTORS + 1,
                        0,
                        0,
                        0,
                        0,
                        0,
                    ],
                )
                .and_then(|_| expect_err(link, obs))
                .map(|na2| na | na2)
            })
            .and_then(|na| {
                store_range(link, cfg.scratch_lba_c, 1, obs).map(|na2| na | na2)
            })
            .and_then(|na| {
                load_prefix(link, cfg.scratch_lba_c, 1, &torn_expect(cfg, 0, PAT_B), obs)
                    .map(|na2| na | na2)
            })
            .and_then(|na| {
                load_prefix(link, cfg.scratch_lba_b, 1, &torn_expect(cfg, 0, PAT_A), obs)
                    .map(|na2| na | na2)
            });
        match result {
            Ok(na) => pass("torn-store-commit-rejected", na),
            Err(reason) => fail("torn-store-commit-rejected", reason, 0),
        }
    };

    // (iv) torn-STORE, mid-stream chunk failure: a STORE_CHUNK that
    // earns ERR mid-sequence does not abort the pending commit — the
    // staged prefix still lands on the next STORE_RANGE.
    let torn_store_failed_chunk = {
        let fill = [PAT_A; 512];
        let result = load_prefix(link, 0, 1, &[], obs)
            .and_then(|na| send(link, store_chunk_message(&fill, 0)).map(|()| na))
            .and_then(|na| {
                send(link, [d3::D3_OP_STORE_CHUNK, 2048, 0, 0, 0, 0, 0, 0])
                    .and_then(|_| expect_err(link, obs))
                    .map(|na2| na | na2)
            })
            .and_then(|na| {
                store_range(link, cfg.scratch_lba_b, 1, obs).map(|na2| na | na2)
            })
            .and_then(|na| {
                load_prefix(link, cfg.scratch_lba_b, 1, &torn_expect(cfg, 0, PAT_A), obs)
                    .map(|na2| na | na2)
            });
        match result {
            Ok(na) => pass("torn-store-failed-chunk", na),
            Err(reason) => fail("torn-store-failed-chunk", reason, 0),
        }
    };

    // v1's `device-io` runs here — after the v2 block but before the
    // device-fault leg. Row position is unchanged (v1 rows are pinned);
    // only execution moved. The v1 assertion is identical: OOB
    // LOAD_RANGE → typed ERR.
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

    // ── v3 legs (31.7 — A-31-BLK v1.1 is ratified; P30-R7 additive,
    // appended after the 21 rows) — the CLOSE teardown set, the
    // foreign-tid close, and the pull-cursor lapse legs. Execution
    // order keeps the v2 rule: these run after the arm-leaving legs
    // and BEFORE the device-fault pair — every leg leaves the session
    // re-HELLO'd and unarmed so device_io's fault lands on a clean
    // epoch.

    // (v3.1) The teardown verb: the bound sender's CLOSE ACKs, the
    // epoch dies (a post-close NEXT takes the typed no-hello ERR), a
    // fresh HELLO re-binds, and the new epoch serves.
    let close_epoch_teardown = {
        let result = link
            .close()
            .map_err(|_| "CLOSE leg failed")
            .and_then(|word| {
                if word == d3::D3_OP_ACK {
                    Ok(())
                } else {
                    Err("CLOSE not ACKed")
                }
            })
            .and_then(|_| after_close_reopen(link, obs));
        match result {
            Ok(na) => pass("close-epoch-teardown", na),
            Err(reason) => fail("close-epoch-teardown", reason, 0),
        }
    };

    // (v3.2) Idempotent teardown: a second CLOSE on the dead epoch
    // still ACKs (resend-safety — the post-state already holds), then
    // the same re-HELLO/serve probe proves a fresh epoch opens.
    let close_idempotent = {
        let result = link
            .close()
            .map_err(|_| "CLOSE leg failed")
            .and_then(|word| {
                if word == d3::D3_OP_ACK {
                    Ok(())
                } else {
                    Err("first CLOSE not ACKed")
                }
            })
            .and_then(|_| link.close().map_err(|_| "CLOSE leg failed"))
            .and_then(|word| {
                if word == d3::D3_OP_ACK {
                    Ok(())
                } else {
                    Err("dead-epoch CLOSE not ACKed")
                }
            })
            .and_then(|_| after_close_reopen(link, obs));
        match result {
            Ok(na) => pass("close-idempotent", na),
            Err(reason) => fail("close-idempotent", reason, 0),
        }
    };

    // (v3.3) CLOSE lapses the armed pull: a partially-drained LOAD's
    // stream is abandoned requester-side (the pull stands armed on
    // the provider), the CLOSE teardown ACKs, and on the fresh epoch
    // a NEXT answers DONE — never a stale stream word across the
    // epoch boundary.
    let close_lapses_armed_pull = {
        let result = send(link, [d3::D3_OP_LOAD_RANGE, 0, 1, 0, 0, 0, 0, 0])
            .and_then(|_| recv(link))
            .and_then(|msg| {
                if msg[0] == d3::D3_OP_CHUNK {
                    Ok(())
                } else {
                    Err("arm load not served")
                }
            })
            .and_then(|_| {
                link.abandon_stream();
                link.close().map_err(|_| "CLOSE leg failed")
            })
            .and_then(|word| {
                if word == d3::D3_OP_ACK {
                    Ok(())
                } else {
                    Err("CLOSE not ACKed")
                }
            })
            .and_then(|_| after_close_reopen(link, obs));
        match result {
            Ok(na) => pass("close-lapses-armed-pull", na),
            Err(reason) => fail("close-lapses-armed-pull", reason, 0),
        }
    };

    // (v3.4) The cleared binding is observable: on the dead epoch the
    // old sender's NEXT takes the typed no-hello ERR, a FOREIGN tid's
    // HELLO then ACKs (the binding cleared, not just the open flag),
    // the foreign sender's own CLOSE ACKs its own epoch, and the
    // original sender re-binds — the new epoch serves.
    let close_clears_tid_binding = {
        let result = link
            .close()
            .map_err(|_| "CLOSE leg failed")
            .and_then(|word| {
                if word == d3::D3_OP_ACK {
                    Ok(())
                } else {
                    Err("CLOSE not ACKed")
                }
            })
            .and_then(|_| send(link, NEXT_MSG))
            .and_then(|_| link.foreign_hello().map_err(|_| "foreign HELLO leg failed"))
            .and_then(|word| {
                if word == d3::D3_OP_ACK {
                    Ok(())
                } else {
                    Err("foreign HELLO after CLOSE not ACKed")
                }
            })
            .and_then(|_| link.foreign_close().map_err(|_| "foreign CLOSE leg failed"))
            .and_then(|word| {
                if word == d3::D3_OP_ACK {
                    Ok(())
                } else {
                    Err("foreign own-epoch CLOSE not ACKed")
                }
            })
            .and_then(|_| link.hello().map_err(|_| "re-HELLO failed"))
            .and_then(|_| expect_err(link, obs))
            .and_then(|na| {
                send(link, NEXT_MSG)
                    .and_then(|_| expect_done(link, obs))
                    .map(|na2| na | na2)
            });
        match result {
            Ok(na) => pass("close-clears-tid-binding", na),
            Err(reason) => fail("close-clears-tid-binding", reason, 0),
        }
    };

    // (v3.5) The epoch dies only by its opener's hand: a foreign tid's
    // CLOSE on the open epoch takes the typed busy ERR, and the bound
    // session keeps serving (NEXT answers DONE).
    let foreign_tid_close_busy = {
        let result = link
            .foreign_close()
            .map_err(|_| "foreign CLOSE leg failed")
            .and_then(|word| {
                if word == d3::D3_OP_ERR {
                    Ok(())
                } else {
                    Err("foreign CLOSE not rejected")
                }
            })
            .and_then(|_| send(link, NEXT_MSG).and_then(|_| expect_done(link, obs)));
        match result {
            Ok(na) => pass("foreign-tid-close-busy", na),
            Err(reason) => fail("foreign-tid-close-busy", reason, 0),
        }
    };

    // (v3.6) Any non-NEXT op lapses the armed pull: a valid
    // STORE_CHUNK interleaves mid-stream (the pull stands armed
    // provider-side after the requester's abandon), then a NEXT
    // answers DONE — never residual staged words.
    let non_next_op_lapses_pull = {
        let fill = [PAT_A; 512];
        let result = send(link, [d3::D3_OP_LOAD_RANGE, 0, 1, 0, 0, 0, 0, 0])
            .and_then(|_| recv(link))
            .and_then(|msg| {
                if msg[0] == d3::D3_OP_CHUNK {
                    Ok(())
                } else {
                    Err("arm load not served")
                }
            })
            .and_then(|_| {
                link.abandon_stream();
                send(link, store_chunk_message(&fill, 0))
            })
            .and_then(|_| send(link, NEXT_MSG).and_then(|_| expect_done(link, obs)));
        match result {
            Ok(na) => pass("non-next-op-lapses-pull", na),
            Err(reason) => fail("non-next-op-lapses-pull", reason, 0),
        }
    };

    // (v3.7) An ERR reply lapses the armed pull too: an oversized
    // LOAD_RANGE is refused, then a NEXT answers DONE — a refusal
    // never leaves the stream armed.
    let err_reply_lapses_pull = {
        let result = send(link, [d3::D3_OP_LOAD_RANGE, 0, 1, 0, 0, 0, 0, 0])
            .and_then(|_| recv(link))
            .and_then(|msg| {
                if msg[0] == d3::D3_OP_CHUNK {
                    Ok(())
                } else {
                    Err("arm load not served")
                }
            })
            .and_then(|_| {
                link.abandon_stream();
                send(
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
            })
            .and_then(|_| expect_err(link, obs))
            .and_then(|na| {
                send(link, NEXT_MSG)
                    .and_then(|_| expect_done(link, obs))
                    .map(|na2| na | na2)
            });
        match result {
            Ok(na) => pass("err-reply-lapses-pull", na),
            Err(reason) => fail("err-reply-lapses-pull", reason, 0),
        }
    };

    // (iv) torn-STORE, device level — the last leg executed: an
    // out-of-bounds STORE_RANGE must reply the typed ERR *and the
    // provider must keep serving* — the contract has no poisoned-queue
    // semantics. Deliberately last: if a device-level fault leaves the
    // queue wedged, nothing after it can smear the block. The recovery
    // probe is `send_once`-bounded: a provider that never answers after
    // the fault is itself the finding, and it must fail fast instead of
    // hanging the suite on the retry budget. An armed stream
    // (`recv_unsolicited` Timeout on the lazy wire, or a CHUNK pop on
    // the eager model) means the device served — recovery.
    let device_err_recovery = {
        let result = send(
            link,
            [d3::D3_OP_STORE_RANGE, cfg.backing_sectors, 1, 0, 0, 0, 0, 0],
        )
        .and_then(|_| expect_err(link, obs))
        .and_then(|na| {
            link.send_once(&[d3::D3_OP_LOAD_RANGE, 0, 1, 0, 0, 0, 0, 0])
                .map_err(|_| "recovery load not served")
                .map(|()| na)
        })
        .and_then(|na| {
            let served = match link.recv_unsolicited() {
                Ok(msg) => msg[0] == d3::D3_OP_CHUNK,
                Err(LinkError::Timeout) => true,
                Err(LinkError::Closed) => false,
            };
            link.abandon_stream();
            if served {
                Ok(na)
            } else {
                Err("recovery load not served")
            }
        });
        match result {
            Ok(na) => pass("device-err-recovery", na),
            Err(reason) => fail("device-err-recovery", reason, 0),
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
        load_content_pinned,
        reconnect_re_hello,
        foreign_tid_hello,
        adv_next_idle,
        adv_ops_after_terminal,
        adv_hello_malformed,
        adv_interleave_restages,
        torn_store_partial,
        torn_store_commit_rejected,
        torn_store_failed_chunk,
        device_err_recovery,
        close_epoch_teardown,
        close_idempotent,
        close_lapses_armed_pull,
        close_clears_tid_binding,
        foreign_tid_close_busy,
        non_next_op_lapses_pull,
        err_reply_lapses_pull,
    ]
}

/// 31.7 (A-31-BLK v1.1): the post-teardown re-open sequence the v3
/// close legs share — on the dead epoch a NEXT takes the typed
/// no-hello ERR (the door wire queues it as the call's pending word;
/// the eager model defers it into the binding HELLO's flush), a fresh
/// HELLO re-binds, the ERR is observed, and the new epoch serves
/// (NEXT → DONE).
fn after_close_reopen<L: D3Link>(
    link: &mut L,
    obs: Observability,
) -> Result<u8, &'static str> {
    send(link, NEXT_MSG)?;
    link.hello().map_err(|_| "re-HELLO failed")?;
    expect_err(link, obs).and_then(|na| {
        send(link, NEXT_MSG)
            .and_then(|_| expect_done(link, obs))
            .map(|na2| na | na2)
    })
}
