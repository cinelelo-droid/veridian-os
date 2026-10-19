//! A small monochrome document with atomic PBM interchange and reversible edits.
use crate::buffer::Buffer;
pub const WIDTH: usize = 24;
pub const HEIGHT: usize = 12;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brush {
    Ink,
    Erase,
    Line,
    Box,
    Fill,
}
impl Brush {
    pub fn next(self) -> Self {
        match self {
            Self::Ink => Self::Erase,
            Self::Erase => Self::Line,
            Self::Line => Self::Box,
            Self::Box => Self::Fill,
            Self::Fill => Self::Ink,
        }
    }
    pub fn name(self) -> &'static [u8] {
        match self {
            Self::Ink => b"Tinta",
            Self::Erase => b"Borracha",
            Self::Line => b"Linha: dois pontos",
            Self::Box => b"Retangulo: dois pontos",
            Self::Fill => b"Preencher regiao",
        }
    }
}
pub struct Studio {
    pub bits: [u8; 36],
    undo: [u8; 36],
    pub reversible: bool,
    pub brush: Brush,
    pub cursor: usize,
    pub anchor: Option<usize>,
    pub armed: bool,
    pub output: Buffer<640>,
}
impl Studio {
    pub const fn new() -> Self {
        Self {
            bits: [0; 36],
            undo: [0; 36],
            reversible: false,
            brush: Brush::Ink,
            cursor: 0,
            anchor: None,
            armed: false,
            output: Buffer::new(),
        }
    }
    pub fn pixel(&self, i: usize) -> bool {
        i < WIDTH * HEIGHT && self.bits[i / 8] & (1 << (i % 8)) != 0
    }
    fn set(&mut self, i: usize, v: bool) {
        if v {
            self.bits[i / 8] |= 1 << (i % 8)
        } else {
            self.bits[i / 8] &= !(1 << (i % 8))
        }
    }
    fn checkpoint(&mut self) {
        self.undo = self.bits;
        self.reversible = true;
        self.armed = false;
    }
    pub fn cycle(&mut self) {
        self.brush = self.brush.next();
        self.anchor = None;
        self.armed = false;
    }
    pub fn draw(&mut self, at: usize) {
        if at >= WIDTH * HEIGHT {
            return;
        }
        self.cursor = at;
        self.armed = false;
        if matches!(self.brush, Brush::Line | Brush::Box) && self.anchor.is_none() {
            self.anchor = Some(at);
            return;
        }
        self.checkpoint();
        match self.brush {
            Brush::Ink => self.set(at, true),
            Brush::Erase => self.set(at, false),
            Brush::Line | Brush::Box => {
                let a = self.anchor.take().unwrap_or(at);
                let (x0, y0, x1, y1) = (
                    (a % WIDTH) as isize,
                    (a / WIDTH) as isize,
                    (at % WIDTH) as isize,
                    (at / WIDTH) as isize,
                );
                if self.brush == Brush::Box {
                    for y in y0.min(y1)..=y0.max(y1) {
                        for x in x0.min(x1)..=x0.max(x1) {
                            if x == x0 || x == x1 || y == y0 || y == y1 {
                                self.set(y as usize * WIDTH + x as usize, true);
                            }
                        }
                    }
                } else {
                    let (mut x, mut y) = (x0, y0);
                    let dx = (x1 - x0).abs();
                    let dy = -(y1 - y0).abs();
                    let sx = if x0 < x1 { 1 } else { -1 };
                    let sy = if y0 < y1 { 1 } else { -1 };
                    let mut err = dx + dy;
                    loop {
                        self.set(y as usize * WIDTH + x as usize, true);
                        if x == x1 && y == y1 {
                            break;
                        }
                        let e = err * 2;
                        if e >= dy {
                            err += dy;
                            x += sx;
                        }
                        if e <= dx {
                            err += dx;
                            y += sy;
                        }
                    }
                }
            }
            Brush::Fill => {
                // Bounded reachability bitmap; no recursive flood-fill on the provider stack.
                let old = self.pixel(at);
                let mut seen = [0u8; 36];
                seen[at / 8] |= 1 << (at % 8);
                loop {
                    let mut changed = false;
                    for i in 0..WIDTH * HEIGHT {
                        if seen[i / 8] & (1 << (i % 8)) == 0 {
                            continue;
                        }
                        for n in [
                            i.checked_sub(WIDTH),
                            if i + WIDTH < WIDTH * HEIGHT {
                                Some(i + WIDTH)
                            } else {
                                None
                            },
                            if i % WIDTH > 0 { Some(i - 1) } else { None },
                            if i % WIDTH + 1 < WIDTH {
                                Some(i + 1)
                            } else {
                                None
                            },
                        ]
                        .into_iter()
                        .flatten()
                        {
                            if self.pixel(n) == old && seen[n / 8] & (1 << (n % 8)) == 0 {
                                seen[n / 8] |= 1 << (n % 8);
                                changed = true;
                            }
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                for i in 0..WIDTH * HEIGHT {
                    if seen[i / 8] & (1 << (i % 8)) != 0 {
                        self.set(i, !old);
                    }
                }
            }
        }
    }
    pub fn reverse(&mut self) -> Result<(), &'static str> {
        if !self.reversible {
            return Err("Ainda nao ha alteracao para desfazer.");
        }
        core::mem::swap(&mut self.bits, &mut self.undo);
        self.anchor = None;
        self.armed = false;
        Ok(())
    }
    pub fn clear(&mut self) -> Result<(), &'static str> {
        if !self.armed {
            self.armed = true;
            return Err("Volta a carregar em Limpar para confirmar.");
        }
        self.checkpoint();
        self.bits.fill(0);
        self.anchor = None;
        Ok(())
    }
    pub fn export(&mut self) {
        self.output.clear();
        self.output.insert(b"P1\n24 12\n");
        for i in 0..WIDTH * HEIGHT {
            self.output.insert(if self.pixel(i) { b"1" } else { b"0" });
            self.output
                .insert(if i % WIDTH + 1 == WIDTH { b"\n" } else { b" " });
        }
    }
    pub fn import(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        fn token<'a>(b: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
            loop {
                while b.get(*at).is_some_and(u8::is_ascii_whitespace) {
                    *at += 1;
                }
                if b.get(*at) == Some(&b'#') {
                    while b.get(*at).is_some_and(|&v| v != b'\n') {
                        *at += 1;
                    }
                } else {
                    break;
                }
            }
            let start = *at;
            while b
                .get(*at)
                .is_some_and(|v| !v.is_ascii_whitespace() && *v != b'#')
            {
                *at += 1;
            }
            (start != *at).then_some(&b[start..*at])
        }
        let mut at = 0;
        if token(bytes, &mut at) != Some(b"P1")
            || token(bytes, &mut at) != Some(b"24")
            || token(bytes, &mut at) != Some(b"12")
        {
            return Err("Importa PBM P1 de 24 por 12 pixeis.");
        }
        let mut bits = [0u8; 36];
        for i in 0..WIDTH * HEIGHT {
            match token(bytes, &mut at) {
                Some(b"0") => {}
                Some(b"1") => bits[i / 8] |= 1 << (i % 8),
                _ => return Err("PBM incompleto ou pixel invalido; desenho mantido."),
            }
        }
        if token(bytes, &mut at).is_some() {
            return Err("PBM com dados a mais; desenho mantido.");
        }
        self.checkpoint();
        self.bits = bits;
        self.anchor = None;
        Ok(())
    }
}
