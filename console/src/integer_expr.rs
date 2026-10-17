//! Checked unsigned64 programmer expressions. Depth8, length64, no allocation.
pub fn evaluate(bytes: &[u8]) -> Result<u64, &'static str> {
    if bytes.is_empty() || bytes.len() > 64 {
        return Err("Expressao de 1 a 64 caracteres.");
    }
    let mut p = Parser { bytes, at: 0 };
    let value = p.expr(0, 0)?;
    p.space();
    if p.at == bytes.len() {
        Ok(value)
    } else {
        Err("Sintaxe invalida.")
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
    fn atom(&mut self, depth: usize) -> Result<u64, &'static str> {
        self.space();
        if depth > 8 {
            return Err("Maximo de 8 niveis.");
        }
        if self.bytes.get(self.at) == Some(&b'~') {
            self.at += 1;
            return Ok(!self.atom(depth + 1)?);
        }
        if self.bytes.get(self.at) == Some(&b'(') {
            self.at += 1;
            let n = self.expr(0, depth + 1)?;
            self.space();
            if self.bytes.get(self.at) != Some(&b')') {
                return Err("Falta fechar parenteses.");
            }
            self.at += 1;
            return Ok(n);
        }
        let mut radix = 10;
        if self.bytes.get(self.at) == Some(&b'0') {
            match self.bytes.get(self.at + 1) {
                Some(b'x' | b'X') => {
                    radix = 16;
                    self.at += 2;
                }
                Some(b'b' | b'B') => {
                    radix = 2;
                    self.at += 2;
                }
                _ => {}
            }
        }
        let start = self.at;
        let mut n = 0u64;
        while let Some(&b) = self.bytes.get(self.at) {
            let Some(d) = (b as char).to_digit(radix) else {
                break;
            };
            n = n
                .checked_mul(radix as u64)
                .and_then(|v| v.checked_add(d as u64))
                .ok_or("Numero fora de u64.")?;
            self.at += 1;
        }
        if self.at == start {
            Err("Numero esperado.")
        } else {
            Ok(n)
        }
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<u64, &'static str> {
        if depth > 8 {
            return Err("Maximo de 8 niveis.");
        }
        let mut left = self.atom(depth)?;
        loop {
            self.space();
            let op = self.bytes.get(self.at).copied().unwrap_or(0);
            let rank = match op {
                b'|' => 1,
                b'^' => 2,
                b'&' => 3,
                b'<' | b'>' => 4,
                b'+' | b'-' => 5,
                b'*' | b'/' | b'%' => 6,
                _ => 0,
            };
            if rank == 0 || rank < min {
                break;
            }
            self.at += 1;
            if op == b'<' || op == b'>' {
                if self.bytes.get(self.at) != Some(&op) {
                    return Err("Usa << ou >>.");
                }
                self.at += 1;
            }
            let right = self.expr(rank + 1, depth + 1)?;
            left = match op {
                b'|' => Some(left | right),
                b'^' => Some(left ^ right),
                b'&' => Some(left & right),
                b'+' => left.checked_add(right),
                b'-' => left.checked_sub(right),
                b'*' => left.checked_mul(right),
                b'/' => left.checked_div(right),
                b'%' => left.checked_rem(right),
                b'<' if right < 64 && left <= (u64::MAX >> right) => Some(left << right),
                b'>' if right < 64 => Some(left >> right),
                _ => None,
            }
            .ok_or("Overflow, deslocamento invalido ou divisao por zero.")?;
        }
        Ok(left)
    }
}
pub fn format(mut n: u64, radix: u64, out: &mut [u8; 64]) -> &[u8] {
    let mut at = 64;
    loop {
        at -= 1;
        out[at] = b"0123456789ABCDEF"[(n % radix) as usize];
        n /= radix;
        if n == 0 {
            break;
        }
    }
    &out[at..]
}
