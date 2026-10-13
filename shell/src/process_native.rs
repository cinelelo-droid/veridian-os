//! U41 shell adapter. Authority stays with the existing pm door. Every
//! STATUS/KILL attempt opens, drains, closes, and revokes its own epoch;
//! no job record owns a capability and no waiting loop holds the door.

use super::*;
use process::{Backend, Deadline, Error, Jobs, Kill, State, Timeout, Wait};

pub(super) enum RunMode {
    Foreground,
    Background,
    Timed(Deadline),
}

pub(super) fn launch_failure(con: u64, error: program_launch::Failure) {
    fail();
    con_write(con, b"run: ");
    con_write(con, match error.reason {
        program_launch::Reason::Malformed => b"malformed",
        program_launch::Reason::Deadline => b"launch deadline",
        program_launch::Reason::Transport => b"launch transport failure",
        program_launch::Reason::Clock => b"launch clock failure",
        program_launch::Reason::Protocol => b"launch protocol failure",
        program_launch::Reason::Refused(_) => b"launch refused",
    });
    con_write(con, match error.effect {
        program_launch::Effect::NotStarted => b" launch=not-started\r\n",
        program_launch::Effect::Possible => b" launch=possible (pid unconfirmed; no automatic retry)\r\n",
    });
}

// The shell has one dispatch thread. Copy a row before IPC; update the
// table only after the IPC returns, never retain a reference across it.
static mut JOB_TABLE: Jobs = Jobs::new();

pub(super) struct Native;

/// U52: the result remains valid even if its bounded acknowledgement
/// lapses. Never retry here or change the child's reported exit status.
pub(super) fn acknowledge_terminal(ep: u64, pid: u64, packed: u64) {
    let reply = userland_rt::call_words_deadline(
        ep,
        &[sc::SPAWN_OP_ACK_TERMINAL, pid, packed, 0, 0, 0, 0, 0],
        400_000,
    );
    if reply == sc::SPAWN_OP_ACK {
        return;
    }
    let reason = if veridian_shared::syscall_abi::is_lapse_word(reply) {
        "[SHELL] terminal cleanup deferred reason=transport; result retained\n"
    } else if sc::spawn_reply_split(reply).0 == sc::SPAWN_OP_ERR {
        "[SHELL] terminal cleanup deferred reason=refused; result retained\n"
    } else {
        "[SHELL] terminal cleanup deferred reason=protocol; result retained\n"
    };
    print(reason);
}

fn cached_terminal(pid: u64) -> Option<State> {
    // Job IDs/PIDs never wrap or reuse; a copied terminal observation
    // remains true after pm retires its acknowledged historical row.
    let jobs = unsafe { &*(&raw const JOB_TABLE) };
    (0..process::JOBS_MAX)
        .filter_map(|i| jobs.row(i))
        .find(|job| job.pid == pid && job.state.terminal())
        .map(|job| job.state)
}

impl Backend for Native {
    fn now_us(&mut self) -> u64 {
        libveridian::syscalls::sched_now_us()
    }

    fn yield_now(&mut self) {
        yield_now();
    }

