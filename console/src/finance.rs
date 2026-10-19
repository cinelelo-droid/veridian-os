//! Checked integer-cent arithmetic; half-up rounding is explicit and reproducible.
use crate::buffer::Buffer;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Tax,
    Untax,
    Discount,
    Margin,
    Split,
}
impl Mode {
    pub fn next(self) -> Self {
        match self {
            Self::Tax => Self::Untax,
            Self::Untax => Self::Discount,
            Self::Discount => Self::Margin,
            Self::Margin => Self::Split,
            Self::Split => Self::Tax,
        }
    }
    pub fn name(self) -> &'static [u8] {
        match self {
            Self::Tax => b"Acrescentar IVA",
            Self::Untax => b"Retirar IVA",
            Self::Discount => b"Desconto",
            Self::Margin => b"Margem sobre venda",
            Self::Split => b"Dividir em partes",
        }
    }
}
pub struct Finance {
    pub amount: Buffer<32>,
    pub rate: Buffer<32>,
    pub mode: Mode,
    pub output: Buffer<512>,
    pub ready: bool,
    pub focus: bool,
}
impl Finance {
    pub const fn new() -> Self {
        Self {
            amount: Buffer::new(),
            rate: Buffer::new(),
            mode: Mode::Tax,
            output: Buffer::new(),
            ready: false,
            focus: false,
        }
    }
    pub fn invalidate(&mut self) {
        self.ready = false;
        self.output.clear();
    }
    #[inline(never)]
    pub fn calculate(&mut self) -> Result<(), &'static str> {
        self.invalidate();
        let amount = decimal(self.amount.value())?;
        let parameter = if self.mode == Mode::Split {
            integer(self.rate.value())?
        } else {
            decimal(self.rate.value())?
        };
        let result = calculate(self.mode, amount, parameter)?;
        // The bounded report is shorter than 512 bytes even for u64::MAX.
        append(&mut self.output, self.mode.name());
        append(&mut self.output, b"\nMontante: ");
        money(&mut self.output, amount);
        if self.mode == Mode::Split {
            append(&mut self.output, b"\nPartes: ");
            number(&mut self.output, parameter);
            append(&mut self.output, b"\nBase por parte: ");
            money(&mut self.output, result);
            append(&mut self.output, b"\nPartes com mais 0.01: ");
            number(&mut self.output, amount % parameter);
            append(
                &mut self.output,
                b"\nO total das partes e exatamente o montante.",
            );
        } else {
            append(&mut self.output, b"\nTaxa (%): ");
            money(&mut self.output, parameter);
            append(&mut self.output, b"\nResultado: ");
            money(&mut self.output, result);
            append(&mut self.output, b"\nDiferenca: ");
            money(&mut self.output, result.abs_diff(amount));
            append(
                &mut self.output,
                b"\nArredondamento: meio centimo para cima.",
            );
        }
        self.ready = true;
        Ok(())
    }
}
pub fn decimal(bytes: &[u8]) -> Result<u64, &'static str> {
    let mut parts = bytes.split(|&b| b == b'.');
    let whole = parts.next().unwrap_or(b"");
    let fraction = parts.next();
    if parts.next().is_some() || whole.is_empty() {
        return Err("Numero decimal invalido; usa ponto e ate duas casas.");
    }
    let w = integer(whole)?;
    let f = match fraction {
        None => 0,
        Some(b) if b.len() == 1 => integer(b)? * 10,
        Some(b) if b.len() == 2 => integer(b)?,
        _ => return Err("Usa uma ou duas casas depois do ponto."),
    };
    w.checked_mul(100)
        .and_then(|n| n.checked_add(f))
        .ok_or("Montante excede o limite de 64 bits.")
}
pub fn integer(bytes: &[u8]) -> Result<u64, &'static str> {
    if bytes.is_empty() {
        return Err("Preenche os dois campos.");
    }
    bytes.iter().try_fold(0u64, |v, &b| {
        if b.is_ascii_digit() {
            v.checked_mul(10)
                .and_then(|n| n.checked_add(u64::from(b - b'0')))
                .ok_or("Numero demasiado grande.")
        } else {
            Err("Apenas digitos decimais; sem sinal ou separador de milhares.")
        }
    })
}
pub fn calculate(mode: Mode, cents: u64, parameter: u64) -> Result<u64, &'static str> {
    if matches!(mode, Mode::Tax | Mode::Untax) && parameter > 1_000_000 {
        return Err("IVA: de 0 a 10000%, com duas casas no maximo.");
    }
    let c = u128::from(cents);
    let p = u128::from(parameter);
    let (n, d) = match mode {
        Mode::Tax => (c * (10000 + p), 10000),
        Mode::Untax => (c * 10000, 10000 + p),
        Mode::Discount if parameter <= 10000 => (c * (10000 - p), 10000),
        Mode::Margin if parameter < 10000 => (c * 10000, 10000 - p),
        Mode::Split if (1..=999).contains(&parameter) => return Ok(cents / parameter),
        Mode::Split => return Err("Numero de partes: 1 a 999, sem casas decimais."),
        _ => return Err("Desconto: 0 a 100%; margem: 0 a menos de 100%."),
    };
    // The rate bound keeps all intermediate products strictly inside u128.
    u64::try_from((n + d / 2) / d).map_err(|_| "Resultado excede o limite de 64 bits.")
}
pub fn append<const N: usize>(b: &mut Buffer<N>, v: &[u8]) {
    let _ = b.insert(v);
}
pub fn number<const N: usize>(b: &mut Buffer<N>, value: u64) {
    let mut digits = [0; 20];
    append(b, crate::files::number(value, &mut digits));
}
pub fn money<const N: usize>(b: &mut Buffer<N>, value: u64) {
    number(b, value / 100);
    append(
        b,
        &[
            b'.',
            b'0' + ((value % 100) / 10) as u8,
            b'0' + (value % 10) as u8,
        ],
    );
}
