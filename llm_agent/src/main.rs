#![no_std]
#![no_main]

extern crate alloc;

use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;
use core::panic::PanicInfo;

use libveridian::ipc::{OP_PROCESS, OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::SYS_ERR_IPC_TIMEOUT;
use libveridian::llm_proto::*;
use libveridian::syscalls::{
    cnode_revoke, ipc_call, ipc_receive_timeout, ipc_reply_recv_timeout, ipc_send_timeout, print,
    vspace_map_frame, yield_now,
};
use libveridian::types::{
    AGENT_HEAP_BASE, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT, CapRights,
    CapType, Capability, LLM_HEAP_SIZE, LLM_WORKER_COUNT, LLM_WORKER_STACK_SIZE,
    MessageRegisters, RecvOutput,
};
use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::multi::{
    MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
};
use microtensor_kv_cache::planner::{KvStorageType, MultiSeqMemoryPlan};
use veridian_llm::sampling::{argmax, FinishReason, SamplingParams, StepOutcome};
use veridian_llm::session::{
    GenerationState, MAX_PROMPT_TOKENS, MAX_SESSIONS, MAX_SESSIONS_PER_CLIENT,
};
use veridian_llm::workspace::MAX_PROMPT_BYTES;
use veridian_llm::{Engine, InferError, KernelPolicy, SessionError};

const WEIGHTS_VADDR: u64 = 0x6000_0000_0000;
const SHARED_VADDR: u64 = 0x6100_0000_0000;
const FRAME_MAP_WRITE: u64 = 1;
const MAX_MODEL_BYTES: usize = 64 * 1024 * 1024;
const RECV_TIMEOUT_US: u64 = 50_000;
const SEND_TIMEOUT_US: u64 = 2_000_000;
const IDLE_TIMEOUT_TICKS: u32 = 600; // ~30 s at 50 ms
const MAX_TEXT: usize = LLM_TEXT_BYTES;

struct Session {
    session_id: u32,
    owner_tid: u64,
    resp_cap: u64,
    declared_prompt: u16,
    params: SamplingParams,
    state: GenerationState,
    idle_ticks: u32,
}

struct ServiceKv {
    cache: MultiSeqKvCache<'static, f32>,
    plan_bytes: usize,
}

impl ServiceKv {
    fn new(cfg: &veridian_llm::ModelConfig) -> Option<Self> {
        let context = cfg.context();
        let block_size = [32usize, 16, 8, 4, 2, 1]
            .into_iter()
            .find(|b| context % *b == 0 && *b <= context)?;
        let blocks_per = context / block_size;
        let config = MultiSeqKvConfig {
            shape: KvShape {
                layers: cfg.n_layers as usize,
                kv_heads: cfg.n_kv_heads as usize,
                head_dim: cfg.head_dim as usize,
                capacity_tokens: context,
            },
            block_size,
            max_sequences: MAX_SESSIONS,
            max_blocks_per_sequence: blocks_per,
            total_physical_blocks: blocks_per * MAX_SESSIONS,
            eviction_policy: SequenceEvictionPolicy::StopWhenFull,
        };
        let plan = MultiSeqMemoryPlan::new(config, KvStorageType::F32).ok()?;
        let keys = try_vec_f32(plan.key_elements_total)?;
        let values = try_vec_f32(plan.value_elements_total)?;
        let table = try_vec_usize(
            config.max_sequences.checked_mul(config.max_blocks_per_sequence)?,
            usize::MAX,
        )?;
        let states = try_vec_seq(config.max_sequences)?;
        let free = try_vec_usize(config.total_physical_blocks, 0)?;
        let keys: &'static mut [f32] = Box::leak(keys.into_boxed_slice());
        let values: &'static mut [f32] = Box::leak(values.into_boxed_slice());
        let table: &'static mut [usize] = Box::leak(table.into_boxed_slice());
        let states: &'static mut [SequenceState] = Box::leak(states.into_boxed_slice());
        let free: &'static mut [usize] = Box::leak(free.into_boxed_slice());
        let cache = MultiSeqKvCache::new(config, keys, values, table, states, free).ok()?;
        Some(Self {
            cache,
            plan_bytes: plan.total_bytes,
        })
    }
}

fn try_vec_f32(len: usize) -> Option<Vec<f32>> {
    if len == 0 {
        return None;
    }
    let mut v: Vec<f32> = Vec::new();
    v.try_reserve_exact(len).ok()?;
    v.resize(len, 0.0);
    Some(v)
}

fn try_vec_usize(len: usize, value: usize) -> Option<Vec<usize>> {
    if len == 0 {
        return None;
    }
    let mut v: Vec<usize> = Vec::new();
    v.try_reserve_exact(len).ok()?;
    v.resize(len, value);
    Some(v)
}

fn try_vec_seq(len: usize) -> Option<Vec<SequenceState>> {
    if len == 0 {
        return None;
    }
    let mut v: Vec<SequenceState> = Vec::new();
    v.try_reserve_exact(len).ok()?;
    v.resize(len, SequenceState::default());
    Some(v)
}

struct Service {
    engine: Option<Engine<'static>>,
    kv: Option<ServiceKv>,
    sessions: [Option<Session>; MAX_SESSIONS],
    next_session_id: u32,
}

impl Service {
    fn new(engine: Option<Engine<'static>>, kv: Option<ServiceKv>) -> Self {
        Self {
            engine,
            kv,
            sessions: [None, None],
            next_session_id: 1,
        }
    }

    fn run(&mut self) -> ! {
        let ep = CHILD_CSPACE_SELF_ENDPOINT_SLOT;
        let mut out = RecvOutput::new();
        let mut rr = ipc_receive_timeout(ep, &mut out, RECV_TIMEOUT_US);
        loop {
            if rr == SYS_ERR_IPC_TIMEOUT {
                self.age_sessions();
                rr = ipc_receive_timeout(ep, &mut out, RECV_TIMEOUT_US);
                continue;
            }
            if rr == u64::MAX {
                print("[llm_agent] receive failed; yielding\n");
                yield_now();
                rr = ipc_receive_timeout(ep, &mut out, RECV_TIMEOUT_US);
                continue;
            }

            if out.label == LLM_PROTO_LABEL {
                self.handle_llm(&out);
                rr = ipc_receive_timeout(ep, &mut out, RECV_TIMEOUT_US);
                continue;
            }

            if out.words[0] == OP_PROCESS && out.extra_caps_count > 0 {
                self.handle_legacy(&out);
                let mut reply = MessageRegisters::one_word(0, 0);
                reply.info.length = 1;
                rr = ipc_reply_recv_timeout(ep, &reply, &mut out, 0, RECV_TIMEOUT_US);
                continue;
            }

            revoke_extras(&out, None);
            print("[llm_agent] dropping unknown IPC\n");
            rr = ipc_receive_timeout(ep, &mut out, RECV_TIMEOUT_US);
        }
    }

    fn handle_legacy(&self, out: &RecvOutput) {
        let frame = out.cap_slots[0];
        let mapped = vspace_map_frame(frame, SHARED_VADDR, FRAME_MAP_WRITE);
        if mapped == u64::MAX {
            print("[llm_agent] legacy frame map failed\n");
            return;
        }
        // SAFETY: the frame is a 4 KiB SharedFrame mapped at SHARED_VADDR by
        // the legacy vision protocol; only the first 32 bytes are read.
        let shared = unsafe { core::slice::from_raw_parts(SHARED_VADDR as *const u8, 32) };
        let len = shared.iter().position(|&c| c == 0).unwrap_or(32);
        if let Ok(text) = core::str::from_utf8(&shared[..len]) {
            print("[llm_agent] legacy OP_PROCESS: ");
            print(text);
            print("\n");
        } else {
            print("[llm_agent] legacy OP_PROCESS: invalid UTF-8\n");
        }
    }

    fn age_sessions(&mut self) {
        let mut reap = [usize::MAX; MAX_SESSIONS];
        let mut n = 0;
        for (i, slot) in self.sessions.iter_mut().enumerate() {
            if let Some(s) = slot {
                s.idle_ticks = s.idle_ticks.saturating_add(1);
                if s.idle_ticks >= IDLE_TIMEOUT_TICKS {
                    reap[n] = i;
                    n += 1;
                }
            }
        }
        for i in 0..n {
            let idx = reap[i];
            print("[llm_agent] reaping idle session slot=");
            print_u64(idx as u64);
            print("\n");
            self.cleanup(idx);
        }
    }

    fn find_session(&self, sid: u32, owner: u64) -> Result<usize, SessionError> {
        if sid == 0 {
            return Err(SessionError::UnknownSession);
        }
        for (i, slot) in self.sessions.iter().enumerate() {
            if let Some(s) = slot {
                if s.session_id == sid {
                    if s.owner_tid != owner {
                        return Err(SessionError::Unauthorized);
                    }
                    return Ok(i);
                }
            }
        }
        Err(SessionError::UnknownSession)
    }

    fn owner_sessions(&self, owner: u64) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.as_ref().map(|s| s.owner_tid == owner).unwrap_or(false))
            .count()
    }

    fn free_slot(&self) -> Option<usize> {
        self.sessions.iter().position(|s| s.is_none())
    }

    fn cleanup(&mut self, idx: usize) {
        let Some(mut session) = self.sessions[idx].take() else {
            return;
        };
        if let Some(kv) = self.kv.as_mut() {
            session.state.close(&mut kv.cache);
        }
        if session.resp_cap != 0 {
            let _ = cnode_revoke(session.resp_cap);
        }
        print("[llm_agent] session closed id=");
        print_u64(session.session_id as u64);
        print("\n");
    }

    fn handle_llm(&mut self, out: &RecvOutput) {
        let extra = if out.extra_caps_count > 0 {
            Some(out.cap_slots[0])
        } else {
            None
        };
        if out.length < 2 {
            if let Some(cap) = extra {
                let _ = send_error(cap, 0, 0, LLM_ERR_BAD_REQUEST, 2);
            }
            revoke_extras(out, None);
            return;
        }
        let w0 = out.words[0];
        if word0_version(w0) != LLM_PROTO_VERSION {
            if let Some(cap) = extra {
                let _ = send_error(cap, 0, 0, LLM_ERR_BAD_VERSION, LLM_PROTO_VERSION);
            }
            revoke_extras(out, None);
            return;
        }
        let sid = ids_session(out.words[1]);
        let rid = ids_request(out.words[1]);
        match word0_op(w0) {
            LLM_OP_OPEN => self.handle_open(out, rid, extra),
            LLM_OP_PROMPT => self.handle_prompt(out, sid, rid, extra),
            LLM_OP_START => self.handle_start(out, sid, rid, extra),
            LLM_OP_NEXT => self.handle_next(out, sid, rid, extra),
            LLM_OP_CANCEL => self.handle_cancel(out, sid, rid, extra),
            LLM_OP_CLOSE => self.handle_close(out, sid, rid, extra),
            _ => {
                if let Some(cap) = extra {
                    let _ = send_error(cap, sid, rid, LLM_ERR_BAD_REQUEST, 0);
                }
                revoke_extras(out, None);
            }
        }
    }

    fn handle_open(&mut self, out: &RecvOutput, rid: u32, extra: Option<u64>) {
        let Some(cap) = extra else {
            print("[llm_agent] OPEN without response capability\n");
            return;
        };
        if cap == 0 || rid == 0 || ids_session(out.words[1]) != 0 {
            let _ = send_error(cap, 0, rid, LLM_ERR_BAD_REQUEST, 0);
            revoke_extras(out, None);
            return;
        }
        let Some(engine) = self.engine.as_ref() else {
            let _ = send_error(cap, 0, rid, LLM_ERR_MODEL, 0);
            revoke_extras(out, None);
            return;
        };
        if self.kv.is_none() {
            let _ = send_error(cap, 0, rid, LLM_ERR_RESOURCE, 0);
            revoke_extras(out, None);
            return;
        }
        let max_new = open_max_new(out.words[2]);
        let declared = open_prompt_bytes(out.words[2]);
        let params = SamplingParams {
            max_new_tokens: max_new,
            temperature: open_temperature(out.words[3]),
            top_k: open_topk(out.words[4]),
            seed: out.words[LLM_OPEN_SEED_WORD],
        };
        if params.validate(engine.model.config.vocab()).is_err()
            || declared as usize > MAX_PROMPT_BYTES
        {
            let _ = send_error(cap, 0, rid, LLM_ERR_INVALID_PARAMS, LLM_MAX_PROMPT_BYTES as u32);
            revoke_extras(out, None);
            return;
        }
        let owner = out.sender_tid;
        if self.owner_sessions(owner) >= MAX_SESSIONS_PER_CLIENT {
            let _ = send_error(cap, 0, rid, LLM_ERR_SESSION_QUOTA, MAX_SESSIONS_PER_CLIENT as u32);
            revoke_extras(out, None);
            return;
        }
        let Some(slot) = self.free_slot() else {
            let _ = send_error(cap, 0, rid, LLM_ERR_NO_SLOTS, MAX_SESSIONS as u32);
            revoke_extras(out, None);
            return;
        };
        let sid = self.next_session_id;
        self.next_session_id = self.next_session_id.wrapping_add(1);
        if self.next_session_id == 0 {
            self.next_session_id = 1;
        }
        let state = GenerationState::new(SequenceId(slot), rid);
        self.sessions[slot] = Some(Session {
            session_id: sid,
            owner_tid: owner,
            resp_cap: cap,
            declared_prompt: declared,
            params,
            state,
            idle_ticks: 0,
        });

        let mut msg = MessageRegisters::new();
        msg.info.length = 8;
        msg.info.label = LLM_PROTO_LABEL;
        msg.words[0] = word0(LLM_OP_OPENED, LLM_PROTO_VERSION, 0);
        msg.words[1] = ids_word(0, rid);
        msg.words[2] = sid as u64;
        msg.words[3] = engine.model.config.context() as u64;
        msg.words[4] = MAX_PROMPT_BYTES as u64;
        msg.words[5] = engine.model.config.vocab() as u64;
        msg.words[6] = MAX_PROMPT_TOKENS as u64;
        if !send_msg(cap, &msg) {
            self.cleanup(slot);
            return;
        }
        print("[llm_agent] session open id=");
        print_u64(sid as u64);
        print(" owner=");
        print_u64(owner);
        print(" prompt_bytes=");
        print_u64(declared as u64);
        print(" max_new=");
        print_u64(max_new as u64);
        print("\n");
        revoke_extras(out, extra);
    }

    fn handle_prompt(&mut self, out: &RecvOutput, sid: u32, rid: u32, extra: Option<u64>) {
        let idx = match self.find_session(sid, out.sender_tid) {
            Ok(idx) => idx,
            Err(err) => {
                respond_session_error(extra, sid, rid, err);
                revoke_extras(out, None);
                return;
            }
        };
        let stored = self.sessions[idx].as_ref().unwrap().resp_cap;
        let result = {
            let s = self.sessions[idx].as_mut().unwrap();
            if let Err(err) = s.state.accept_request(rid) {
                Err((err, false))
            } else {
                let len = (out.words[2] & 0xFFFF_FFFF) as usize;
                if len > LLM_PROMPT_CHUNK_BYTES {
                    Err((SessionError::PromptOverflow, true))
                } else {
                    let text = take_text(&out.words, len);
                    let new_total = s.state.prompt_len_bytes + len;
                    if new_total > s.declared_prompt as usize {
                        Err((SessionError::PromptOverflow, true))
                    } else if let Err(err) =
                        s.state.append_prompt(&text[..len], MAX_PROMPT_BYTES)
                    {
                        Err((err, true))
                    } else {
                        s.idle_ticks = 0;
                        Ok(s.state.prompt_len_bytes as u32)
                    }
                }
            }
        };
        match result {
            Ok(total) => {
                let mut msg = MessageRegisters::new();
                msg.info.length = 8;
                msg.info.label = LLM_PROTO_LABEL;
                msg.words[0] = word0(LLM_OP_PROMPT_ACK, LLM_PROTO_VERSION, 0);
                msg.words[1] = ids_word(sid, rid);
                msg.words[2] = total as u64;
                if !send_msg(stored, &msg) {
                    self.cleanup(idx);
                }
            }
            Err((err, fatal)) => {
                let (code, detail) = map_session_error(err);
                let _ = send_error(stored, sid, rid, code, detail);
                if fatal {
                    self.cleanup(idx);
                }
            }
        }
        revoke_extras(out, None);
    }

    fn handle_start(&mut self, out: &RecvOutput, sid: u32, rid: u32, extra: Option<u64>) {
        let idx = match self.find_session(sid, out.sender_tid) {
            Ok(idx) => idx,
            Err(err) => {
                respond_session_error(extra, sid, rid, err);
                revoke_extras(out, None);
                return;
            }
        };
        let stored = self.sessions[idx].as_ref().unwrap().resp_cap;
        {
            let s = self.sessions[idx].as_mut().unwrap();
            if let Err(err) = s.state.accept_request(rid) {
                let (code, detail) = map_session_error(err);
                let _ = send_error(stored, sid, rid, code, detail);
                revoke_extras(out, None);
                return;
            }
            if s.state.prompt_len_bytes != s.declared_prompt as usize {
                let _ = send_error(stored, sid, rid, LLM_ERR_PROMPT_INCOMPLETE, 0);
                revoke_extras(out, None);
                return;
            }
        }

        let engine = self.engine.as_mut().unwrap();
        let kv = self.kv.as_mut().unwrap();
        let s = self.sessions[idx].as_mut().unwrap();
        s.idle_ticks = 0;
        let params = s.params;
        let result = s.state.start(engine, &mut kv.cache, params, MAX_PROMPT_BYTES);

        let mut msg = MessageRegisters::new();
        msg.info.length = 8;
        msg.info.label = LLM_PROTO_LABEL;
        msg.words[1] = ids_word(sid, rid);
        let mut text = [0u8; MAX_TEXT];
        let mut fatal = false;
        let op: u32;
        let mut debug_tokens = 0usize;
        match result {
            Ok(StepOutcome::Token { id }) => {
                let n = s
                    .state
                    .token_text(&engine.model.tokenizer, id, &mut text)
                    .unwrap_or(0);
                msg.words[0] = word0(LLM_OP_TOKEN, LLM_PROTO_VERSION, 0);
                msg.words[2] = token_word(id, n as u16, 0);
                put_text(&mut msg.words, &text[..n]);
                op = LLM_OP_TOKEN;
                debug_tokens = s.state.prompt_len;
            }
            Ok(StepOutcome::Done { reason, generated }) => {
                let n = s.state.finish_text(&mut text);
                msg.words[0] = word0(LLM_OP_DONE, LLM_PROTO_VERSION, 0);
                msg.words[2] = done_word(generated, map_finish(reason), n as u16);
                put_text(&mut msg.words, &text[..n]);
                op = LLM_OP_DONE;
            }
            Err(err) => {
                let (code, detail) = map_infer_error(err);
                msg.words[0] = word0(LLM_OP_ERROR, LLM_PROTO_VERSION, 0);
                msg.words[2] = error_word(code, detail);
                op = LLM_OP_ERROR;
                fatal = true;
            }
        }
        let send_ok = send_msg(stored, &msg);
        if op == LLM_OP_TOKEN {
            print("[llm_agent] prefill tokens=");
            print_u64(debug_tokens as u64);
            print(" first=");
            print_u64(token_id(msg.words[2]) as u64);
            print("\n");
        } else if op == LLM_OP_DONE {
            print("[llm_agent] session=");
            print_u64(sid as u64);
            print(" done generated=");
            print_u64(done_generated(msg.words[2]) as u64);
            print(" reason=");
            print_u64(done_reason(msg.words[2]) as u64);
            print("\n");
        } else {
            print("[llm_agent] session=");
            print_u64(sid as u64);
            print(" start error code=");
            print_u64(error_code(msg.words[2]) as u64);
            print("\n");
        }
        if !send_ok || fatal {
            self.cleanup(idx);
        }
        revoke_extras(out, None);
    }

    fn handle_next(&mut self, out: &RecvOutput, sid: u32, rid: u32, extra: Option<u64>) {
        let idx = match self.find_session(sid, out.sender_tid) {
            Ok(idx) => idx,
            Err(err) => {
                respond_session_error(extra, sid, rid, err);
                revoke_extras(out, None);
                return;
            }
        };
        let stored = self.sessions[idx].as_ref().unwrap().resp_cap;
        {
            let s = self.sessions[idx].as_mut().unwrap();
            if let Err(err) = s.state.accept_request(rid) {
                let (code, detail) = map_session_error(err);
                let _ = send_error(stored, sid, rid, code, detail);
                revoke_extras(out, None);
                return;
            }
        }

        let engine = self.engine.as_mut().unwrap();
        let kv = self.kv.as_mut().unwrap();
        let s = self.sessions[idx].as_mut().unwrap();
        s.idle_ticks = 0;
        let result = s.state.next(engine, &mut kv.cache);
        let mut msg = MessageRegisters::new();
        msg.info.length = 8;
        msg.info.label = LLM_PROTO_LABEL;
        msg.words[1] = ids_word(sid, rid);
        let mut text = [0u8; MAX_TEXT];
        let mut fatal = false;
        let op: u32;
        match result {
            Ok(StepOutcome::Token { id }) => {
                let n = s
                    .state
                    .token_text(&engine.model.tokenizer, id, &mut text)
                    .unwrap_or(0);
                msg.words[0] = word0(LLM_OP_TOKEN, LLM_PROTO_VERSION, 0);
                msg.words[2] = token_word(id, n as u16, 0);
                put_text(&mut msg.words, &text[..n]);
                op = LLM_OP_TOKEN;
            }
            Ok(StepOutcome::Done { reason, generated }) => {
                let n = s.state.finish_text(&mut text);
                msg.words[0] = word0(LLM_OP_DONE, LLM_PROTO_VERSION, 0);
                msg.words[2] = done_word(generated, map_finish(reason), n as u16);
                put_text(&mut msg.words, &text[..n]);
                op = LLM_OP_DONE;
            }
            Err(err) => {
                let (code, detail) = map_infer_error(err);
                msg.words[0] = word0(LLM_OP_ERROR, LLM_PROTO_VERSION, 0);
                msg.words[2] = error_word(code, detail);
                op = LLM_OP_ERROR;
                fatal = true;
            }
        }
        let send_ok = send_msg(stored, &msg);
        if op == LLM_OP_DONE {
            print("[llm_agent] session=");
            print_u64(sid as u64);
            print(" done generated=");
            print_u64(done_generated(msg.words[2]) as u64);
            print(" reason=");
            print_u64(done_reason(msg.words[2]) as u64);
            print("\n");
        } else if op == LLM_OP_ERROR {
            print("[llm_agent] session=");
            print_u64(sid as u64);
            print(" decode error code=");
            print_u64(error_code(msg.words[2]) as u64);
            print("\n");
        }
        if !send_ok || fatal {
            self.cleanup(idx);
        }
        revoke_extras(out, None);
    }

    fn handle_cancel(&mut self, out: &RecvOutput, sid: u32, rid: u32, extra: Option<u64>) {
        let idx = match self.find_session(sid, out.sender_tid) {
            Ok(idx) => idx,
            Err(err) => {
                respond_session_error(extra, sid, rid, err);
                revoke_extras(out, None);
                return;
            }
        };
        let stored = self.sessions[idx].as_ref().unwrap().resp_cap;
        let (active, accepted) = {
            let s = self.sessions[idx].as_mut().unwrap();
            match s.state.accept_request(rid) {
                Ok(()) => {
                    let kv = self.kv.as_mut().unwrap();
                    let active = s.state.cancel(&mut kv.cache);
                    (active, true)
                }
                Err(err) => {
                    let (code, detail) = map_session_error(err);
                    let _ = send_error(stored, sid, rid, code, detail);
                    (false, false)
                }
            }
        };
        if accepted {
            let mut msg = MessageRegisters::new();
            msg.info.length = 8;
            msg.info.label = LLM_PROTO_LABEL;
            msg.words[0] = word0(LLM_OP_CANCELLED, LLM_PROTO_VERSION, 0);
            msg.words[1] = ids_word(sid, rid);
            msg.words[2] = active as u64;
            let _ = send_msg(stored, &msg);
            print("[llm_agent] session=");
            print_u64(sid as u64);
            print(" cancelled active=");
            print_u64(active as u64);
            print("\n");
            self.cleanup(idx);
        }
        revoke_extras(out, None);
    }

    fn handle_close(&mut self, out: &RecvOutput, sid: u32, rid: u32, extra: Option<u64>) {
        let idx = match self.find_session(sid, out.sender_tid) {
            Ok(idx) => idx,
            Err(err) => {
                respond_session_error(extra, sid, rid, err);
                revoke_extras(out, None);
                return;
            }
        };
        let stored = self.sessions[idx].as_ref().unwrap().resp_cap;
        let (active, accepted) = {
            let s = self.sessions[idx].as_mut().unwrap();
            match s.state.accept_request(rid) {
                Ok(()) => {
                    let kv = self.kv.as_mut().unwrap();
                    let active = s.state.close(&mut kv.cache);
                    (active, true)
                }
                Err(err) => {
                    let (code, detail) = map_session_error(err);
                    let _ = send_error(stored, sid, rid, code, detail);
                    (false, false)
                }
            }
        };
        if accepted {
            let mut msg = MessageRegisters::new();
            msg.info.length = 8;
            msg.info.label = LLM_PROTO_LABEL;
            msg.words[0] = word0(LLM_OP_CLOSED, LLM_PROTO_VERSION, 0);
            msg.words[1] = ids_word(sid, rid);
            msg.words[2] = active as u64;
            let _ = send_msg(stored, &msg);
            self.cleanup(idx);
        }
        revoke_extras(out, None);
    }
}