    fn status(&mut self, pid: u64) -> Result<State, Error> {
        let ep = pm_open().ok_or(Error::ServiceAbsent)?;
        let result = (|| {
            let reply = call_words(ep, &[sc::SPAWN_OP_STATUS, pid, 0, 0, 0, 0, 0, 0]);
            if veridian_shared::syscall_abi::is_lapse_word(reply) {
                return Err(Error::Wire);
            }
            let (class, payload) = sc::spawn_reply_split(reply);
            if class == sc::SPAWN_OP_ERR {
                if payload == sc::SPAWN_ERR_NO_SUCH_PID {
                    if let Some(state) = cached_terminal(pid) {
                        return Ok(state);
                    }
                }
                return Err(Error::Refused(payload));
            }
            if class != sc::SPAWN_OP_ACK || payload != 1 {
                return Err(Error::Wire);
            }
            let mut row = [0u64; sc::SPAWN_ROW_WORDS];
            let drain = pull_bounded(
                || pm_next(ep),
                sc::SPAWN_ROW_WORDS,
                spawn_pull_word,
                |i, word| row[i] = word,
            );
            let PullDrain::Done { tail, .. } = drain else {
                return Err(Error::Wire);
            };
            let (class, payload) = sc::spawn_reply_split(tail);
            if class == sc::SPAWN_OP_ERR {
                return Err(Error::Refused(payload));
            }
            if class != sc::SPAWN_OP_DONE || row[0] != pid {
                return Err(Error::Wire);
            }
            let code = (row[1] >> 32) as u32;
            let state = match row[1] & 0xFFFF_FFFF {
                sc::SPAWN_STATE_LIVE if code == 0 => Ok(State::Live),
                sc::SPAWN_STATE_EXITED => Ok(State::Exited(code)),
                sc::SPAWN_STATE_KILLED => Ok(State::Killed(code)),
                sc::SPAWN_STATE_FAULTED => Ok(State::Faulted(code)),
                _ => Err(Error::Wire),
            }?;
            if state.terminal() {
                acknowledge_terminal(ep, pid, row[1]);
            }
            Ok(state)
        })();
        pm_close(ep);
        result
    }

    fn kill(&mut self, pid: u64) -> Result<Kill, Error> {
        let ep = pm_open().ok_or(Error::ServiceAbsent)?;
        let reply = call_words(ep, &[sc::SPAWN_OP_KILL, pid, 0, 0, 0, 0, 0, 0]);
        pm_close(ep);
        if veridian_shared::syscall_abi::is_lapse_word(reply) {
            return Err(Error::Wire);
        }
        let (class, payload) = sc::spawn_reply_split(reply);
        match (class, payload) {
            (sc::SPAWN_OP_ACK, actual) if actual == pid => Ok(Kill::Acknowledged),
            (sc::SPAWN_OP_ERR, sc::SPAWN_ERR_ALREADY_EXITED) => Ok(Kill::AlreadyTerminal),
            (sc::SPAWN_OP_ERR, code) => Err(Error::Refused(code)),
            _ => Err(Error::Wire),
        }
    }
}

fn error_line(con: u64, verb: &str, error: Error) {
    con_write(con, verb.as_bytes());
    con_write(con, b": ");
    let tag = match error {
        Error::BadDuration => "bad duration",
        Error::DurationTooLong => "duration exceeds 60s",
        Error::DurationPrecision => "duration must be exact microseconds (<=6 decimals)",
        Error::ClockOverflow => "clock overflow",
        Error::ClockRegressed => "clock regressed",
        Error::ClockStalled => "clock stalled",
        Error::PollLimit => "poll limit",
        Error::ServiceAbsent => "pm absent or epoch busy",
        Error::Wire => "wire lapsed or malformed",
        Error::JobsFull => "jobs full (use jobs -c after completion)",
        Error::BadJob => "no such job or invalid job",
        Error::Refused(code) => {
            pm_err_tag(con, code);
            con_write(con, b"\r\n");
            return;
        }
    };
    refuse_line(con, tag);
}

fn report_state(con: u64, prefix: &[u8], pid: u64, state: State) {
    let mut line = [0u8; 96];
    let mut n = build_dec_tail(&mut line, prefix, pid);
    let (tag, code) = match state {
        State::Live => (b" running" as &[u8], None),
        State::Exited(code) => (b" exited code=" as &[u8], Some(code)),
        State::Killed(code) => (b" killed code=" as &[u8], Some(code)),
        State::Faulted(code) => (b" faulted code=" as &[u8], Some(code)),
    };
    n = push_str(&mut line, n, tag);
    if let Some(code) = code {
        n = push_dec(&mut line, n, code as u64);
    }
    n = push_str(&mut line, n, b"\r\n");
    con_write(con, &line[..n]);
    unsafe {
        (&mut *(&raw mut JOB_TABLE)).observe(pid, state);
    }
}

