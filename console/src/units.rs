//! Exact six-decimal linear unit conversion with checked integer arithmetic.
struct Unit {
    name: &'static [u8],
    dimension: u8,
    numerator: i64,
    denominator: i64,
}
const UNITS: &[Unit] = &[
    Unit {
        name: b"m",
        dimension: 0,
        numerator: 1,
        denominator: 1,
    },
    Unit {
        name: b"km",
        dimension: 0,
        numerator: 1000,
        denominator: 1,
    },
    Unit {
        name: b"cm",
        dimension: 0,
        numerator: 1,
        denominator: 100,
    },
    Unit {
        name: b"mm",
        dimension: 0,
        numerator: 1,
        denominator: 1000,
    },
    Unit {
        name: b"in",
        dimension: 0,
        numerator: 127,
        denominator: 5000,
    },
    Unit {
        name: b"ft",
        dimension: 0,
        numerator: 381,
        denominator: 1250,
    },
    Unit {
        name: b"ms",
        dimension: 1,
        numerator: 1,
        denominator: 1000,
    },
    Unit {
        name: b"s",
        dimension: 1,
        numerator: 1,
        denominator: 1,
    },
    Unit {
        name: b"min",
        dimension: 1,
        numerator: 60,
        denominator: 1,
    },
    Unit {
        name: b"h",
        dimension: 1,
        numerator: 3600,
        denominator: 1,
    },
    Unit {
        name: b"B",
        dimension: 2,
        numerator: 1,
        denominator: 1,
    },
    Unit {
        name: b"KiB",
        dimension: 2,
        numerator: 1024,
        denominator: 1,
    },
    Unit {
        name: b"MiB",
        dimension: 2,
        numerator: 1048576,
        denominator: 1,
    },
    Unit {
        name: b"GiB",
        dimension: 2,
        numerator: 1073741824,
        denominator: 1,
    },
];
pub fn decimal(s: &[u8]) -> Option<i64> {
    let (negative, s) = if let Some(s) = s.strip_prefix(b"-") {
        (true, s)
    } else {
        (false, s)
    };
    let mut n = 0u64;
    let (mut fraction, mut digits, mut any) = (false, 0, false);
    for &b in s {
        if b == b'.' && !fraction {
            fraction = true;
            continue;
        }
        if !b.is_ascii_digit() {
            return None;
        }
        any = true;
        if fraction {
            digits += 1;
            if digits > 6 {
                return None;
            }
        }
        n = n.checked_mul(10)?.checked_add((b - b'0') as u64)?;
    }
    if !any {
        return None;
    }
    for _ in digits..6 {
        n = n.checked_mul(10)?;
    }
    if negative && n == 1u64 << 63 {
        Some(i64::MIN)
    } else {
        let n = i64::try_from(n).ok()?;
        if negative { n.checked_neg() } else { Some(n) }
    }
}
fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let n = a % b;
        a = b;
        b = n;
    }
    a
}
pub fn convert(input: &[u8]) -> Result<i64, &'static str> {
    let mut terms = input.split(|&b| b == b' ').filter(|s| !s.is_empty());
    let value = decimal(terms.next().ok_or("Usa: 12.5 km m")?)
        .ok_or("Numero invalido; ate 6 casas decimais.")?;
    let from = terms.next().ok_or("Falta a unidade de origem.")?;
    let to = terms.next().ok_or("Falta a unidade de destino.")?;
    if terms.next().is_some() {
        return Err("Usa apenas valor, origem e destino.");
    }
    let find = |name: &[u8]| {
        UNITS
            .iter()
            .find(|u| u.name == name)
            .ok_or("Unidade desconhecida (sensivel a maiusculas).")
    };
    let (a, b) = (find(from)?, find(to)?);
    if a.dimension != b.dimension {
        return Err("Unidades de grandezas diferentes.");
    }
    let mut numerator = a.numerator * b.denominator;
    let mut denominator = a.denominator * b.numerator;
    let g = gcd(numerator as u64, denominator as u64) as i64;
    numerator /= g;
    denominator /= g;
    let g = gcd(value.unsigned_abs(), denominator as u64) as i64;
    let result = (value / g)
        .checked_mul(numerator)
        .ok_or("Valor fora do limite.")?;
    denominator /= g;
    if result % denominator != 0 {
        return Err("Resultado exige mais de 6 casas; sem arredondamento.");
    }
    Ok(result / denominator)
}
pub fn format(value: i64, out: &mut crate::buffer::Buffer<64>) {
    out.clear();
    let mut digits = [0; 21];
    if value < 0 {
        out.insert(b"-");
    }
    let n = value.unsigned_abs();
    // Quotient always fits i64 even when the scaled value is MIN.
    out.insert(crate::calculator::number(
        (n / 1_000_000) as i64,
        &mut digits,
    ));
    let fraction = n % 1_000_000;
    if fraction == 0 {
        return;
    }
    let mut f = [b'0'; 6];
    let mut v = fraction;
    for b in f.iter_mut().rev() {
        *b = b'0' + (v % 10) as u8;
        v /= 10;
    }
    let len = f.iter().rposition(|&b| b != b'0').unwrap() + 1;
    out.insert(b".");
    out.insert(&f[..len]);
}
