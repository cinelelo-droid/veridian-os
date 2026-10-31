//! Pure session/service state machine for the vision service.
//!
//! This crate contains no syscalls and no IPC calls: the Ring 3 adapter feeds
//! decoded [`Request`]s and sends the returned [`WireMessage`]s to the client
//! endpoint recorded for the session. That split makes interleaving,
//! cancellation, limits and memory accounting testable on the host with
//! multiple simulated clients.
//!
//! ## Identity
//! Sessions are keyed by `(kernel sender tid, server session id)` and the
//! reply endpoint capability supplied in `START`. A request whose sender tid
//! differs from the session owner is ignored; payload-declared identities are
//! never consulted.
//!
//! ## Memory
//! `START` reserves `encoded_len + 10 * min(encoded_len, MAX_PIXELS) +
//! MAX_RESULT_BYTES` from one global budget before accepting any bytes. The
//! encoded buffer is fully reserved up-front so a transfer cannot fail
//! halfway with an allocation error. Sessions that go idle are reaped and
//! their capability slots returned for revocation.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::vec::Vec;

use vision_core::{
    BinaryImage, Connectivity, GrayImage, OcrOptions, ThresholdMode, VisionError,
    adaptive_threshold, connected_components, decode, sobel_magnitude, threshold_global, to_gray,
};
use vision_protocol::{
    Crc32, DataFragment, MAX_CHARS, MAX_ENCODED_BYTES, MAX_IMAGE_PIXELS, MAX_REGIONS,
    MAX_RESULT_BYTES, MAX_SESSIONS, MAX_SESSIONS_PER_OWNER, MEMORY_BUDGET_BYTES, OP_CANCEL,
    OP_DATA, OP_FINISH, OP_GET, OP_PING, OP_QUERY, OP_RUN, OP_START, PAYLOAD_BYTES, Request,
    SESSION_STATE_FAILED, SESSION_STATE_READY, SESSION_STATE_RECEIVING, SESSION_STATE_RESULT,
    STATUS_BAD_PARAM, STATUS_BAD_STATE, STATUS_BUDGET, STATUS_CRC, STATUS_DECODE, STATUS_INTERNAL,
    STATUS_LIMIT_CLIENTS, STATUS_NO_SESSION, STATUS_OK, STATUS_RESULT_RANGE, STATUS_SEQUENCE,
    STATUS_TOO_LARGE, STATUS_UNSUPPORTED_OP, WireMessage, cancel_ack, data_ack, finish_ack, pong,
    query_ack, result_chunk, run_ack, start_ack,
};

/// ~10 seconds at 1 GHz; adapters that know the real clock may pass a smaller
/// value. Sessions refresh this on every accepted request.
pub const DEFAULT_IDLE_TICKS: u64 = 10_000_000_000;

pub struct Session {
    pub id: u32,
    pub owner: u64,
    pub reply_slot: u64,
    state: u16,
    encoded: Vec<u8>,
    expected: u32,
    received: u32,
    next_seq: u16,
    crc: Crc32,
    image: Option<GrayImage>,
    width: u32,
    height: u32,
    format: u8,
    result: Vec<u8>,
    run_op: u8,
    reserved: usize,
    last_seen: u64,
}

impl Session {
    pub fn state(&self) -> u16 {
        self.state
    }

    pub fn reserved(&self) -> usize {
        self.reserved
    }

    pub fn result_len(&self) -> u32 {
        self.result.len() as u32
    }