pub(super) fn cmd_run(con: u64, arg: Option<&str>) {
    let (mode, arg) = match arg.and_then(|a| a.strip_prefix("--background")) {
        Some(rest) if rest.is_empty() || rest.starts_with(' ') => {
            (RunMode::Background, Some(rest.trim()))
        }
        _ => (RunMode::Foreground, arg),
    };
    cmd_run_mode(con, arg, mode);
}

pub(super) fn background_capacity(con: u64) -> bool {
    match unsafe { (&*(&raw const JOB_TABLE)).capacity() } {
        Ok(()) => true,
        Err(error) => {
            error_line(con, "run", error);
            false
        }
    }
}

pub(super) fn record_background(con: u64, pid: u64, name: &[u8]) {
    match unsafe { (&mut *(&raw mut JOB_TABLE)).add(pid, name) } {
        Ok(job) => {
            let mut line = [0u8; 96];
            let n = build_dec_tail(&mut line, b"job %", job.id);
            let n = push_str(&mut line, n, b" pid=");
            let n = push_dec(&mut line, n, job.pid);
            let n = push_str(&mut line, n, b" background\r\n");
            con_write(con, &line[..n]);
        }
        Err(error) => error_line(con, "run", error),
    }
}

pub(super) fn cmd_jobs(con: u64, arg: Option<&str>) {
    let clear = match arg.unwrap_or("").trim() {
        "" => false,
        "-c" => true,
        _ => {
            refuse_line(con, "usage: jobs [-c]");
            return;
        }
    };
    let mut count = 0;
    for index in 0..process::JOBS_MAX {
        let Some(mut job) = (unsafe { (&*(&raw const JOB_TABLE)).row(index) }) else {
            continue;
        };
        count += 1;
        if !job.state.terminal() {
            match Native.status(job.pid) {
                Ok(state) => {
                    unsafe {
                        (&mut *(&raw mut JOB_TABLE)).observe(job.pid, state);
                    }
                    job.state = state;
                }
                Err(error) => {
                    // Keep the record and refuse; the cached live state
                    // cannot be presented as a fresh successful STATUS.
                    let mut line = [0u8; 64];
                    let n = build_dec_tail(&mut line, b"job %", job.id);
                    let n = push_str(&mut line, n, b" pid=");
                    let n = push_dec(&mut line, n, job.pid);
                    let n = push_str(&mut line, n, b" unavailable\r\n");
                    con_write(con, &line[..n]);
                    error_line(con, "jobs", error);
                    continue;
                }
            }
        }
        let mut line = [0u8; 96];
        let n = build_dec_tail(&mut line, b"job %", job.id);
        let n = push_str(&mut line, n, b" name=");
        let n = push_str(&mut line, n, job.name());
        let n = push_str(&mut line, n, b"\r\n");
        con_write(con, &line[..n]);
        report_state(con, b"job pid=", job.pid, job.state);
    }
    if count == 0 {
        con_line(con, "jobs: none");
    }
    if clear {
        let cleared = unsafe { (&mut *(&raw mut JOB_TABLE)).clear_terminal() };
        let mut line = [0u8; 48];
        let n = build_dec_tail(&mut line, b"jobs: cleared=", cleared as u64);
        let n = push_str(&mut line, n, b"\r\n");
        con_write(con, &line[..n]);
    }
}

