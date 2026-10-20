//! Signed integer bar data from the existing strict CSV parser. No devices or I/O.
use crate::{
    csv_table::Table,
    report_text::{self as text, Output},
};
pub struct Chart {
    pub values: [i64; 16],
    labels: [(u16, u16); 16],
    pub len: usize,
    pub scale: u64,
}
impl Chart {
    pub const fn new() -> Self {
        Self {
            values: [0; 16],
            labels: [(0, 0); 16],
            len: 0,
            scale: 0,
        }
    }
    pub fn label<'a>(&self, i: usize, out: &'a Output) -> &'a [u8] {
        let (start, len) = self.labels[i];
        &out.bytes[start as usize..start as usize + len as usize]
    }
    pub fn width(&self, i: usize) -> usize {
        if self.scale == 0 {
            0
        } else {
            (u128::from(self.values[i].unsigned_abs()) * 128 / u128::from(self.scale)) as usize
        }
    }
    pub fn build(
        &mut self,
        table: &Table,
        header: bool,
        out: &mut Output,
    ) -> Result<(), &'static str> {
        self.len = 0;
        self.scale = 0;
        if table.cols != 2 || table.rows <= usize::from(header) {
            return Err("Grafico: duas colunas, nome e inteiro, com dados.");
        }
        for r in usize::from(header)..table.rows {
            let b = table.cell(r, 1);
            let s = core::str::from_utf8(b)
                .map_err(|_| "Valor inteiro invalido.")?
                .trim();
            let value = s
                .parse::<i64>()
                .map_err(|_| "Grafico: valor inteiro de 64 bits invalido.")?;
            let name = table.cell(r, 0);
            if name.is_empty() {
                return Err("Grafico: cada valor precisa de um nome.");
            }
            let start = out.len;
            for &b in name {
                text::push(
                    out,
                    &[if matches!(b, b'\n' | b'\r' | b'\t') {
                        b' '
                    } else {
                        b
                    }],
                )?;
            }
            self.labels[self.len] = (start as u16, (out.len - start) as u16);
            text::push(out, b": ")?;
            text::number(out, value)?;
            text::push(out, b"\n")?;
            self.values[self.len] = value;
            self.scale = self.scale.max(value.unsigned_abs());
            self.len += 1;
        }
        let values = &self.values[..self.len];
        text::push(out, b"Minimo: ")?;
        text::number(out, *values.iter().min().unwrap())?;
        text::push(out, b"\nMaximo: ")?;
        text::number(out, *values.iter().max().unwrap())?;
        text::push(out, b"\nSoma: ")?;
        if let Some(sum) = values.iter().try_fold(0i64, |a, &b| a.checked_add(b)) {
            text::number(out, sum)?;
        } else {
            text::push(out, b"#LIMITE")?;
        }
        text::push(out, b"\n")
    }
}
