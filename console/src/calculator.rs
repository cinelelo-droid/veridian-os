//! Checked integer expressions and a bounded session history. No service access.
use crate::{
    buffer::Buffer,
    canvas::{self, Paint, Pixels},
    controls,
    fonts::MONO,
    keyboard::Edit,
    layout::Rect,
    theme::Theme,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Empty,
    Syntax,
    Parentheses,
    Overflow,
    Zero,
}
impl Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => "Escreve uma expressao.",
            Self::Syntax => "Expressao invalida.",
            Self::Parentheses => "Parenteses invalidos; maximo de 8 niveis.",
            Self::Overflow => "Resultado fora dos inteiros de 64 bits.",
            Self::Zero => "Divisao por zero.",
        }
    }
}
struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl Parser<'_> {
    fn space(&mut self) {
        while self.bytes.get(self.at) == Some(&b' ') {
            self.at += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.space();
        self.bytes.get(self.at).copied()
    }
    fn expression(&mut self, depth: u8) -> Result<i64, Error> {
        let mut value = self.product(depth)?;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            self.at += 1;
            let rhs = self.product(depth)?;
            value = if op == b'+' {
                value.checked_add(rhs)
            } else {
                value.checked_sub(rhs)
            }
            .ok_or(Error::Overflow)?;
        }
        Ok(value)
    }
    fn product(&mut self, depth: u8) -> Result<i64, Error> {
        let mut value = self.factor(depth)?;
        while let Some(op @ (b'*' | b'/' | b'%')) = self.peek() {
            self.at += 1;
            let rhs = self.factor(depth)?;
            if rhs == 0 && op != b'*' {
                return Err(Error::Zero);
            }
            value = match op {
                b'*' => value.checked_mul(rhs),
                b'/' => value.checked_div(rhs),
                _ => value.checked_rem(rhs),
            }
            .ok_or(Error::Overflow)?;
        }
        Ok(value)
    }
    fn factor(&mut self, depth: u8) -> Result<i64, Error> {
        let mut negative = false;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            negative ^= op == b'-';
            self.at += 1;
        }
        if self.peek() == Some(b'(') {
            if depth == 8 {
                return Err(Error::Parentheses);
            }
            self.at += 1;
            let value = self.expression(depth + 1)?;
            if self.peek() != Some(b')') {
                return Err(Error::Parentheses);
            }
            self.at += 1;
            return if negative {
                value.checked_neg().ok_or(Error::Overflow)
            } else {
                Ok(value)
            };
        }
        self.space();
        let start = self.at;
        let mut value = 0u64;
        while let Some(digit @ b'0'..=b'9') = self.bytes.get(self.at).copied() {
            value = value
                .checked_mul(10)
                .and_then(|v| v.checked_add((digit - b'0') as u64))
                .ok_or(Error::Overflow)?;
            self.at += 1;
        }
        if self.at == start {
            return Err(Error::Syntax);
        }
        if negative && value == 1u64 << 63 {
            Ok(i64::MIN)
        } else {
            let n = i64::try_from(value).map_err(|_| Error::Overflow)?;
            Ok(if negative { -n } else { n })
        }
    }
}
pub fn evaluate(bytes: &[u8]) -> Result<i64, Error> {
    if bytes.len() > 64 {
        return Err(Error::Syntax);
    }
    if bytes.iter().all(|&b| b == b' ') {
        return Err(Error::Empty);
    }
    let mut p = Parser { bytes, at: 0 };
    let value = p.expression(0)?;
    if p.peek().is_some() {
        Err(Error::Syntax)
    } else {
        Ok(value)
    }
}
pub fn number(value: i64, buffer: &mut [u8; 21]) -> &[u8] {
    let mut n = value.unsigned_abs();
    let mut at = buffer.len();
    loop {
        at -= 1;
        buffer[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if value < 0 {
        at -= 1;
        buffer[at] = b'-';
    }
    &buffer[at..]
}
#[derive(Clone, Copy)]
pub struct Entry {
    pub expression: Buffer<64>,
    pub value: i64,
}
pub struct Calculator {
    pub input: Buffer<64>,
    pub result: Option<i64>,
    pub error: Option<&'static str>,
    pub history: [Option<Entry>; 4],
    pub len: usize,
    fresh: bool,
}
pub const FIELD: Rect = Rect::new(56, 132, 340, 36);
pub const KEYS: &[u8] = b"789/456*123-0()+CB%=";
pub fn key_rect(index: usize) -> Rect {
    Rect::new(56 + index % 4 * 86, 248 + index / 4 * 42, 78, 34)
}
impl Calculator {
    pub const fn new() -> Self {
        Self {
            input: Buffer::new(),
            result: None,
            error: None,
            history: [None; 4],
            len: 0,
            fresh: false,
        }
    }
    pub fn key(&mut self, byte: u8) {
        self.error = None;
        match byte {
            b'\n' | b'\r' | b'=' => match evaluate(self.input.value()) {
                Ok(value) => {
                    self.result = Some(value);
                    self.history.copy_within(0..3, 1);
                    self.history[0] = Some(Entry {
                        expression: self.input,
                        value,
                    });
                    self.len = (self.len + 1).min(4);
                    self.fresh = true;
                }
                Err(error) => {
                    self.result = None;
                    self.error = Some(error.message());
                    self.fresh = false;
                }
            },
            27 | b'c' | b'C' => {
                self.input.clear();
                self.result = None;
                self.fresh = false;
            }
            8 | 127 => {
                self.fresh = false;
                self.input.key(byte);
            }
            b'0'..=b'9' | b'+' | b'-' | b'*' | b'/' | b'%' | b'(' | b')' | b' ' => {
                if self.fresh {
                    self.input.clear();
                    if b"+-*/%".contains(&byte) {
                        if let Some(value) = self.result {
                            let mut digits = [0; 21];
                            self.input.insert(number(value, &mut digits));
                        }
                    }
                    self.fresh = false;
                }
                if !self.input.insert(&[byte]) {
                    self.error = Some("Maximo de 64 caracteres.");
                }
            }
            _ => {}
        }
    }
    pub fn edit(&mut self, key: Edit) {
        self.fresh = false;
        self.input.edit(key);
    }
    pub fn click(&mut self, x: usize, y: usize) {
        for (i, &key) in KEYS.iter().enumerate() {
            if controls::contains(key_rect(i), x, y) {
                self.key(match key {
                    b'C' => 27,
                    b'B' => 8,
                    _ => key,
                });
                return;
            }
        }
        for i in 0..self.len {
            if controls::contains(Rect::new(428, 154 + i * 66, 308, 60), x, y) {
                if let Some(row) = self.history[i] {
                    self.input = row.expression;
                    self.result = Some(row.value);
                    self.fresh = false;
                    self.error = None;
                }
                return;
            }
        }
    }
    #[inline(never)]
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        controls::text(pixels, theme, 56, 106, b"Calculos com inteiros", false);
        canvas::rect(
            pixels,
            FIELD.x,
            FIELD.y,
            FIELD.width,
            FIELD.height,
            Paint::Solid(p.menu),
        );
        let left = self.input.cursor.saturating_sub(37);
        let end = (left + 38).min(self.input.len);
        canvas::label(
            pixels,
            68,
            142,
            &self.input.value()[left..end],
            MONO,
            p.ink,
            Paint::Solid(p.menu),
        );
        canvas::rect(
            pixels,
            68 + (self.input.cursor - left) * 8,
            142,
            crate::accessibility::caret_width(theme),
            14,
            Paint::Solid(p.accent),
        );
        controls::text(pixels, theme, 56, 184, b"Resultado", true);
        if let Some(value) = self.result {
            let mut digits = [0; 21];
            canvas::label(
                pixels,
                56,
                208,
                number(value, &mut digits),
                MONO,
                p.ink,
                Paint::Solid(p.paper),
            );
        }
        for (i, &key) in KEYS.iter().enumerate() {
            controls::button(
                pixels,
                theme,
                key_rect(i),
                match key {
                    b'C' => b"AC",
                    b'B' => b"Apagar",
                    _ => &KEYS[i..i + 1],
                },
                key == b'=',
            );
        }
        controls::text(pixels, theme, 428, 128, b"Historico da sessao", false);
        for (i, row) in self.history.iter().take(self.len).enumerate() {
            if let Some(row) = row {
                controls::button(
                    pixels,
                    theme,
                    Rect::new(428, 154 + i * 66, 308, 60),
                    b"",
                    false,
                );
                let n = row.expression.len.min(35);
                canvas::label(
                    pixels,
                    440,
                    162 + i * 66,
                    &row.expression.value()[..n],
                    MONO,
                    p.ink,
                    Paint::Solid(p.menu),
                );
                let mut digits = [0; 21];
                canvas::label(
                    pixels,
                    440,
                    184 + i * 66,
                    number(row.value, &mut digits),
                    MONO,
                    p.ink,
                    Paint::Solid(p.menu),
                );
            }
        }
        controls::text(
            pixels,
            theme,
            428,
            434,
            b"Clica num calculo para o reutilizar.",
            true,
        );
        if let Some(error) = self.error {
            controls::text(pixels, theme, 56, 480, error.as_bytes(), true);
        }
    }
}
