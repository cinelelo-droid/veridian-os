//! # Scheduling Context
//!
//! Budget/period enforcement for Mixed-Criticality Systems (MCS) scheduling.
//! Each Scheduling Context tracks CPU time allocation per thread.

/// Scheduling Context — controls CPU time allocation for a thread.
#[derive(Debug, Clone)]
pub struct SchedContext {
    /// Maximum CPU time per period (in timer ticks).
    pub budget: u64,
    /// Remaining budget in the current period.
    pub remaining: u64,
    /// Period length (in timer ticks). Budget replenishes at period boundaries.
    pub period: u64,
    /// Tick when the current period started.
    pub period_start: u64,
}

impl SchedContext {
    /// Create a new scheduling context.
    pub fn new(budget: u64, period: u64) -> Self {
        Self {
            budget,
            remaining: budget,
            period,
            period_start: 0,
        }
    }

    /// Default scheduling context: 1000 micros budget, 1000 micros period (1ms time slice).
    pub fn default() -> Self {
        Self::new(1000, 1000)
    }

    /// Consume elapsed microseconds of budget.
    /// Returns true if budget is exhausted (preemption needed).
    pub fn tick_elapsed(&mut self, elapsed_micros: u64) -> bool {
        if self.remaining > elapsed_micros {
            self.remaining -= elapsed_micros;
        } else {
            self.remaining = 0;
        }
        self.remaining == 0
    }

    /// Consume one tick of budget.
    /// Returns true if budget is exhausted (preemption needed).
    pub fn tick(&mut self) -> bool {
        if self.remaining > 0 {
            self.remaining -= 1;
        }
        self.remaining == 0
    }

    /// Check if the period has elapsed and replenish if so. The
    /// rollover edge is the ONLY mover of `period_start` -- a wake or
    /// Ready re-admission inside an open window leaves the period
    /// clock alone, so `budget`/`period` enforcement holds instead of
    /// degenerating to budget-per-wake (corr-w25-sched-affinity-wake,
    /// F-SCHED-13).
    pub fn check_replenish(&mut self, current_tick: u64) -> bool {
        if current_tick >= self.period_start + self.period {
            self.replenish(current_tick);
            self.period_start = current_tick;
            true
        } else {
            false
        }
    }

    /// Top up `remaining` to `budget` without touching the period
    /// window. The quantum refill used at dispatch boundaries
    /// (demote, fastpath handoff); Ready re-admission doors ride
    /// `check_replenish` instead, so a wake inside an open period can
    /// never re-arm the clock (corr-w25-sched-affinity-wake,
    /// F-SCHED-13). `_current_tick` survives for callers holding the
    /// queue clock.
    pub fn replenish(&mut self, _current_tick: u64) {
        self.remaining = self.budget;
    }

    /// Whether this context has budget remaining.
    #[inline]
    pub fn has_budget(&self) -> bool {
        self.remaining > 0
    }
}