fn send_msg(cap: u64, msg: &MessageRegisters) -> bool {
    cap != 0 && ipc_send_timeout(cap, msg, SEND_TIMEOUT_US) == 0
}

fn send_error(cap: u64, sid: u32, rid: u32, code: u32, detail: u32) -> bool {
    if cap == 0 {
        return false;
    }
    let mut msg = MessageRegisters::new();
    msg.info.length = 8;
    msg.info.label = LLM_PROTO_LABEL;
    msg.words[0] = word0(LLM_OP_ERROR, LLM_PROTO_VERSION, 0);
    msg.words[1] = ids_word(sid, rid);
    msg.words[2] = error_word(code, detail);
    send_msg(cap, &msg)
}

fn respond_session_error(extra: Option<u64>, sid: u32, rid: u32, err: SessionError) {
    let (code, detail) = map_session_error(err);
    if let Some(cap) = extra {
        let _ = send_error(cap, sid, rid, code, detail);
    }
}

fn revoke_extras(out: &RecvOutput, keep: Option<u64>) {
    let n = core::cmp::min(out.extra_caps_count as usize, 3);
    for i in 0..n {
        let cap = out.cap_slots[i];
        if cap != 0 && Some(cap) != keep {
            let _ = cnode_revoke(cap);
        }
    }
}