    fn progress(&self) -> u32 {
        match self.state {
            SESSION_STATE_RECEIVING if self.expected > 0 => {
                ((self.received as u64 * 1000) / self.expected as u64).min(1000) as u32
            }
            SESSION_STATE_READY | SESSION_STATE_RESULT => 1000,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendAction {
    pub endpoint_slot: u64,
    pub message: WireMessage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub response: Option<SendAction>,
    pub revoke: [u64; 8],
    pub revoke_count: u8,
}

impl Outcome {
    pub const fn empty() -> Self {
        Self {
            response: None,
            revoke: [0; 8],
            revoke_count: 0,
        }
    }

    fn respond(mut self, slot: u64, message: WireMessage) -> Self {
        self.response = Some(SendAction {
            endpoint_slot: slot,
            message,
        });
        self
    }

    fn revoke(mut self, slot: u64) -> Self {
        if slot != 0 {
            if (self.revoke_count as usize) < self.revoke.len() {
                self.revoke[self.revoke_count as usize] = slot;
                self.revoke_count += 1;
            }
        }
        self
    }

    fn absorb(mut self, other: Outcome) -> Self {
        if self.response.is_none() {
            self.response = other.response;
        }
        for i in 0..other.revoke_count as usize {
            if (self.revoke_count as usize) < self.revoke.len() {
                self.revoke[self.revoke_count as usize] = other.revoke[i];
                self.revoke_count += 1;
            }
        }
        self
    }
}

pub struct Service {
    sessions: [Option<Session>; MAX_SESSIONS],
    reserved: usize,
    next_id: u32,
    pub requests: u64,
    pub rejected: u64,
    pub completed: u64,
    idle_ticks: u64,
}

impl Default for Service {
    fn default() -> Self {
        Self::new()
    }
}

impl Service {
    pub fn new() -> Self {
        Self {
            sessions: [None, None, None],
            reserved: 0,
            next_id: 1,
            requests: 0,
            rejected: 0,
            completed: 0,
            idle_ticks: DEFAULT_IDLE_TICKS,
        }
    }

    pub fn set_idle_ticks(&mut self, ticks: u64) {
        self.idle_ticks = ticks;
    }

    pub fn session_count(&self) -> u32 {
        self.sessions.iter().filter(|s| s.is_some()).count() as u32
    }

    pub fn reserved_bytes(&self) -> u32 {
        self.reserved as u32
    }

    pub fn session(&self, id: u32, owner: u64) -> Option<&Session> {
        self.sessions
            .iter()
            .flatten()
            .find(|s| s.id == id && s.owner == owner)
    }

    /// Reap sessions that have not been touched for `idle_ticks`. Returns the
    /// capability slots that the adapter must revoke.
    pub fn sweep(&mut self, now: u64) -> Outcome {
        let mut out = Outcome::empty();
        for slot in self.sessions.iter_mut() {
            let stale = slot
                .as_ref()
                .is_some_and(|s| now.saturating_sub(s.last_seen) > self.idle_ticks);
            if stale {
                if let Some(s) = slot.take() {
                    out = out.revoke(s.reply_slot);
                    self.reserved = self.reserved.saturating_sub(s.reserved);
                }
            }
        }
        out
    }

    /// Free every session owned by `owner` (used when a reply send times out,
    /// which proves the client is no longer receiving).
    pub fn expire_owner(&mut self, owner: u64) -> Outcome {
        let mut out = Outcome::empty();
        for slot in self.sessions.iter_mut() {
            let owned = slot.as_ref().is_some_and(|s| s.owner == owner);
            if owned {
                if let Some(s) = slot.take() {
                    out = out.revoke(s.reply_slot);
                    self.reserved = self.reserved.saturating_sub(s.reserved);
                }
            }
        }
        out
    }

    pub fn cancel_all(&mut self) -> Outcome {
        let mut out = Outcome::empty();
        for slot in self.sessions.iter_mut() {
            if let Some(s) = slot.take() {
                out = out.revoke(s.reply_slot);
                self.reserved = self.reserved.saturating_sub(s.reserved);
            }
        }
        out
    }

    /// Handle one decoded request. `now` is used only for idle accounting;
    /// the adapter timestamps `RUN` responses because this layer has no clock.
    pub fn handle(
        &mut self,
        owner: u64,
        reply_slot: Option<u64>,
        request: Request,
        now: u64,
    ) -> Outcome {
        self.requests += 1;
        let mut out = self.sweep(now);
        let response = match request {
            Request::Ping => {
                if let Some(slot) = reply_slot {
                    return out.respond(slot, pong(now));
                }
                self.rejected += 1;
                return out;
            }
            Request::Start { total_len } => {
                let Some(slot) = reply_slot else {
                    // Cannot acknowledge without a reply endpoint; drop.
                    self.rejected += 1;
                    return out;
                };
                return out.absorb(self.start(owner, slot, total_len, now));
            }
            other => other,
        };

        let session_id = match &response {
            Request::Data(d) => d.session,
            Request::Finish { session, .. } => *session,
            Request::Run { session, .. } => *session,
            Request::Query { session } => *session,
            Request::Get { session, .. } => *session,
            Request::Cancel { session } => *session,
            Request::Start { .. } | Request::Ping => unreachable!(),
        };
        let Some(index) = self.find_owned(session_id, owner) else {
            self.rejected += 1;
            // A transferred cap on a stale/unknown request is rejected and
            // handed back for revocation; the request itself gets NO_SESSION.
            if let Some(slot) = reply_slot {
                out = out.revoke(slot);
                out = out.respond(
                    slot,
                    vision_protocol::error_response(op_of(&response), STATUS_NO_SESSION, session_id),
                );
            }
            return out;
        };
        self.sessions[index].as_mut().unwrap().last_seen = now;

        if matches!(response, Request::Cancel { .. }) {
            let s = self.sessions[index].take().unwrap();
            self.reserved = self.reserved.saturating_sub(s.reserved);
            return out
                .respond(s.reply_slot, cancel_ack(STATUS_OK, s.id))
                .revoke(s.reply_slot);
        }

        let slot = self.sessions[index].as_ref().unwrap().reply_slot;
        let op = op_of(&response);
        match self.dispatch(index, response, now) {
            Ok(message) => out.respond(slot, message),
            Err(status) => {
                self.rejected += 1;
                out.respond(slot, vision_protocol::error_response(op, status, session_id))
            }
        }
    }

    fn find_owned(&self, id: u32, owner: u64) -> Option<usize> {
        self.sessions
            .iter()
            .position(|s| s.as_ref().is_some_and(|x| x.id == id && x.owner == owner))
    }

    fn start(&mut self, owner: u64, slot: u64, total_len: u32, now: u64) -> Outcome {
        let mut out = Outcome::empty();
        if total_len == 0 || total_len > MAX_ENCODED_BYTES {
            out = out.revoke(slot);
            return out.respond(slot, start_ack(STATUS_TOO_LARGE, 0, 0, 0, 0, 0));
        }
        let owned = self
            .sessions
            .iter()
            .flatten()
            .filter(|s| s.owner == owner)
            .count();
        if owned >= MAX_SESSIONS_PER_OWNER || self.session_count() as usize >= MAX_SESSIONS {
            out = out.revoke(slot);
            return out.respond(slot, start_ack(STATUS_LIMIT_CLIENTS, 0, 0, 0, 0, 0));
        }
        // Worst-case pixel count is bounded by the encoded length (a 24-bit
        // BMP carries 3 bytes/pixel; PNM carries at least one). Ten bytes of
        // work per pixel covers decode + gray + masks + component stack.
        let pixels_bound = (total_len as usize).min(MAX_IMAGE_PIXELS);
        let reserve = (total_len as usize)
            .checked_add(pixels_bound.saturating_mul(10))
            .and_then(|v| v.checked_add(MAX_RESULT_BYTES))
            .ok_or(())
            .unwrap_or(usize::MAX);
        if reserve > MEMORY_BUDGET_BYTES
            || self.reserved.saturating_add(reserve) > MEMORY_BUDGET_BYTES
        {
            out = out.revoke(slot);
            return out.respond(slot, start_ack(STATUS_BUDGET, 0, 0, 0, 0, 0));
        }
        let mut encoded = Vec::new();
        if encoded.try_reserve_exact(total_len as usize).is_err() {
            out = out.revoke(slot);
            return out.respond(slot, start_ack(STATUS_BUDGET, 0, 0, 0, 0, 0));
        }
        let id = self.next_id.max(1);
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let session = Session {
            id,
            owner,
            reply_slot: slot,
            state: SESSION_STATE_RECEIVING,
            encoded,
            expected: total_len,
            received: 0,
            next_seq: 0,
            crc: Crc32::new(),
            image: None,
            width: 0,
            height: 0,
            format: 0,
            result: Vec::new(),
            run_op: 0,
            reserved: reserve,
            last_seen: now,
        };
        let index = self.sessions.iter().position(|s| s.is_none());
        let Some(index) = index else {
            out = out.revoke(slot);
            return out.respond(slot, start_ack(STATUS_LIMIT_CLIENTS, 0, 0, 0, 0, 0));
        };
        self.sessions[index] = Some(session);
        self.reserved = self.reserved.saturating_add(reserve);
        out.respond(
            slot,
            start_ack(
                STATUS_OK,
                id,
                MAX_ENCODED_BYTES,
                vision_protocol::MAX_FRAGMENT_PAYLOAD as u32,
                MAX_SESSIONS as u32,
                MAX_RESULT_BYTES as u32,
            ),
        )
    }

    fn dispatch(&mut self, index: usize, request: Request, _now: u64) -> Result<WireMessage, u16> {
        match request {
            Request::Data(fragment) => self.on_data(index, fragment),
            Request::Finish {
                session,
                total_len,
                crc,
                fragments,
            } => self.on_finish(index, session, total_len, crc, fragments),
            Request::Run {
                session,
                op,
                params,
                param_count,
            } => self.on_run(index, session, op, params, param_count),
            Request::Query { session } => self.on_query(index, session),
            Request::Get {
                session,
                offset,
                max_len,
            } => self.on_get(index, session, offset, max_len),
            Request::Cancel { .. } => unreachable!("cancel handled by handle()"),
            Request::Start { .. } | Request::Ping => unreachable!(),
        }
    }

    fn on_data(&mut self, index: usize, fragment: DataFragment) -> Result<WireMessage, u16> {
        let s = self.sessions[index].as_mut().unwrap();
        if s.state != SESSION_STATE_RECEIVING {
            return Ok(data_ack(
                STATUS_BAD_STATE,
                s.id,
                s.received,
                s.expected,
                s.next_seq as u32,
            ));
        }
        if fragment.index != s.next_seq
            || fragment.offset != s.received
            || fragment.len == 0
            || (fragment.offset as usize).saturating_add(fragment.len) > s.expected as usize
        {
            return Ok(data_ack(
                STATUS_SEQUENCE,
                s.id,
                s.received,
                s.expected,
                s.next_seq as u32,
            ));
        }
        s.encoded.extend_from_slice(&fragment.data[..fragment.len]);
        s.crc.update(&fragment.data[..fragment.len]);
        s.received = s.received.saturating_add(fragment.len as u32);
        s.next_seq = s.next_seq.wrapping_add(1);
        Ok(data_ack(
            STATUS_OK,
            s.id,
            s.received,
            s.expected,
            s.next_seq as u32,
        ))
    }

    fn on_finish(
        &mut self,
        index: usize,
        session: u32,
        total_len: u32,
        crc: u32,
        fragments: u32,
    ) -> Result<WireMessage, u16> {
        let s = self.sessions[index].as_mut().unwrap();
        if s.state != SESSION_STATE_RECEIVING {
            return Ok(finish_ack(STATUS_BAD_STATE, s.id, 0, 0, 0, 0));
        }
        if total_len != s.expected || fragments != s.next_seq as u32 {
            return Ok(finish_ack(STATUS_SEQUENCE, s.id, 0, 0, 0, 0));
        }
        if crc != s.crc.finalize() {
            return Ok(finish_ack(STATUS_CRC, s.id, 0, 0, 0, 0));
        }
        let encoded = core::mem::take(&mut s.encoded);
        let format = match vision_core::sniff_format(&encoded) {
            Ok(vision_core::decode::SniffedFormat::Pgm) => 0,
            Ok(vision_core::decode::SniffedFormat::Ppm) => 1,
            Ok(vision_core::decode::SniffedFormat::Bmp) => 1,
            Err(_) => {
                s.state = SESSION_STATE_FAILED;
                return Ok(finish_ack(STATUS_DECODE, s.id, 0, 0, 0, 0));
            }
        };
        let img = match decode(&encoded, &vision_core::DEFAULT_LIMITS) {
            Ok(img) => img,
            Err(_) => {
                s.state = SESSION_STATE_FAILED;
                return Ok(finish_ack(STATUS_DECODE, s.id, 0, 0, 0, 0));
            }
        };
        let (width, height) = (img.width(), img.height());
        let gray = match to_gray(&img) {
            Ok(g) => g,
            Err(_) => {
                s.state = SESSION_STATE_FAILED;
                return Ok(finish_ack(STATUS_DECODE, s.id, 0, 0, 0, 0));
            }
        };
        s.image = Some(gray);
        s.width = width;
        s.height = height;
        s.format = format;
        s.state = SESSION_STATE_READY;
        s.result.clear();
        self.completed += 1;
        Ok(finish_ack(STATUS_OK, s.id, width, height, format, crc))
    }

    fn on_run(
        &mut self,
        index: usize,
        session: u32,
        op: u8,
        params: [u64; 6],
        param_count: u8,
    ) -> Result<WireMessage, u16> {
        let reserved = self.reserved as u32;
        let count = self.session_count();
        let s = self.sessions[index].as_mut().unwrap();
        if s.state != SESSION_STATE_READY && s.state != SESSION_STATE_RESULT {
            return Ok(run_ack(STATUS_BAD_STATE, s.id, 0, op, 0, 0, reserved, count));
        }
        let image = s.image.as_ref().ok_or(STATUS_BAD_STATE)?;
        let result = match run_op(op, image, s.width, s.height, s.format, &params, param_count) {
            Ok(v) => v,
            Err(status) => {
                return Ok(run_ack(status, s.id, 0, op, 0, 0, reserved, count));
            }
        };
        let len = result.len();
        if len > MAX_RESULT_BYTES {
            return Ok(run_ack(
                STATUS_TOO_LARGE,
                s.id,
                0,
                op,
                0,
                0,
                reserved,
                count,
            ));
        }
        s.result = result;
        s.run_op = op;
        s.state = SESSION_STATE_RESULT;
        Ok(run_ack(
            STATUS_OK,
            s.id,
            len as u32,
            op,
            0,
            s.progress(),
            reserved,
            count,
        ))
    }

    fn on_query(&mut self, index: usize, session: u32) -> Result<WireMessage, u16> {
        let reserved = self.reserved as u32;
        let count = self.session_count();
        let s = self.sessions[index].as_ref().unwrap();
        Ok(query_ack(
            STATUS_OK,
            s.id,
            s.state,
            s.received,
            s.expected,
            s.result.len() as u32,
            s.progress(),
            reserved,
            count,
        ))
    }

    fn on_get(
        &mut self,
        index: usize,
        session: u32,
        offset: u32,
        max_len: u32,
    ) -> Result<WireMessage, u16> {
        let s = self.sessions[index].as_mut().unwrap();
        if s.state != SESSION_STATE_RESULT || s.result.is_empty() {
            return Ok(result_chunk(
                STATUS_BAD_STATE,
                s.id,
                offset,
                0,
                &[0u8; PAYLOAD_BYTES],
                0,
            ));
        }
        let total = s.result.len() as u32;
        if offset >= total {
            return Ok(result_chunk(
                STATUS_RESULT_RANGE,
                s.id,
                offset,
                total,
                &[0u8; PAYLOAD_BYTES],
                0,
            ));
        }
        let want = max_len.min(PAYLOAD_BYTES as u32) as usize;
        let end = (offset as usize + want).min(s.result.len());
        let len = end - offset as usize;
        let mut data = [0u8; PAYLOAD_BYTES];
        data[..len].copy_from_slice(&s.result[offset as usize..end]);
        Ok(result_chunk(STATUS_OK, s.id, offset, total, &data, len))
    }

    /// Cancel helper for adapters that need to cancel without a request
    /// message (for example after a failed send). Reports the slot to revoke.
    pub fn cancel_with_slot(&mut self, id: u32, owner: u64) -> Outcome {
        let Some(index) = self.find_owned(id, owner) else {
            return Outcome::empty();
        };
        let s = self.sessions[index].take().unwrap();
        self.reserved = self.reserved.saturating_sub(s.reserved);
        let slot = s.reply_slot;
        Outcome::empty()
            .respond(slot, cancel_ack(STATUS_OK, s.id))
            .revoke(slot)
    }
}

fn op_of(request: &Request) -> u8 {
    match request {
        Request::Start { .. } => OP_START,
        Request::Data(_) => OP_DATA,
        Request::Finish { .. } => OP_FINISH,
        Request::Run { .. } => OP_RUN,
        Request::Query { .. } => OP_QUERY,
        Request::Get { .. } => OP_GET,
        Request::Cancel { .. } => OP_CANCEL,
        Request::Ping => OP_PING,
    }
}

// ── Operation execution and result encoding ─────────────────────────────

fn param(params: &[u64; 6], count: u8, i: usize) -> Result<u64, u16> {
    if i < count as usize {
        Ok(params[i])
    } else {
        Err(STATUS_BAD_PARAM)
    }
}

fn run_op(
    op: u8,
    image: &GrayImage,
    width: u32,
    height: u32,
    format: u8,
    params: &[u64; 6],
    count: u8,
) -> Result<Vec<u8>, u16> {
    match op {
        vision_protocol::RUN_STATS => {
            let mut hist = [0u32; 256];
            let mut sum = 0u64;
            let mut min = 255u8;
            let mut max = 0u8;
            for &v in image.data() {
                hist[v as usize] += 1;
                sum += v as u64;
                min = min.min(v);
                max = max.max(v);
            }
            let mut out = Vec::new();
            out.try_reserve_exact(32 + 256 * 4)
                .map_err(|_| STATUS_BUDGET)?;
            wr_u16(&mut out, 1);
            out.push(format);
            out.push(0);
            wr_u32(&mut out, width);
            wr_u32(&mut out, height);
            wr_u32(&mut out, width * height);
            wr_u32(&mut out, min as u32);
            wr_u32(&mut out, max as u32);
            let mean = ((sum * 1000) / (width as u64 * height as u64)) as u32;
            wr_u32(&mut out, mean);
            wr_u32(&mut out, fnv1a(image.data()));
            for h in hist {
                wr_u32(&mut out, h);
            }
            Ok(out)
        }
        vision_protocol::RUN_THRESHOLD => {
            let (mask, threshold, mode) = threshold_from_params(image, params, count)?;
            let mut out = Vec::new();
            out.try_reserve_exact(20).map_err(|_| STATUS_BUDGET)?;
            wr_u16(&mut out, 1);
            out.push(mode);
            out.push(threshold);
            wr_u32(&mut out, mask.foreground() as u32);
            wr_u32(&mut out, mask.width());
            wr_u32(&mut out, mask.height());
            wr_u32(&mut out, fnv1a(mask.data()));
            Ok(out)
        }
        vision_protocol::RUN_COMPONENTS => {
            let (mask, _, _) = threshold_from_params(image, params, count)?;
            let min_area = param(params, count, 2)?;
            let conn = param(params, count, 3)?;
            let max_regions = param(params, count, 4)?.min(MAX_REGIONS as u64);
            let connectivity = match conn {
                4 => Connectivity::Four,
                8 => Connectivity::Eight,
                _ => return Err(STATUS_BAD_PARAM),
            };
            let comps = connected_components(&mask, connectivity, max_regions as usize)
                .map_err(map_vision)?;
            let size = 4 + comps.len() * 12;
            let mut out = Vec::new();
            out.try_reserve_exact(size).map_err(|_| STATUS_BUDGET)?;
            wr_u16(&mut out, 1);
            wr_u16(&mut out, comps.len() as u16);
            for comp in comps {
                if comp.area < min_area as u32 {
                    continue;
                }
                wr_u16(&mut out, comp.rect.x as u16);
                wr_u16(&mut out, comp.rect.y as u16);
                wr_u16(&mut out, comp.rect.w as u16);
                wr_u16(&mut out, comp.rect.h as u16);
                wr_u32(&mut out, comp.area);
            }
            // Fix the header count if components below min_area were skipped.
            let actual = ((out.len() - 4) / 12) as u16;
            out[2..4].copy_from_slice(&actual.to_le_bytes());
            out.truncate(4 + actual as usize * 12);
            Ok(out)
        }
        vision_protocol::RUN_PROJECTIONS => {
            let (mask, _, _) = threshold_from_params(image, params, count)?;
            let rows = vision_core::row_sums(&mask);
            let cols = vision_core::column_sums(&mask);
            let size = 12 + 4 * (rows.len() + cols.len());
            if size > MAX_RESULT_BYTES {
                return Err(STATUS_TOO_LARGE);
            }
            let mut out = Vec::new();
            out.try_reserve_exact(size).map_err(|_| STATUS_BUDGET)?;
            wr_u16(&mut out, 1);
            wr_u16(&mut out, 0);
            wr_u32(&mut out, width);
            wr_u32(&mut out, height);
            for r in rows {
                wr_u32(&mut out, r);
            }
            for c in cols {
                wr_u32(&mut out, c);
            }
            Ok(out)
        }
        vision_protocol::RUN_OCR => {
            let window = param(params, count, 0)?.min(31) as u32;
            let bias = param(params, count, 1)?.min(64) as u8;
            let denoise = param(params, count, 2)? != 0;
            let accept = param(params, count, 3)?;
            let margin = param(params, count, 4)?;
            let min_area = param(params, count, 5)?;
            if accept > 1_000_000 || margin > 1_000_000 || min_area > 255 {
                return Err(STATUS_BAD_PARAM);
            }
            let options = OcrOptions {
                adaptive_window: window,
                adaptive_bias: bias,
                denoise,
                min_glyph_area: min_area as u32,
                accept_score: accept as u32,
                min_margin: margin as u32,
                ..OcrOptions::default()
            };
            let result = vision_core::recognize_document(image, &options)
                .map_err(map_vision)?;
            encode_ocr(&result, width, height)
        }
        vision_protocol::RUN_EDGES => {
            let threshold = param(params, count, 0)?;
            if threshold > 4080 {
                return Err(STATUS_BAD_PARAM);
            }
            let mag = sobel_magnitude(image);
            let threshold = threshold as u16;
            let count = mag.data().iter().filter(|&&v| v >= threshold).count() as u32;
            let mut bytes = Vec::new();
            bytes
                .try_reserve_exact(mag.data().len() * 2)
                .map_err(|_| STATUS_BUDGET)?;
            for &v in mag.data() {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            let mut out = Vec::new();
            out.try_reserve_exact(24).map_err(|_| STATUS_BUDGET)?;
            wr_u16(&mut out, 1);
            wr_u16(&mut out, threshold);
            wr_u32(&mut out, width);
            wr_u32(&mut out, height);
            wr_u32(&mut out, count);
            wr_u32(&mut out, mag.max() as u32);
            wr_u32(&mut out, fnv1a(&bytes));
            Ok(out)
        }
        _ => Err(STATUS_UNSUPPORTED_OP),
    }
}

fn threshold_from_params(
    image: &GrayImage,
    params: &[u64; 6],
    count: u8,
) -> Result<(BinaryImage, u8, u8), u16> {
    let mode = param(params, count, 0)?;
    let value = param(params, count, 1)?;
    match mode {
        0 => {
            let (mask, t) = threshold_global(image, ThresholdMode::Otsu);
            Ok((mask, t, 0))
        }
        1 => {
            if value > 255 {
                return Err(STATUS_BAD_PARAM);
            }
            let (mask, t) = threshold_global(image, ThresholdMode::Fixed(value as u8));
            Ok((mask, t, 1))
        }
        2 => {
            let window = param(params, count, 2)?;
            let bias = param(params, count, 3)?;
            if !(3..=31).contains(&window) || window % 2 == 0 || bias > 64 {
                return Err(STATUS_BAD_PARAM);
            }
            let mask = adaptive_threshold(image, window as u32, bias as u8).map_err(map_vision)?;
            Ok((mask, 0, 2))
        }
        _ => Err(STATUS_BAD_PARAM),
    }
}

fn encode_ocr(result: &vision_core::OcrResult, _width: u32, _height: u32) -> Result<Vec<u8>, u16> {
    let text = result.text.as_bytes();
    if text.len() > vision_protocol::MAX_TEXT_BYTES
        || result.chars.len() > MAX_CHARS
        || result.words.len() > 256
        || result.lines.len() > 32
    {
        return Err(STATUS_TOO_LARGE);
    }
    let size = 18 + text.len() + result.chars.len() * 12 + result.words.len() * 16 + result.lines.len() * 16;
    if size > MAX_RESULT_BYTES {
        return Err(STATUS_TOO_LARGE);
    }
    let mut out = Vec::new();
    out.try_reserve_exact(size).map_err(|_| STATUS_BUDGET)?;
    wr_u16(&mut out, 1);
    wr_u16(&mut out, result.lines.len() as u16);
    wr_u16(&mut out, result.words.len() as u16);
    wr_u16(&mut out, result.chars.len() as u16);
    wr_u16(&mut out, result.unknown_chars as u16);
    wr_u16(&mut out, result.confidence_min);
    wr_u16(&mut out, result.confidence_avg);
    wr_u16(&mut out, text.len() as u16);
    out.push(result.threshold_used);
    out.push(0);
    out.extend_from_slice(text);
    for c in &result.chars {
        out.push(c.ch);
        out.push(c.unknown as u8);
        wr_u16(&mut out, c.confidence);
        wr_u16(&mut out, c.rect.x as u16);
        wr_u16(&mut out, c.rect.y as u16);
        wr_u16(&mut out, c.rect.w as u16);
        wr_u16(&mut out, c.rect.h as u16);
    }
    for w in &result.words {
        wr_u16(&mut out, w.confidence);
        wr_u16(&mut out, w.rect.x as u16);
        wr_u16(&mut out, w.rect.y as u16);
        wr_u16(&mut out, w.rect.w as u16);
        wr_u16(&mut out, w.rect.h as u16);
        wr_u16(&mut out, w.text_start as u16);
        wr_u16(&mut out, w.text_end as u16);
        wr_u16(&mut out, 0);
    }
    for l in &result.lines {
        wr_u16(&mut out, l.confidence);
        wr_u16(&mut out, l.rect.x as u16);
        wr_u16(&mut out, l.rect.y as u16);
        wr_u16(&mut out, l.rect.w as u16);
        wr_u16(&mut out, l.rect.h as u16);
        wr_u16(&mut out, l.text_start as u16);
        wr_u16(&mut out, l.text_end as u16);
        wr_u16(&mut out, 0);
    }
    Ok(out)
}

fn map_vision(err: VisionError) -> u16 {
    match err {
        VisionError::BudgetExceeded => STATUS_BUDGET,
        VisionError::DimensionsTooLarge
        | VisionError::TooManyRegions
        | VisionError::TooManyGlyphs
        | VisionError::ResultTooLarge => STATUS_TOO_LARGE,
        VisionError::InvalidParameter | VisionError::BadRect | VisionError::BadDimensions => {
            STATUS_BAD_PARAM
        }
        VisionError::UnsupportedFormat
        | VisionError::UnsupportedVariant
        | VisionError::UnsupportedPixelFormat
        | VisionError::BadMagic
        | VisionError::BadHeader
        | VisionError::Truncated
        | VisionError::TrailingData
        | VisionError::BufferTooSmall
        | VisionError::BadStride
        | VisionError::EmptyInput
        | VisionError::NoGlyphs => STATUS_DECODE,
        _ => STATUS_INTERNAL,
    }
}

fn fnv1a(data: &[u8]) -> u32 {
    let mut h = 0x811C_9DC5u32;
    for &b in data {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn wr_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn wr_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

// Re-export for hosts that drive the service directly.
pub use vision_protocol::{
    decode_request, decode_response, Request as WireRequest, Response as WireResponse,
    WireMessage as Reply,
};

#[cfg(test)]
mod tests;
