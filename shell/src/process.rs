//! U41 native process control. No allocator, syscall, or wire dependency:
//! the shell supplies the real pm/clock backend; host tests execute this
//! same controller. All waits yield and have time, poll, and clock bounds.

pub const JOBS_MAX: usize = 8;
pub const NAME_MAX: usize = 28;
pub const DURATION_MAX_US: u64 = 60_000_000;
pub const MAX_POLLS: u32 = 1 << 20;
pub const STALLED_POLLS: u32 = 1 << 16;
pub const KILL_CONFIRM_US: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    BadDuration,
    DurationTooLong,
    DurationPrecision,
    ClockOverflow,
    ClockRegressed,
    ClockStalled,
    PollLimit,
    ServiceAbsent,
    Refused(u64),
    Wire,
    JobsFull,
    BadJob,
}

/// Decimal seconds, or an explicit us/ms/s/m suffix. Fractions must
/// represent an exact microsecond: no rounding a positive delay to zero.
pub fn duration_us(text: &str) -> Result<u64, Error> {
    let (number, unit) = if let Some(n) = text.strip_suffix("us") {
        (n, 1)
    } else if let Some(n) = text.strip_suffix("ms") {
        (n, 1_000)
    } else if let Some(n) = text.strip_suffix('s') {
        (n, 1_000_000)
    } else if let Some(n) = text.strip_suffix('m') {
        (n, 60_000_000)
    } else {
        (text, 1_000_000)
    };
    let (whole, fraction) = match number.split_once('.') {
        Some((w, f)) if !f.is_empty() => (w, Some(f)),
        Some(_) => return Err(Error::BadDuration),
        None => (number, None),
    };
    fn decimal(s: &str) -> Result<u64, Error> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::BadDuration);
        }
        s.bytes().try_fold(0u64, |n, b| {
            n.checked_mul(10)
                .and_then(|n| n.checked_add((b - b'0') as u64))
                .ok_or(Error::DurationTooLong)
        })
    }
    let base = decimal(whole)?
        .checked_mul(unit)
        .ok_or(Error::DurationTooLong)?;
    let part = if let Some(f) = fraction {
        if f.len() > 6 {
            return Err(Error::DurationPrecision);
        }
        let numerator = decimal(f)? * unit;
        let denominator = 10u64.pow(f.len() as u32);
        if numerator % denominator != 0 {
            return Err(Error::DurationPrecision);
        }
        numerator / denominator
    } else {
        0
    };
    let value = base.checked_add(part).ok_or(Error::DurationTooLong)?;
    if value > DURATION_MAX_US {
        Err(Error::DurationTooLong)
    } else {
        Ok(value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Live,
    Exited(u32),
    Killed(u32),
    Faulted(u32),
}

impl State {
    pub fn terminal(self) -> bool {
        !matches!(self, Self::Live)
    }

    pub fn success(self) -> bool {
        self == Self::Exited(0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kill {
    Acknowledged,
    AlreadyTerminal,
}

pub trait Backend {
    fn now_us(&mut self) -> u64;
    fn yield_now(&mut self);
    fn status(&mut self, pid: u64) -> Result<State, Error>;
    fn kill(&mut self, pid: u64) -> Result<Kill, Error>;
}

pub struct Deadline {
    end: u64,
    last: u64,
    stalled: u32,
    polls: u32,
}

impl Deadline {
    pub fn end_us(&self) -> u64 {
        self.end
    }

    pub fn new(now: u64, duration: u64) -> Result<Self, Error> {
        if duration > DURATION_MAX_US {
            return Err(Error::DurationTooLong);
        }
        Ok(Self {
            end: now.checked_add(duration).ok_or(Error::ClockOverflow)?,
            last: now,
            stalled: 0,
            polls: 0,
        })
    }

    pub fn expired(&mut self, now: u64) -> Result<bool, Error> {
        if now < self.last {
            return Err(Error::ClockRegressed);
        }
        if now >= self.end {
            return Ok(true);
        }
        self.stalled = if now == self.last {
            self.stalled + 1
        } else {
            0
        };
        self.last = now;
        self.polls += 1;
        if self.stalled >= STALLED_POLLS {
            return Err(Error::ClockStalled);
        }
        if self.polls >= MAX_POLLS {
            return Err(Error::PollLimit);
        }
        Ok(false)
    }
}

/// A sleep is cooperative scheduling, not a busy spin or a UTC clock.
pub fn sleep<B: Backend>(backend: &mut B, duration: u64) -> Result<(), Error> {
    let mut deadline = Deadline::new(backend.now_us(), duration)?;
    while !deadline.expired(backend.now_us())? {
        backend.yield_now();
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Wait {
    Terminal(State),
    Deadline,
    Failed(Error),
}

/// Observe terminal state before testing the deadline, including a
/// zero-duration check. Status uses a fresh, closed pm epoch per sample
/// in the native backend, so the child can itself use pm between polls.
pub fn wait<B: Backend>(backend: &mut B, pid: u64, mut deadline: Deadline) -> Wait {
    loop {
        match backend.status(pid) {
            Ok(state) if state.terminal() => return Wait::Terminal(state),
            Ok(_) => {}
            Err(error) => return Wait::Failed(error),
        }
        match deadline.expired(backend.now_us()) {
            Ok(true) => return Wait::Deadline,
            Ok(false) => backend.yield_now(),
            Err(error) => return Wait::Failed(error),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Timeout {
    Completed(State),
    /// KILL was acknowledged; the following bounded STATUS is the
    /// evidence of death (or an explicit unconfirmed result).
    Expired(Wait),
    Failed(Error),
}

/// Only the spawned pid is killed, once, after a live STATUS and a
/// reached deadline. Transport ambiguity never triggers a KILL retry.
pub fn timeout<B: Backend>(backend: &mut B, pid: u64, deadline: Deadline) -> Timeout {
    match wait(backend, pid, deadline) {
        Wait::Terminal(state) => Timeout::Completed(state),
        Wait::Failed(error) => Timeout::Failed(error),
        Wait::Deadline => {
            let killed = match backend.kill(pid) {
                Ok(kill) => kill,
                Err(error) => return Timeout::Failed(error),
            };
            let confirm = match Deadline::new(backend.now_us(), KILL_CONFIRM_US) {
                Ok(deadline) => wait(backend, pid, deadline),
                Err(error) => Wait::Failed(error),
            };
            match (killed, confirm) {
                (Kill::AlreadyTerminal, Wait::Terminal(state)) => Timeout::Completed(state),
                (Kill::AlreadyTerminal, Wait::Failed(error)) => Timeout::Failed(error),
                (Kill::AlreadyTerminal, _) => Timeout::Failed(Error::Wire),
                (Kill::Acknowledged, result) => Timeout::Expired(result),
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Job {
    pub id: u64,
    pub pid: u64,
    pub state: State,
    name: [u8; NAME_MAX],
    len: u8,
}

impl Job {
    pub fn name(&self) -> &[u8] {
        &self.name[..self.len as usize]
    }
}

pub struct Jobs {
    rows: [Option<Job>; JOBS_MAX],
    next: u64,
}

impl Jobs {
    pub const fn new() -> Self {
        Self {
            rows: [None; JOBS_MAX],
            next: 1,
        }
    }

    /// Check BEFORE spawning. Terminal records require explicit jobs -c;
    /// a full table never silently loses ownership of a live child.
    pub fn capacity(&self) -> Result<(), Error> {
        if self.next == u64::MAX || self.rows.iter().all(Option::is_some) {
            Err(Error::JobsFull)
        } else {
            Ok(())
        }
    }

    pub fn add(&mut self, pid: u64, name: &[u8]) -> Result<Job, Error> {
        self.capacity()?;
        if pid == 0
            || name.is_empty()
            || name.len() > NAME_MAX
            || self.rows.iter().flatten().any(|job| job.pid == pid)
        {
            return Err(Error::BadJob);
        }
        let mut job = Job {
            id: self.next,
            pid,
            state: State::Live,
            name: [0; NAME_MAX],
            len: name.len() as u8,
        };
        job.name[..name.len()].copy_from_slice(name);
        let slot = self
            .rows
            .iter_mut()
            .find(|row| row.is_none())
            .ok_or(Error::JobsFull)?;
        *slot = Some(job);
        self.next += 1;
        Ok(job)
    }

    pub fn row(&self, index: usize) -> Option<Job> {
        self.rows.get(index).copied().flatten()
    }

    pub fn by_id(&self, id: u64) -> Option<Job> {
        self.rows.iter().flatten().find(|job| job.id == id).copied()
    }

    pub fn observe(&mut self, pid: u64, state: State) {
        for job in self.rows.iter_mut().flatten().filter(|job| job.pid == pid) {
            // A terminal record cannot become live after a stale read.
            if !job.state.terminal() {
                job.state = state;
            }
        }
    }

    pub fn clear_terminal(&mut self) -> usize {
        let mut count = 0;
        for row in &mut self.rows {
            if row.is_some_and(|job| job.state.terminal()) {
                *row = None;
                count += 1;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Fake {
        now: u64,
        step: u64,
        states: VecDeque<Result<State, Error>>,
        kill: Result<Kill, Error>,
        killed: Vec<u64>,
        sampled: Vec<u64>,
        yielded: usize,
    }

    impl Fake {
        fn new(states: &[State]) -> Self {
            Self {
                now: 100,
                step: 10,
                states: states.iter().copied().map(Ok).collect(),
                kill: Ok(Kill::Acknowledged),
                killed: Vec::new(),
                sampled: Vec::new(),
                yielded: 0,
            }
        }
    }

    impl Backend for Fake {
        fn now_us(&mut self) -> u64 {
            self.now
        }
        fn yield_now(&mut self) {
            self.yielded += 1;
            self.now += self.step;
        }
        fn status(&mut self, pid: u64) -> Result<State, Error> {
            self.sampled.push(pid);
            self.states.pop_front().unwrap_or(Ok(State::Live))
        }
        fn kill(&mut self, pid: u64) -> Result<Kill, Error> {
            self.killed.push(pid);
            self.kill
        }
    }

    #[test]
    fn duration_units_and_exact_fractions() {
        for (text, expected) in [
            ("0", 0),
            ("1", 1_000_000),
            ("1m", 60_000_000),
            ("1us", 1),
            ("1.5s", 1_500_000),
            ("0.001ms", 1),
            ("0.000001", 1),
        ] {
            assert_eq!(duration_us(text), Ok(expected), "{text}");
        }
    }
    #[test]
    fn duration_refuses_shape_overflow_and_rounding() {
        for text in [
            "", ".1", "1.", "-1", "+1", "1h", "1 2", "1..2", "1e3", "1mS",
        ] {
            assert_eq!(duration_us(text), Err(Error::BadDuration), "{text}");
        }
        for text in ["61", "2m", "60.000001", "18446744073709551616us"] {
            assert_eq!(duration_us(text), Err(Error::DurationTooLong), "{text}");
        }
        for text in ["0.1us", "0.0001ms", "0.0000001s"] {
            assert_eq!(duration_us(text), Err(Error::DurationPrecision), "{text}");
        }
    }
    #[test]
    fn sleep_yields_until_elapsed_and_zero_is_noop() {
        let mut b = Fake::new(&[]);
        assert_eq!(sleep(&mut b, 25), Ok(()));
        assert_eq!((b.now, b.yielded), (130, 3));
        assert_eq!(sleep(&mut b, 0), Ok(()));
        assert_eq!(b.yielded, 3);
        assert!(b.sampled.is_empty());
    }
    #[test]
    fn stalled_clock_is_a_refusal_not_a_completed_sleep() {
        let mut b = Fake::new(&[]);
        b.step = 0;
        assert_eq!(sleep(&mut b, 1), Err(Error::ClockStalled));
        assert_eq!(b.yielded, STALLED_POLLS as usize - 1);
    }
    #[test]
    fn deadline_checked_overflow_regression_and_exact_edge() {
        assert!(matches!(
            Deadline::new(u64::MAX, 1),
            Err(Error::ClockOverflow)
        ));
        assert!(matches!(
            Deadline::new(0, DURATION_MAX_US + 1),
            Err(Error::DurationTooLong)
        ));
        let mut d = Deadline::new(100, 10).unwrap();
        assert_eq!(d.expired(99), Err(Error::ClockRegressed));
        assert_eq!(d.expired(109), Ok(false));
        assert_eq!(d.expired(110), Ok(true));
    }
    #[test]
    fn progressing_clock_still_has_a_total_poll_bound() {
        let mut d = Deadline::new(0, DURATION_MAX_US).unwrap();
        for n in 1..MAX_POLLS {
            assert_eq!(d.expired(n as u64), Ok(false));
        }
        assert_eq!(d.expired(MAX_POLLS as u64), Err(Error::PollLimit));
    }
    #[test]
    fn wait_preserves_all_terminal_classes_and_codes() {
        for state in [
            State::Exited(0),
            State::Exited(7),
            State::Killed(9),
            State::Faulted(13),
        ] {
            let mut b = Fake::new(&[State::Live, state]);
            let d = Deadline::new(b.now, 30).unwrap();
            assert_eq!(wait(&mut b, 42, d), Wait::Terminal(state));
            assert_eq!(b.sampled, [42, 42]);
            assert!(b.killed.is_empty());
        }
    }
    #[test]
    fn zero_wait_observes_completion_before_deadline() {
        let mut b = Fake::new(&[State::Exited(0)]);
        let d = Deadline::new(b.now, 0).unwrap();
        assert_eq!(wait(&mut b, 1, d), Wait::Terminal(State::Exited(0)));
        assert_eq!(b.yielded, 0);
    }
    #[test]
    fn wait_deadline_leaves_the_child_live() {
        let mut b = Fake::new(&[]);
        let d = Deadline::new(b.now, 20).unwrap();
        assert_eq!(wait(&mut b, 6, d), Wait::Deadline);
        assert_eq!(b.yielded, 2);
        assert!(b.killed.is_empty());
    }
    #[test]
    fn status_lapse_and_refusal_do_not_kill() {
        for e in [Error::Wire, Error::Refused(3), Error::ServiceAbsent] {
            let mut b = Fake::new(&[]);
            b.states.push_back(Err(e));
            let d = Deadline::new(b.now, 20).unwrap();
            assert_eq!(timeout(&mut b, 6, d), Timeout::Failed(e));
            assert!(b.killed.is_empty());
        }
    }
    #[test]
    fn timeout_completed_child_is_never_killed() {
        let mut b = Fake::new(&[State::Exited(7)]);
        let d = Deadline::new(b.now, 0).unwrap();
        assert_eq!(timeout(&mut b, 6, d), Timeout::Completed(State::Exited(7)));
        assert!(b.killed.is_empty());
    }
    #[test]
    fn timeout_kills_only_target_once_then_confirms_state() {
        let mut b = Fake::new(&[State::Live, State::Killed(123)]);
        let d = Deadline::new(b.now, 0).unwrap();
        assert_eq!(
            timeout(&mut b, 42, d),
            Timeout::Expired(Wait::Terminal(State::Killed(123)))
        );
        assert_eq!(b.killed, [42]);
        assert_eq!(b.sampled, [42, 42]);
    }
    #[test]
    fn ambiguous_kill_is_never_retried() {
        let mut b = Fake::new(&[]);
        b.kill = Err(Error::Wire);
        let d = Deadline::new(b.now, 0).unwrap();
        assert_eq!(timeout(&mut b, 42, d), Timeout::Failed(Error::Wire));
        assert_eq!(b.killed, [42]);
    }
    #[test]
    fn kill_exit_race_reads_the_real_exit_code() {
        let mut b = Fake::new(&[State::Live, State::Exited(0)]);
        b.kill = Ok(Kill::AlreadyTerminal);
        let d = Deadline::new(b.now, 0).unwrap();
        assert_eq!(timeout(&mut b, 42, d), Timeout::Completed(State::Exited(0)));
        assert_eq!(b.killed, [42]);
    }
    #[test]
    fn acknowledged_kill_with_no_death_is_explicitly_unconfirmed() {
        let mut b = Fake::new(&[]);
        b.step = KILL_CONFIRM_US;
        let d = Deadline::new(b.now, 0).unwrap();
        assert_eq!(timeout(&mut b, 42, d), Timeout::Expired(Wait::Deadline));
        assert_eq!(b.killed, [42]);
    }
    #[test]
    fn confirm_lapse_does_not_invent_a_killed_state() {
        let mut b = Fake::new(&[State::Live]);
        b.states.push_back(Err(Error::Wire));
        let d = Deadline::new(b.now, 0).unwrap();
        assert_eq!(
            timeout(&mut b, 42, d),
            Timeout::Expired(Wait::Failed(Error::Wire))
        );
        assert_eq!(b.killed, [42]);
    }
    #[test]
    fn already_terminal_without_terminal_readback_fails() {
        let mut b = Fake::new(&[]);
        b.step = KILL_CONFIRM_US;
        b.kill = Ok(Kill::AlreadyTerminal);
        let d = Deadline::new(b.now, 0).unwrap();
        assert_eq!(timeout(&mut b, 42, d), Timeout::Failed(Error::Wire));
    }
    #[test]
    fn jobs_bound_preflights_without_evicting_a_live_job() {
        let mut jobs = Jobs::new();
        for pid in 1..=JOBS_MAX as u64 {
            jobs.add(pid, b"hello").unwrap();
        }
        assert_eq!(jobs.capacity(), Err(Error::JobsFull));
        assert_eq!(jobs.add(99, b"bye"), Err(Error::JobsFull));
        assert_eq!(jobs.clear_terminal(), 0);
        assert_eq!(jobs.by_id(1).unwrap().pid, 1);
    }
    #[test]
    fn clearing_completed_jobs_retains_live_and_never_reuses_job_ids() {
        let mut jobs = Jobs::new();
        let a = jobs.add(10, b"hello").unwrap();
        jobs.add(20, b"bye").unwrap();
        jobs.observe(20, State::Exited(7));
        assert_eq!(jobs.clear_terminal(), 1);
        let c = jobs.add(30, b"echo").unwrap();
        assert_eq!(c.id, 3);
        assert_eq!(jobs.by_id(a.id).unwrap().state, State::Live);
        assert!(jobs.by_id(2).is_none());
    }
    #[test]
    fn terminal_jobs_are_monotone_and_names_are_owned() {
        let mut jobs = Jobs::new();
        let mut name = *b"hello";
        let job = jobs.add(10, &name).unwrap();
        name.fill(b'x');
        jobs.observe(10, State::Faulted(15));
        jobs.observe(10, State::Live);
        assert_eq!(jobs.by_id(job.id).unwrap().state, State::Faulted(15));
        assert_eq!(job.name(), b"hello");
    }
    #[test]
    fn invalid_or_duplicate_jobs_do_not_consume_capacity_or_ids() {
        let mut jobs = Jobs::new();
        for (pid, name) in [(0, b"x" as &[u8]), (1, b""), (1, &[b'x'; NAME_MAX + 1])] {
            assert_eq!(jobs.add(pid, name), Err(Error::BadJob));
        }
        assert_eq!(jobs.add(1, b"hello").unwrap().id, 1);
        assert_eq!(jobs.add(1, b"hello"), Err(Error::BadJob));
        assert_eq!(jobs.add(2, b"bye").unwrap().id, 2);
    }
}