fn map_finish(reason: FinishReason) -> u32 {
    match reason {
        FinishReason::Eos => LLM_DONE_EOS,
        FinishReason::TokenLimit => LLM_DONE_TOKEN_LIMIT,
        FinishReason::ContextLimit => LLM_DONE_CONTEXT_LIMIT,
        FinishReason::Cancelled => LLM_DONE_CANCELLED,
    }
}

fn map_session_error(err: SessionError) -> (u32, u32) {
    match err {
        SessionError::NoSlots => (LLM_ERR_NO_SLOTS, MAX_SESSIONS as u32),
        SessionError::OwnerQuota => (LLM_ERR_SESSION_QUOTA, MAX_SESSIONS_PER_CLIENT as u32),
        SessionError::UnknownSession => (LLM_ERR_UNKNOWN_SESSION, 0),
        SessionError::Unauthorized => (LLM_ERR_UNAUTHORIZED, 0),
        SessionError::StaleRequest => (LLM_ERR_STALE_REQUEST, 0),
        SessionError::PromptIncomplete => (LLM_ERR_PROMPT_INCOMPLETE, 0),
        SessionError::PromptOverflow => (LLM_ERR_PROMPT_TOO_LONG, MAX_PROMPT_BYTES as u32),
        SessionError::InvalidState => (LLM_ERR_BAD_REQUEST, 0),
    }
}