pub(super) fn cmd_wait(con: u64, arg: Option<&str>) {
    let mut words = arg.unwrap_or("").split_whitespace();
    let mut target = words.next();
    let duration = if target == Some("-t") {
        let Some(text) = words.next() else {
            refuse_line(con, "usage: wait [-t DURATION] <pid|%job>");
            return;
        };
        let duration = match process::duration_us(text) {
            Ok(duration) => duration,
            Err(error) => {
                error_line(con, "wait", error);
                return;
            }
        };
        target = words.next();
        duration
    } else {
        process::DURATION_MAX_US
    };
    if words.next().is_some() || target.is_none() {
        refuse_line(con, "usage: wait [-t DURATION] <pid|%job>");
        return;
    }
    let target = target.unwrap_or("");
    let pid = if let Some(id) = target.strip_prefix('%') {
        parse_pid(Some(id.as_bytes()))
            .and_then(|id| unsafe { (&*(&raw const JOB_TABLE)).by_id(id) })
            .map(|job| job.pid)
    } else {
        parse_pid(Some(target.as_bytes())).filter(|pid| *pid != 0)
    };
    let Some(pid) = pid else {
        error_line(con, "wait", Error::BadJob);
        return;
    };
    let deadline = match Deadline::new(Native.now_us(), duration) {
        Ok(deadline) => deadline,
        Err(error) => {
            error_line(con, "wait", error);
            return;
        }
    };
    match process::wait(&mut Native, pid, deadline) {
        Wait::Terminal(state) => {
            report_state(con, b"wait pid=", pid, state);
            if !state.success() {
                fail();
            }
        }
        Wait::Deadline => {
            report_state(con, b"wait pid=", pid, State::Live);
            refuse_line(con, "wait: deadline reached (child remains live)");
        }
        Wait::Failed(error) => error_line(con, "wait", error),
    }
}

pub(super) fn cmd_timeout(con: u64, arg: Option<&str>) {
    let Some((duration, command)) = arg.unwrap_or("").trim().split_once(' ') else {
        refuse_line(con, "usage: timeout DURATION <name> [args...]");
        return;
    };
    let command = command.trim();
    if command.is_empty() || command.starts_with('-') {
        refuse_line(con, "usage: timeout DURATION <name> [args...]");
        return;
    }
    let deadline = process::duration_us(duration)
        .and_then(|duration| Deadline::new(Native.now_us(), duration));
    match deadline {
        Ok(deadline) => cmd_run_mode(con, Some(command), RunMode::Timed(deadline)),
        Err(error) => error_line(con, "timeout", error),
    }
}

pub(super) fn finish_timeout(con: u64, pid: u64, deadline: Deadline) {
    match process::timeout(&mut Native, pid, deadline) {
        Timeout::Completed(state) => {
            report_state(con, b"timeout pid=", pid, state);
            if !state.success() {
                fail();
            }
        }
        Timeout::Expired(result) => {
            refuse_line(con, "timeout: deadline reached; kill acknowledged");
            match result {
                Wait::Terminal(state) => report_state(con, b"timeout pid=", pid, state),
                Wait::Deadline => refuse_line(con, "timeout: termination unconfirmed (still live)"),
                Wait::Failed(error) => error_line(con, "timeout confirmation", error),
            }
        }
        Timeout::Failed(error) => error_line(con, "timeout", error),
    }
}

pub(super) fn cmd_sleep(con: u64, arg: Option<&str>) {
    let Some(text) = arg.filter(|text| !text.trim().is_empty()) else {
        refuse_line(con, "usage: sleep DURATION");
        return;
    };
    if let Err(error) =
        process::duration_us(text.trim()).and_then(|duration| process::sleep(&mut Native, duration))
    {
        error_line(con, "sleep", error);
    }
}

pub(super) fn cmd_uptime(con: u64, arg: Option<&str>) {
    if arg.is_some_and(|arg| !arg.trim().is_empty()) {
        refuse_line(con, "usage: uptime");
        return;
    }
    let mut line = [0u8; 64];
    let n = build_dec_tail(&mut line, b"uptime ", Native.now_us());
    let n = push_str(&mut line, n, b" us (scheduler monotonic)\r\n");
    con_write(con, &line[..n]);
}
