//! Lossless JSON/quoted CSV and readable Markdown from bounded parsed tables.
use crate::{
    csv_table::Table,
    report_text::{self as text, Output},
};
pub const FORMATS: [&[u8]; 3] = [
    b"Markdown (primeira linha e cabecalho)",
    b"JSON (matriz de textos)",
    b"CSV normalizado (virgulas e aspas)",
];
pub fn build(
    table: &Table,
    format: usize,
    transpose: bool,
    out: &mut Output,
) -> Result<(), &'static str> {
    if format >= FORMATS.len() {
        return Err("Formato de relatorio invalido.");
    }
    let (rows, cols) = if transpose {
        (table.cols, table.rows)
    } else {
        (table.rows, table.cols)
    };
    if format == 1 {
        text::push(out, b"[\n")?;
    }
    for r in 0..rows {
        text::push(
            out,
            match format {
                0 => b"| ",
                1 => b"  [",
                _ => b"",
            },
        )?;
        for c in 0..cols {
            if c > 0 {
                text::push(
                    out,
                    match format {
                        0 => b" | ",
                        1 => b", ",
                        _ => b",",
                    },
                )?;
            }
            let b = if transpose {
                table.cell(c, r)
            } else {
                table.cell(r, c)
            };
            let quote = format == 1
                || format == 2 && b.iter().any(|b| matches!(b, b',' | b'\r' | b'\n' | b'"'));
            if quote {
                text::push(out, b"\"")?;
            }
            for &b in b {
                let escaped = match (format, b) {
                    (0, b'|') => b"\\|" as &[u8],
                    (0, b'\\') => b"\\\\",
                    (0, b'\n' | b'\r') => b"<br>",
                    (1, b'"') => b"\\\"",
                    (1, b'\\') => b"\\\\",
                    (1, b'\n') => b"\\n",
                    (1, b'\r') => b"\\r",
                    (1, b'\t') => b"\\t",
                    (2, b'"') if quote => b"\"\"",
                    _ => {
                        text::push(out, &[b])?;
                        continue;
                    }
                };
                text::push(out, escaped)?;
            }
            if quote {
                text::push(out, b"\"")?;
            }
        }
        text::push(
            out,
            match format {
                0 => b" |\n",
                1 => {
                    if r + 1 < rows {
                        b"],\n"
                    } else {
                        b"]\n"
                    }
                }
                _ => b"\n",
            },
        )?;
        if format == 0 && r == 0 {
            text::push(out, b"|")?;
            for _ in 0..cols {
                text::push(out, b" --- |")?;
            }
            text::push(out, b"\n")?;
        }
    }
    if format == 1 {
        text::push(out, b"]\n")?;
    }
    Ok(())
}