fn map_infer_error(err: InferError) -> (u32, u32) {
    match err {
        InferError::Model(_) => (LLM_ERR_MODEL, 0),
        InferError::PromptTooLong { max, .. } => (LLM_ERR_PROMPT_TOO_LONG, max as u32),
        InferError::PromptTooManyTokens { max, .. } => {
            (LLM_ERR_PROMPT_TOO_LONG, max as u32)
        }
        InferError::ContextLimit { capacity, .. } => (LLM_ERR_CONTEXT_LIMIT, capacity as u32),
        InferError::TokenLimit { max, .. } => (LLM_ERR_TOKEN_LIMIT, max),
        InferError::InvalidParams => (LLM_ERR_INVALID_PARAMS, 0),
        InferError::InvalidUtf8 => (LLM_ERR_INVALID_UTF8, 0),
        InferError::NotStarted | InferError::Finished => (LLM_ERR_FINISHED, 0),
        InferError::OutOfMemory => (LLM_ERR_RESOURCE, 0),
        InferError::Kv(_) | InferError::Kernel(_) => (LLM_ERR_RESOURCE, 0),
    }
}

fn load_engine(payload_len: usize) -> Option<Engine<'static>> {
    if payload_len == 0 {
        print("[llm_agent] no model payload (loader arg0=0)\n");
        return None;
    }
    if payload_len < 160 || payload_len > MAX_MODEL_BYTES {
        print("[llm_agent] model payload length invalid: ");
        print_u64(payload_len as u64);
        print("\n");
        return None;
    }
    // SAFETY: the loader mapped exactly payload_len bytes of the checkpoint at
    // WEIGHTS_VADDR and passed that length as this thread's arg0. The mapping
    // belongs to this process for its lifetime, so a 'static borrow is sound.
    let payload: &'static [u8] =
        unsafe { core::slice::from_raw_parts(WEIGHTS_VADDR as *const u8, payload_len) };
    match Engine::load(payload, KernelPolicy::PortableTiled) {
        Ok(engine) => {
            print("[llm_agent] model loaded\n");
            Some(engine)
        }
        Err(err) => {
            print("[llm_agent] model rejected: ");
            let text = format!("{}", err);
            print(&text);
            print("\n");
            None
        }
    }
}

