//! Pure placement recipes. No application data, device access, or implicit I/O.
use crate::{
    actions::App,
    session::{APPS, Arrangement, Session, State},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map {
    pub space: u8,
    pub homes: [u8; 7],
    pub states: [State; 7],
    pub expanded: u8,
    pub visible: Option<App>,
}
pub fn index(app: App) -> usize {
    APPS.iter().position(|a| *a == app).unwrap()
}
pub fn state(s: State) -> &'static [u8] {
    match s {
        State::Closed => b"Fechada",
        State::Open => b"Aberta",
        State::Minimized => b"Minimizada",
    }
}
impl Map {
    pub fn capture(a: &Arrangement) -> Self {
        let mut m = Self {
            space: a.space as u8,
            homes: [0; 7],
            states: a.states,
            expanded: 0,
            visible: a.visible,
        };
        for i in 0..7 {
            m.homes[i] = a.homes[i] as u8;
            if a.maximized[i] {
                m.expanded |= 1 << i;
            }
        }
        m
    }
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.space >= 4
            || self.homes.iter().any(|h| *h >= 4)
            || self.expanded & 128 != 0
            || self.visible.is_some_and(|a| {
                let i = index(a);
                self.states[i] != State::Open || self.homes[i] != self.space
            })
        {
            return Err("Disposicao invalida; ambiente conservado.");
        }
        Ok(())
    }
    pub fn active_mask(&self) -> u8 {
        (0..7).fold(0, |m, i| {
            m | if self.states[i] != State::Closed {
                1 << i
            } else {
                0
            }
        })
    }
    pub fn changes(&self, other: &Self) -> usize {
        (0..7)
            .filter(|i| {
                self.homes[*i] != other.homes[*i]
                    || self.states[*i] != other.states[*i]
                    || (self.expanded ^ other.expanded) & (1 << *i) != 0
            })
            .count()
    }
    pub fn finish(&self, base: &Arrangement) -> Result<Arrangement, &'static str> {
        self.validate()?;
        let mut a = *base;
        a.space = self.space as usize;
        a.states = self.states;
        a.visible = self.visible;
        for i in 0..7 {
            a.homes[i] = self.homes[i] as usize;
            a.maximized[i] = self.expanded & (1 << i) != 0;
        }
        for s in 0..4 {
            a.focus[s] = a.focus[s].filter(|app| {
                let i = index(*app);
                a.homes[i] == s && a.states[i] == State::Open
            });
        }
        a.focus[a.space] = a.visible;
        if let Some(app) = a.visible {
            let at = a.recent.iter().position(|a| *a == app).unwrap();
            a.recent.copy_within(0..at, 1);
            a.recent[0] = app;
        }
        Ok(a)
    }
    fn fallback(&mut self, base: &Arrangement) {
        if self.visible.is_none_or(|app| {
            let i = index(app);
            self.homes[i] != self.space || self.states[i] != State::Open
        }) {
            self.visible = base.recent.iter().copied().find(|app| {
                let i = index(*app);
                self.homes[i] == self.space && self.states[i] == State::Open
            });
        }
    }
    pub fn move_many(
        &mut self,
        mask: u8,
        destination: u8,
        base: &Arrangement,
    ) -> Result<(), &'static str> {
        if destination >= 4 || mask == 0 || mask & !self.active_mask() != 0 {
            return Err("Escolhe vistas abertas e um dos quatro espacos.");
        }
        for i in 0..7 {
            if mask & (1 << i) != 0 {
                self.homes[i] = destination;
            }
        }
        self.fallback(base);
        Ok(())
    }
    pub fn focus(&mut self, keep: u8, base: &Arrangement) -> Result<(), &'static str> {
        if keep == 0 || keep & !self.active_mask() != 0 {
            return Err("Escolhe pelo menos uma vista aberta para o foco.");
        }
        if !(0..7).any(|i| self.homes[i] == self.space && keep & (1 << i) != 0) {
            return Err("O foco precisa de uma vista neste espaco.");
        }
        for i in 0..7 {
            if self.homes[i] == self.space && self.states[i] != State::Closed {
                self.states[i] = if keep & (1 << i) != 0 {
                    State::Open
                } else {
                    State::Minimized
                };
            }
        }
        self.fallback(base);
        Ok(())
    }
    pub fn single(&mut self, app: App, action: u8, base: &Arrangement) -> Result<(), &'static str> {
        let i = index(app);
        if self.states[i] == State::Closed {
            return Err("Abre primeiro esta vista.");
        }
        match action {
            1 => self.states[i] = State::Minimized,
            2 => self.expanded ^= 1 << i,
            3 => {
                self.states[i] = State::Open;
                self.space = self.homes[i];
                self.visible = Some(app);
            }
            _ => return Err("Acao de vista indisponivel."),
        }
        self.fallback(base);
        Ok(())
    }
}
pub fn current(s: &Session) -> Map {
    Map::capture(&s.capture_arrangement())
}
