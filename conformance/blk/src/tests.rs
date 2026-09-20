use std::collections::VecDeque;

use veridian_shared::d3_contract as d3;

use super::{
    cases::{Config, Outcome, run_all},
    link::{D3Link, LinkError, Observability},
    loopback::{LOOPBACK_PINS, LoopbackLink, LoopbackProvider, Mutation},
    table::render,
};

fn run_with_mutation(mutation: Mutation) -> [super::cases::Verdict; super::cases::CASE_COUNT] {
    let mut link = LoopbackLink::with_provider(LoopbackProvider::with_mutation(64, mutation));
    run_all(
        &mut link,
        &Config {
            scratch_lba: 8,
            backing_sectors: 64,
            fresh_provider: true,
            lba0_prefix: None,
            expected_image_byte: Some(crate::loopback::image_byte),
            scratch_lba_b: 9,
            scratch_lba_c: 10,
            content_pins: LOOPBACK_PINS,
            image_byte: crate::loopback::image_byte,
        },
    )
}

fn rendered(verdicts: &[super::cases::Verdict]) -> String {
    let mut output = String::new();
    render(verdicts, &mut output).expect("String formatting cannot fail");
    output
}

fn case_failed(verdicts: &[super::cases::Verdict], name: &str) -> bool {
    verdicts
        .iter()
        .any(|verdict| verdict.case == name && matches!(verdict.outcome, Outcome::Fail(_)))
}

#[test]
fn loopback_matches_pinned_table() {
    let verdicts = run_with_mutation(Mutation::None);
    assert_eq!(
        rendered(&verdicts),
        include_str!("../expected/loopback-host.txt")
    );
}

