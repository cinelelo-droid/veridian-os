//! Provider-owned process observations. No polling, IPC or fabricated resource metrics.
use crate::process_compare::{self as cmp, Delta};
use userland_rt::process_snapshot::Snapshot;
#[derive(Clone, Copy)]
pub struct Event {
    pub sequence: u64,
    pub at_us: u64,
    pub delta: Delta,
}
#[derive(Clone, Copy)]
pub struct Watch {
    pub id: u64,
    pub pid: u64,
    pub name: [u8; 32],
    pub word: u64,
    pub present: bool,
    pub alert: bool,
}
pub struct Journal {
    pub last: Snapshot,
    pub base: Snapshot,
    pub ready: bool,
    pub base_ready: bool,
    pub generation: u64,
    pub max_pid: u64,
    pub events: [Option<Event>; 16],
    pub event_len: usize,
    pub dropped: u64,
    pub next_event: u64,
    pub watches: [Option<Watch>; 8],
    pub watch_len: usize,
    pub next_watch: u64,
}
impl Journal {
    pub const fn new() -> Self {
        Self {
            last: Snapshot::EMPTY,
            base: Snapshot::EMPTY,
            ready: false,
            base_ready: false,
            generation: 0,
            max_pid: 0,
            events: [None; 16],
            event_len: 0,
            dropped: 0,
            next_event: 1,
            watches: [None; 8],
            watch_len: 0,
            next_watch: 1,
        }
    }
    fn next(&self) -> Result<u64, &'static str> {
        self.generation
            .checked_add(1)
            .ok_or("Revisoes de observacao esgotadas.")
    }
    pub fn alerts(&self) -> usize {
        self.watches[..self.watch_len]
            .iter()
            .flatten()
            .filter(|w| w.alert)
            .count()
    }
    pub fn watch(&self, id: u64) -> Option<&Watch> {
        self.watches[..self.watch_len]
            .iter()
            .flatten()
            .find(|w| w.id == id)
    }
    pub fn event(&self, id: u64) -> Option<&Event> {
        self.events[..self.event_len]
            .iter()
            .flatten()
            .find(|e| e.sequence == id)
    }
    fn push(&mut self, delta: Delta, at_us: u64) {
        self.events.copy_within(0..15, 1);
        self.events[0] = Some(Event {
            sequence: self.next_event,
            at_us,
            delta,
        });
        self.next_event += 1;
        if self.event_len == 16 {
            self.dropped = self.dropped.saturating_add(1);
        } else {
            self.event_len += 1;
        }
    }
    #[inline(never)]
    pub fn observe(&mut self, s: &Snapshot) -> Result<bool, &'static str> {
        cmp::valid(s)?;
        if self.ready {
            if s.observed_us < self.last.observed_us {
                return Err("Captura anterior a ultima observacao.");
            }
            if s.observed_us == self.last.observed_us {
                if s.len == self.last.len && s.rows[..s.len] == self.last.rows[..self.last.len] {
                    return Ok(false);
                }
                return Err("Mesmo carimbo com dados diferentes; captura recusada.");
            }
            for r in &s.rows[..s.len] {
                if cmp::by_pid(&self.last, r.pid).is_none() && r.pid <= self.max_pid {
                    return Err("PID reapareceu fora da ordem; captura recusada.");
                }
                if cmp::by_pid(&self.last, r.pid).is_some_and(|old| old.name != r.name)
                    || self.watches[..self.watch_len]
                        .iter()
                        .flatten()
                        .any(|w| w.pid == r.pid && w.name != r.name)
                {
                    return Err("PID mudou de nome; referencia nao redirecionada.");
                }
            }
        }
        let generation = self.next()?;
        let count = if self.ready {
            cmp::count(&self.last, s)
        } else {
            0
        };
        self.next_event
            .checked_add(count as u64)
            .ok_or("Identidades de eventos esgotadas.")?;
        for i in 0..count {
            let delta = cmp::nth(&self.last, s, i).unwrap();
            self.push(delta, s.observed_us);
        }
        for w in self.watches[..self.watch_len].iter_mut().flatten() {
            let r = cmp::by_pid(s, w.pid);
            let present = r.is_some();
            let next = r.map_or(w.word, cmp::word);
            if present != w.present || present && next != w.word {
                w.alert = true;
            }
            w.present = present;
            w.word = next;
        }
        self.last.rows.copy_from_slice(&s.rows);
        self.last.len = s.len;
        self.last.observed_us = s.observed_us;
        self.ready = true;
        self.max_pid = s.rows[..s.len]
            .iter()
            .map(|r| r.pid)
            .max()
            .unwrap_or(0)
            .max(self.max_pid);
        self.generation = generation;
        Ok(true)
    }
    pub fn pin(&mut self) -> Result<(), &'static str> {
        if !self.ready {
            return Err("Atualiza primeiro os processos.");
        }
        let generation = self.next()?;
        self.base.rows.copy_from_slice(&self.last.rows);
        self.base.len = self.last.len;
        self.base.observed_us = self.last.observed_us;
        self.base_ready = true;
        self.generation = generation;
        Ok(())
    }
    pub fn clear_base(&mut self) -> Result<(), &'static str> {
        let generation = self.next()?;
        self.base_ready = false;
        self.generation = generation;
        Ok(())
    }
    pub fn add_watch(&mut self, pid: u64) -> Result<u64, &'static str> {
        let r = *cmp::by_pid(&self.last, pid)
            .filter(|_| self.ready)
            .ok_or("PID indisponivel na captura.")?;
        if self.watches[..self.watch_len]
            .iter()
            .flatten()
            .any(|w| w.pid == pid)
        {
            return Err("Este PID ja esta acompanhado.");
        }
        if self.watch_len == 8 {
            return Err("Limite de oito processos acompanhados.");
        }
        let next = self
            .next_watch
            .checked_add(1)
            .ok_or("Identidades de acompanhamento esgotadas.")?;
        let generation = self.next()?;
        let id = self.next_watch;
        self.watches[self.watch_len] = Some(Watch {
            id,
            pid,
            name: r.name,
            word: cmp::word(&r),
            present: true,
            alert: false,
        });
        self.watch_len += 1;
        self.next_watch = next;
        self.generation = generation;
        Ok(id)
    }
    pub fn acknowledge(&mut self, id: Option<u64>) -> Result<(), &'static str> {
        if id.is_some_and(|id| self.watch(id).is_none()) {
            return Err("Referencia retirada; escolhe novamente.");
        }
        let generation = self.next()?;
        for w in self.watches[..self.watch_len].iter_mut().flatten() {
            if id.is_none_or(|id| id == w.id) {
                w.alert = false;
            }
        }
        self.generation = generation;
        Ok(())
    }
    pub fn remove_watch(&mut self, id: u64) -> Result<(), &'static str> {
        let at = self.watches[..self.watch_len]
            .iter()
            .position(|w| w.is_some_and(|w| w.id == id))
            .ok_or("Referencia retirada.")?;
        let generation = self.next()?;
        self.watches.copy_within(at + 1..self.watch_len, at);
        self.watch_len -= 1;
        self.watches[self.watch_len] = None;
        self.generation = generation;
        Ok(())
    }
    pub fn clear_events(&mut self) -> Result<(), &'static str> {
        let generation = self.next()?;
        self.events.fill(None);
        self.event_len = 0;
        self.dropped = 0;
        self.generation = generation;
        Ok(())
    }
}