fn print_model(engine: &Engine<'_>, heap_plan: usize) {
    let cfg = &engine.model.config;
    print("[llm_agent] arch=veridian.llama1 layers=");
    print_u64(cfg.n_layers as u64);
    print(" d_model=");
    print_u64(cfg.d_model as u64);
    print(" heads=");
    print_u64(cfg.n_heads as u64);
    print(" kv_heads=");
    print_u64(cfg.n_kv_heads as u64);
    print(" head_dim=");
    print_u64(cfg.head_dim as u64);
    print(" ffn=");
    print_u64(cfg.ffn_dim as u64);
    print(" vocab=");
    print_u64(cfg.vocab_size as u64);
    print(" context=");
    print_u64(cfg.context_len as u64);
    print("\n");
    print("[llm_agent] checkpoint_bytes=");
    print_u64(engine.model.checkpoint_len as u64);
    print(" int4_linears=");
    print_u64(engine.model.int4_linear_count() as u64);
    print(" tokenizer_heap=");
    print_u64(engine.model.tokenizer.heap_bytes() as u64);
    print(" workspace=");
    print_u64(engine.workspace.bytes_used() as u64);
    print(" heap_plan=");
    print_u64(heap_plan as u64);
    print(" heap_size=");
    print_u64(LLM_HEAP_SIZE);
    print("\n");
    print("[llm_agent] sha256=");
    print_hex(&engine.model.sha256);
    print("\n");
}