#[test]
fn dropped_done_fails_a_load_case() {
    let verdicts = run_with_mutation(Mutation::DropDone);
    assert!(verdicts.iter().any(|verdict| {
        verdict.case.starts_with("load-") && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}

#[test]
fn wrong_chunk_offset_fails_a_load_case() {
    let verdicts = run_with_mutation(Mutation::WrongChunkOffset);
    assert!(verdicts.iter().any(|verdict| {
        verdict.case.starts_with("load-") && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}

#[test]
fn missing_oversized_error_fails_load_oversized() {
    let verdicts = run_with_mutation(Mutation::NoErrOnOversized);
    assert!(verdicts.iter().any(|verdict| {
        verdict.case == "load-oversized" && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}

/// P29-R4: the reply-bound contract requires `D3_OP_ACK` for a
/// successful STORE_CHUNK — a provider that drops it must fail the
/// store leg.
#[test]
fn missing_store_chunk_ack_fails_store_readback() {
    let verdicts = run_with_mutation(Mutation::NoAckOnStoreChunk);
    assert!(verdicts.iter().any(|verdict| {
        verdict.case == "store-readback" && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}

// ── 29.7b (F-29-02): the door-wire observability shape ──────────────

/// A `D3Link` over `LoopbackProvider` with the door wire's
/// observability: each op's emitted frames collapse to the door
/// answer, CHUNK data words stage for per-word pulls, terminal words
/// re-enter as single-word frames — the shape `blk-tcg-client`'s
/// `DoorLink` implements on the real provider. Lets the host suite
/// exercise the `n/a-wire` markings and the payload checks on a
/// wire-shaped link without TCG.
struct DoorWireSim {
    provider: LoopbackProvider,
    /// Payload words awaiting pull (all CHUNK frames' data).
    staged: VecDeque<u64>,
    /// The stream's terminal word (the pull answer past the end).
    staged_terminal: Option<u64>,
    /// A terminal word owed to `recv` as a frame.
    pending: Option<[u64; 8]>,
    stream_armed: bool,
    stream_off: u64,
    /// The sim's sender identity for the 30.5 session-epoch legs —
    /// the door-wire analogue of a kernel-delivered tid.
    tid: u64,
}

impl DoorWireSim {
    fn new(backing_sectors: u64) -> Self {
        Self {
            provider: LoopbackProvider::new(backing_sectors),
            staged: VecDeque::new(),
            staged_terminal: None,
            pending: None,
            stream_armed: false,
            stream_off: 0,
            tid: 1,
        }
    }

    /// Pull one staged word; past the end returns the stream terminal.
    /// An exhausted stream with no terminal word is a wire lapse — the
    /// pull gets no answer (`None`), it does not fabricate DONE.
    fn pull(&mut self) -> Option<u64> {
        if let Some(word) = self.staged.pop_front() {
            return Some(word);
        }
        if let Some(terminal) = self.staged_terminal.take() {
            self.stream_armed = false;
            return Some(terminal);
        }
        None
    }

    /// Collapse one provider step into the wire shape: CHUNK frames'
    /// data words stage for pulls, a trailing DONE/ERR becomes the
    /// stream terminal, and a bare DONE/ERR queues as the op's answer.
    fn step(&mut self, msg: [u64; 8]) -> Option<u64> {
        let mut replies = VecDeque::new();
        self.provider.step(msg, self.tid, &mut replies);
        if replies.is_empty() {
            // The door refuses an unbound op with ERR as its reply.
            self.pending = Some([d3::D3_OP_ERR, 0, 0, 0, 0, 0, 0, 0]);
            return Some(d3::D3_OP_ERR);
        }
        let mut answer = None;
        let mut saw_chunk = false;
        while let Some(frame) = replies.pop_front() {
            match frame[0] {
                d3::D3_OP_ACK => answer = Some(d3::D3_OP_ACK),
                d3::D3_OP_CHUNK => {
                    if !saw_chunk {
                        // The stream's first frame is the call's reply.
                        answer = Some(d3::D3_OP_CHUNK);
                    }
                    saw_chunk = true;
                    self.staged.extend(frame[2..].iter().copied());
                }
                word @ (d3::D3_OP_DONE | d3::D3_OP_ERR) if saw_chunk => {
                    self.staged_terminal = Some(word);
                }
                word @ (d3::D3_OP_DONE | d3::D3_OP_ERR) => {
                    answer = Some(word);
                    if self.pending.is_none() {
                        self.pending = Some([word, 0, 0, 0, 0, 0, 0, 0]);
                    }
                }
                _ => {}
            }
        }
        if saw_chunk {
            self.stream_armed = true;
            self.stream_off = 0;
        }
        answer
    }
}

impl D3Link for DoorWireSim {
    fn hello(&mut self) -> Result<(), LinkError> {
        match self.step([d3::D3_OP_HELLO, 0, 0, 0, 0, 0, 0, 0]) {
            Some(d3::D3_OP_ACK) => Ok(()),
            _ => Err(LinkError::Closed),
        }
    }

    fn send(&mut self, msg: &[u64; 8]) -> Result<(), LinkError> {
        self.step(*msg).map(|_| ()).ok_or(LinkError::Closed)
    }

    /// The door wire's recv shape: a queued terminal word, else a
    /// CHUNK message synthesized from per-word pulls.
    fn recv(&mut self) -> Result<[u64; 8], LinkError> {
        if let Some(queued) = self.pending.take() {
            return Ok(queued);
        }
        if !self.stream_armed {
            return Err(LinkError::Timeout);
        }
        let mut msg = [0u64; 8];
        msg[0] = d3::D3_OP_CHUNK;
        msg[1] = self.stream_off;
        let mut filled = 0usize;
        while filled < d3::D3_CHUNK_DATA_WORDS {
            let Some(word) = self.pull() else {
                self.stream_armed = false;
                return Err(LinkError::Timeout);
            };
            if word == d3::D3_OP_DONE || word == d3::D3_OP_ERR {
                self.stream_armed = false;
                let terminal = [word, 0, 0, 0, 0, 0, 0, 0];
                if filled == 0 {
                    return Ok(terminal);
                }
                self.pending = Some(terminal);
                return Ok(msg);
            }
            msg[2 + filled] = word;
            filled += 1;
            self.stream_off += 8;
        }
        Ok(msg)
    }

    fn observability(&self) -> Observability {
        Observability::DOOR_WIRE
    }

    /// 30.5: same shape as the real DoorLink — only terminal words
    /// `send` already captured; an armed pull is requester-driven.
    fn recv_unsolicited(&mut self) -> Result<[u64; 8], LinkError> {
        self.pending.take().ok_or(LinkError::Timeout)
    }

    /// The provider's pull cursor resets on the next LOAD_RANGE;
    /// abandoning drops the requester-side arm plus any staged tail.
    fn abandon_stream(&mut self) {
        self.stream_armed = false;
        self.staged.clear();
        self.staged_terminal = None;
    }

    /// 30.5: a foreign sender's HELLO answers on its own reply slot —
    /// the provider sees a tid that is not this link's bound sender.
    fn foreign_hello(&mut self) -> Result<u64, LinkError> {
        Ok(self.provider.hello_reply(!self.tid))
    }

    /// 31.7 (A-31-BLK v1.1): the teardown op — its reply is the call's
    /// own answer on the door wire.
    fn close(&mut self) -> Result<u64, LinkError> {
        self.step([d3::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0])
            .ok_or(LinkError::Closed)
    }

    /// 31.7: a foreign sender's CLOSE — answered directly like
    /// `foreign_hello`.
    fn foreign_close(&mut self) -> Result<u64, LinkError> {
        Ok(self.provider.close_reply(!self.tid))
    }
}

/// The wire-shaped run: all ten cases pass with the unobservable
/// sub-assertions marked `n/a-wire`, and the content check proves the
/// pulled payload carried the image — the contract the re-pinned
/// `native-tcg.txt` records.
#[test]
fn door_wire_cells_mark_unobservable_and_payload_is_checked() {
    let mut link = DoorWireSim::new(64);
    let verdicts = run_all(
        &mut link,
        &Config {
            scratch_lba: 8,
            backing_sectors: 64,
            fresh_provider: true,
            lba0_prefix: None,
            expected_image_byte: Some(crate::loopback::image_byte),
            scratch_lba_b: 9,
            scratch_lba_c: 10,
            content_pins: LOOPBACK_PINS,
            image_byte: crate::loopback::image_byte,
        },
    );
    let table = rendered(&verdicts);
    assert!(
        table.contains("summary\tpass=28 fail=0 skip=0"),
        "the wire-shaped run passes all twenty-eight cases:\n{table}"
    );
    // The synthesized sub-assertions are honestly marked: the load
    // cases skip chunk-offset + chunk-pad + terminator + post-term,
    // the ERR cases skip terminator + post-term.
    assert!(
        table.contains(
            "load-single-sector\tPASS\tn/a-wire:chunk-offset,chunk-pad,term-payload,post-term"
        ),
        "load cells carry the full n/a-wire list:\n{table}"
    );
    assert!(
        table.contains("load-zero-count\tPASS\tn/a-wire:term-payload,post-term"),
        "ERR cells carry the terminator marks:\n{table}"
    );
    assert!(
        table.contains("store-readback\tPASS\tn/a-wire:chunk-offset,chunk-pad,term-payload,post-term"),
        "store-readback carries the load-leg marks:\n{table}"
    );
    // no-hello/hello are pure op words — nothing unobservable.
    assert!(
        table.contains("no-hello\tPASS\n"),
        "op-word-only cases carry no n/a-wire cell:\n{table}"
    );
}

/// The content check is real on the wire: a provider whose pulled
/// payload diverges from the image fails the load cases, not just the
/// framing.
#[test]
fn door_wire_wrong_payload_fails_load_cases() {
    let mut link = DoorWireSim::new(64);
    // Corrupt every staged byte the provider would serve.
    for byte in link.provider.image.iter_mut() {
        *byte = 0xA5;
    }
    let verdicts = run_all(
        &mut link,
        &Config {
            scratch_lba: 8,
            backing_sectors: 64,
            fresh_provider: true,
            lba0_prefix: None,
            expected_image_byte: Some(crate::loopback::image_byte),
            scratch_lba_b: 9,
            scratch_lba_c: 10,
            content_pins: LOOPBACK_PINS,
            image_byte: crate::loopback::image_byte,
        },
    );
    assert!(verdicts.iter().any(|verdict| {
        verdict.case == "load-single-sector" && matches!(verdict.outcome, Outcome::Fail(_))
    }));
    assert!(verdicts.iter().any(|verdict| {
        verdict.case == "load-max-range" && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}

/// 30.5: the content pin must observe payload — under CorruptPayload
/// `load-content-pinned` fails. (29.7b made the v1 load legs
/// content-checked too, so they fail alongside — the pin proves the
/// *pinned-LBA* bytes specifically are observed.)
#[test]
fn payload_corruption_fails_content_pin() {
    let verdicts = run_with_mutation(Mutation::CorruptPayload);
    assert!(case_failed(&verdicts, "load-content-pinned"));
    assert!(case_failed(&verdicts, "load-single-sector"));
}

/// 30.5: a provider that ACKs a foreign-tid HELLO (no busy rejection)
/// must fail the epoch case.
#[test]
fn foreign_hello_ack_fails_foreign_tid_case() {
    let verdicts = run_with_mutation(Mutation::NoBusyOnForeignHello);
    assert!(case_failed(&verdicts, "foreign-tid-hello"));
}

/// 30.5: under the strict contract reading (payload-bearing HELLO →
/// ERR) the malformed-HELLO leg fails — the mutation proves the case
/// observes the door's HELLO validation.
#[test]
fn strict_hello_fails_malformed_leg() {
    let verdicts = run_with_mutation(Mutation::StrictHello);
    assert!(case_failed(&verdicts, "adv-hello-malformed"));
}

/// 31.7: a provider that ACKs a foreign-tid CLOSE (the epoch dies by
/// a foreign hand) must fail the busy-close leg.
#[test]
fn foreign_close_ack_fails_busy_case() {
    let verdicts = run_with_mutation(Mutation::NoBusyOnForeignClose);
    assert!(case_failed(&verdicts, "foreign-tid-close-busy"));
}

/// 31.7: a provider that refuses a dead-epoch CLOSE (strict reading —
/// ERR where the contract demands idempotent ACK) must fail the
/// idempotence leg.
#[test]
fn strict_close_fails_idempotent_leg() {
    let verdicts = run_with_mutation(Mutation::StrictClose);
    assert!(case_failed(&verdicts, "close-idempotent"));
}

/// 31.7: a provider whose pull cursor survives non-NEXT ops (the
/// un-amended shape) must fail the lapse legs — a NEXT after the
/// interleaving op serves residual staged words instead of DONE.
#[test]
fn sticky_pull_fails_lapse_legs() {
    let verdicts = run_with_mutation(Mutation::StickyPull);
    assert!(case_failed(&verdicts, "non-next-op-lapses-pull"));
    assert!(case_failed(&verdicts, "err-reply-lapses-pull"));
    assert!(case_failed(&verdicts, "close-lapses-armed-pull"));
}
