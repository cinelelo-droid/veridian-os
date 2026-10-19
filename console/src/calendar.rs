//! Gregorian calendar and a sixteen-entry agenda. No RTC or background alarms.
use crate::buffer::Buffer;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}
impl Date {
    pub const FIRST: Self = Self {
        year: 2026,
        month: 1,
        day: 1,
    };
    pub fn valid(self) -> bool {
        (1600..=9999).contains(&self.year)
            && (1..=12).contains(&self.month)
            && (1..=days(self.year, self.month)).contains(&self.day)
    }
    pub fn parse(b: &[u8]) -> Result<Self, &'static str> {
        if b.len() != 10
            || b[4] != b'-'
            || b[7] != b'-'
            || b.iter()
                .enumerate()
                .any(|(i, v)| i != 4 && i != 7 && !v.is_ascii_digit())
        {
            return Err("Data: AAAA-MM-DD, entre 1600 e 9999.");
        }
        let n = |a: usize, z: usize| {
            b[a..z]
                .iter()
                .fold(0u16, |v, &b| v * 10 + u16::from(b - b'0'))
        };
        let d = Self {
            year: n(0, 4),
            month: n(5, 7) as u8,
            day: n(8, 10) as u8,
        };
        if d.valid() {
            Ok(d)
        } else {
            Err("Dia, mes ou ano invalido.")
        }
    }
    pub fn write(self) -> [u8; 10] {
        let y = self.year;
        [
            b'0' + (y / 1000) as u8,
            b'0' + ((y / 100) % 10) as u8,
            b'0' + ((y / 10) % 10) as u8,
            b'0' + (y % 10) as u8,
            b'-',
            b'0' + self.month / 10,
            b'0' + self.month % 10,
            b'-',
            b'0' + self.day / 10,
            b'0' + self.day % 10,
        ]
    }
    pub fn shift(self, forward: bool) -> Option<Self> {
        let (year, month) = if forward {
            if self.month == 12 {
                (self.year.checked_add(1)?, 1)
            } else {
                (self.year, self.month + 1)
            }
        } else if self.month == 1 {
            (self.year.checked_sub(1)?, 12)
        } else {
            (self.year, self.month - 1)
        };
        let d = Self {
            year,
            month,
            day: self.day.min(days(year, month)),
        };
        d.valid().then_some(d)
    }
    /// Monday=0; proleptic Gregorian, independent of timezone and host clock.
    pub fn weekday(self) -> usize {
        let offsets = [0u32, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let mut y = u32::from(self.year);
        if self.month < 3 {
            y -= 1;
        }
        ((y + y / 4 - y / 100
            + y / 400
            + offsets[usize::from(self.month - 1)]
            + u32::from(self.day)
            + 6)
            % 7) as usize
    }
}
pub fn leap(y: u16) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
pub fn days(y: u16, m: u8) -> u8 {
    match m {
        2 => {
            if leap(y) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}
#[derive(Clone, Copy)]
pub struct Entry {
    pub date: Date,
    pub title: Buffer<48>,
    pub done: bool,
}
const EMPTY: Entry = Entry {
    date: Date::FIRST,
    title: Buffer::new(),
    done: false,
};
pub struct Agenda {
    pub editing: Option<usize>,
    pub entries: [Entry; 16],
    pub len: usize,
    pub date: Date,
    pub input: Buffer<10>,
    pub title: Buffer<48>,
    pub selected: usize,
    pub focus: bool,
    pub armed: u8,
    pub output: Buffer<1024>,
}
impl Agenda {
    pub const fn new() -> Self {
        Self {
            editing: None,
            entries: [EMPTY; 16],
            len: 0,
            date: Date::FIRST,
            input: Buffer::new(),
            title: Buffer::new(),
            selected: 0,
            focus: false,
            armed: 0,
            output: Buffer::new(),
        }
    }
    pub fn initialize(&mut self) {
        if self.input.len == 0 {
            self.set_date(self.date);
        }
    }
    pub fn begin(&mut self) -> Result<(), &'static str> {
        if self.selected >= self.len {
            return Err("Seleciona um compromisso.");
        }
        let e = self.entries[self.selected];
        self.editing = Some(self.selected);
        self.title = e.title;
        self.set_date(e.date);
        self.focus = true;
        Ok(())
    }
    pub fn cancel(&mut self) {
        self.editing = None;
        self.title.clear();
        self.armed = 0;
    }
    pub fn set_date(&mut self, date: Date) {
        self.date = date;
        self.input.clear();
        self.input.insert(&date.write());
        self.armed = 0;
    }
    pub fn accept_date(&mut self) -> Result<(), &'static str> {
        let d = Date::parse(self.input.value())?;
        self.set_date(d);
        Ok(())
    }
    pub fn shift(&mut self, forward: bool) -> Result<(), &'static str> {
        let d = self
            .date
            .shift(forward)
            .ok_or("Limite do calendario: 1600 a 9999.")?;
        self.set_date(d);
        Ok(())
    }
    pub fn add(&mut self) -> Result<(), &'static str> {
        let date = Date::parse(self.input.value())?;
        valid_title(self.title.value())?;
        if self.len == 16 && self.editing.is_none() {
            return Err("Agenda cheia: 16 compromissos.");
        }
        let done = if let Some(i) = self.editing {
            let done = self.entries[i].done;
            self.entries.copy_within(i + 1..self.len, i);
            self.len -= 1;
            done
        } else {
            false
        };
        let mut at = 0;
        while at < self.len && self.entries[at].date <= date {
            at += 1;
        }
        self.entries.copy_within(at..self.len, at + 1);
        self.entries[at] = Entry {
            date,
            title: self.title,
            done,
        };
        self.len += 1;
        self.selected = at;
        self.title.clear();
        self.editing = None;
        self.set_date(date);
        Ok(())
    }
    pub fn toggle(&mut self) -> Result<(), &'static str> {
        if self.editing.is_some() {
            return Err("Guarda ou cancela a edicao do compromisso.");
        }
        let e = self
            .entries
            .get_mut(self.selected)
            .filter(|_| self.selected < self.len)
            .ok_or("Seleciona um compromisso.")?;
        e.done = !e.done;
        self.armed = 0;
        Ok(())
    }
    pub fn remove(&mut self) -> Result<(), &'static str> {
        if self.editing.is_some() {
            return Err("Guarda ou cancela a edicao do compromisso.");
        }
        if self.selected >= self.len {
            return Err("Seleciona um compromisso.");
        }
        if self.armed != 1 {
            self.armed = 1;
            return Err("Volta a carregar em Apagar para confirmar.");
        }
        self.entries
            .copy_within(self.selected + 1..self.len, self.selected);
        self.len -= 1;
        self.entries[self.len] = EMPTY;
        self.selected = self.selected.min(self.len.saturating_sub(1));
        self.armed = 0;
        Ok(())
    }
    pub fn export(&mut self) {
        self.output.clear();
        for e in &self.entries[..self.len] {
            self.output.insert(&e.date.write());
            self.output.insert(if e.done { b" [x] " } else { b" [ ] " });
            self.output.insert(e.title.value());
            self.output.insert(b"\n");
        }
    }
    #[inline(never)]
    pub fn import(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        if self.editing.is_some() {
            return Err("Guarda ou cancela a edicao do compromisso.");
        }
        let confirmed = self.armed == 2 && self.output.value() == bytes;
        self.armed = 0;
        let mut count = 0;
        let mut previous = None;
        for line in lines(bytes) {
            let e = parse_entry(line)?;
            if previous.is_some_and(|d| d > e.date) {
                return Err("Agenda importada deve estar ordenada por data.");
            }
            previous = Some(e.date);
            count += 1;
            if count > 16 {
                return Err("Agenda importada excede 16 compromissos.");
            }
        }
        if self.len != 0 && !confirmed {
            self.armed = 2;
            self.output.clear();
            self.output.insert(bytes);
            return Err("Volta a importar para substituir a agenda atual.");
        }
        // Second pass cannot fail after full validation. No temporary entry array.
        for (i, line) in lines(bytes).enumerate() {
            self.entries[i] = parse_entry(line).unwrap();
        }
        self.entries[count..].fill(EMPTY);
        self.len = count;
        self.selected = 0;
        self.armed = 0;
        Ok(())
    }
}
fn valid_title(b: &[u8]) -> Result<(), &'static str> {
    if b.is_empty()
        || b.len() > 48
        || b.iter().all(|&b| b == b' ')
        || b.iter().any(|b| !(32..=126).contains(b))
    {
        Err("Titulo: 1 a 48 caracteres ASCII visiveis.")
    } else {
        Ok(())
    }
}
fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes
        .strip_suffix(b"\n")
        .unwrap_or(bytes)
        .split(|&b| b == b'\n')
        .filter(|line| !bytes.is_empty() || !line.is_empty())
}
fn parse_entry(line: &[u8]) -> Result<Entry, &'static str> {
    if line.len() < 16
        || &line[10..12] != b" ["
        || &line[13..15] != b"] "
        || !matches!(line[12], b' ' | b'x')
    {
        return Err("Agenda: AAAA-MM-DD [ ] titulo, uma linha por compromisso.");
    }
    let date = Date::parse(&line[..10])?;
    valid_title(&line[15..])?;
    let mut title = Buffer::new();
    title.insert(&line[15..]);
    Ok(Entry {
        date,
        title,
        done: line[12] == b'x',
    })
}