fn selfcheck(engine: &mut Engine<'_>) {
    let prompt = "VeridianOS is a";
    let n = match engine.encode_prompt(prompt, true) {
        Ok(n) => n,
        Err(err) => {
            print("[llm_agent] selfcheck tokenize failed: ");
            let text = format!("{}", err);
            print(&text);
            print("\n");
            return;
        }
    };
    let tokens: Vec<u32> = engine.workspace.token_ids[..n].to_vec();
    if let Err(err) = engine.forward_full(&tokens) {
        print("[llm_agent] selfcheck forward failed: ");
        let text = format!("{}", err);
        print(&text);
        print("\n");
        return;
    }
    let id = argmax(engine.logits()).unwrap_or(u32::MAX);
    print("[llm_agent] selfcheck OK prompt_tokens=");
    print_u64(n as u64);
    print(" top_token=");
    print_u64(id as u64);
    print("\n");
}

fn register_with_naming_server() {
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str("llm_agent"),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    reg_msg.info.length = 5;
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;

    let mut out = RecvOutput::new();
    ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &reg_msg, &mut out, 0);
    if out.words[0] == 0 {
        print("[llm_agent] registered with naming server\n");
    } else {
        print("[llm_agent] registry registration failed\n");
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[llm_agent] Booting inference service...\n");
    libveridian::allocator::init_heap(AGENT_HEAP_BASE as usize, LLM_HEAP_SIZE as usize);
    print("[llm_agent] heap initialized (pre-provisioned)\n");

    let model_len = libveridian::syscalls::thread_arg0() as usize;
    let mut engine = load_engine(model_len);
    let mut heap_plan = 0usize;
    if let Some(e) = engine.as_ref() {
        heap_plan = e.model.tokenizer.heap_bytes() + e.workspace.bytes_used();
        print_model(e, heap_plan);
        print("[llm_agent] inference is single-threaded; KV access is serialized\n");
    }
    if let Some(e) = engine.as_mut() {
        selfcheck(e);
    }
    let kv = engine.as_ref().and_then(|e| ServiceKv::new(&e.model.config));
    if let (Some(e), Some(k)) = (engine.as_ref(), kv.as_ref()) {
        let total = heap_plan + k.plan_bytes + MAX_SESSIONS * core::mem::size_of::<Session>();
        print("[llm_agent] kv_bytes=");
        print_u64(k.plan_bytes as u64);
        print(" sessions=");
        print_u64(MAX_SESSIONS as u64);
        print(" worker_stacks=");
        print_u64(LLM_WORKER_COUNT as u64 * LLM_WORKER_STACK_SIZE);
        print(" planned_heap=");
        print_u64(total as u64);
        if total > LLM_HEAP_SIZE as usize {
            print("[llm_agent] WARNING: planned heap exceeds LLM_HEAP_SIZE\n");
        }
        let _ = e;
    } else if engine.is_some() {
        print("[llm_agent] WARNING: KV cache allocation failed; sessions unavailable\n");
    }

    register_with_naming_server();
    print("[llm_agent] service loop ready\n");
    let mut service = Service::new(engine, kv);
    service.run();
}

fn print_u64(mut value: u64) {
    let mut buf = [0u8; 20];
    if value == 0 {
        print("0");
        return;
    }
    let mut idx = buf.len();
    while value != 0 {
        idx -= 1;
        buf[idx] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    // SAFETY: only ASCII digits from `buf` are exposed.
    let s = unsafe { core::str::from_utf8_unchecked(&buf[idx..]) };
    print(s);
}

fn print_hex(bytes: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut buf = [0u8; 2];
    for &b in bytes {
        buf[0] = HEX[(b >> 4) as usize];
        buf[1] = HEX[(b & 0x0f) as usize];
        // SAFETY: HEX is ASCII.
        print(unsafe { core::str::from_utf8_unchecked(&buf) });
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[llm_agent] PANIC!\n");
    loop {
        yield_now();
    }
}
