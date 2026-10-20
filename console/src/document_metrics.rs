//! Exact bounded ASCII statistics and eight most frequent words, without a dictionary cap.
use crate::report_text::{self as text, Output};
fn words(b: &[u8]) -> impl Iterator<Item = &[u8]> {
    b.split(|b| !b.is_ascii_alphanumeric())
        .filter(|b| !b.is_empty())
}
pub fn build(source: &[u8], out: &mut Output) -> Result<(), &'static str> {
    let count = words(source).count();
    text::metric(out, b"Bytes ASCII: ", source.len())?;
    text::metric(out, b"Palavras: ", count)?;
    text::metric(
        out,
        b"Linhas: ",
        if source.is_empty() {
            0
        } else {
            source.split(|&b| b == b'\n').count()
        },
    )?;
    text::metric(
        out,
        b"Linha maior (bytes): ",
        source
            .split(|&b| b == b'\n')
            .map(|b| b.len())
            .max()
            .unwrap_or(0),
    )?;
    text::metric(
        out,
        b"Leitura (min, 200 palavras/min): ",
        count.div_ceil(200),
    )?;
    let mut top: [(&[u8], usize); 8] = [(&[], 0); 8];
    let mut unique = 0;
    for (i, word) in words(source).enumerate() {
        if words(source)
            .take(i)
            .any(|old| old.eq_ignore_ascii_case(word))
        {
            continue;
        }
        unique += 1;
        let n = words(source)
            .filter(|w| w.eq_ignore_ascii_case(word))
            .count();
        if let Some(at) = top.iter().position(|(_, old)| n > *old) {
            for j in (at + 1..8).rev() {
                top[j] = top[j - 1];
            }
            top[at] = (word, n);
        }
    }
    text::metric(out, b"Palavras distintas (sem distinguir caixa): ", unique)?;
    text::push(
        out,
        b"Frequencias (oito maiores; empate por primeira ocorrencia):\n",
    )?;
    for (word, n) in top {
        if n > 0 {
            text::push(out, &word[..word.len().min(48)])?;
            if word.len() > 48 {
                text::push(out, b"...")?;
            }
            text::push(out, b": ")?;
            text::number(out, n as i64)?;
            text::push(out, b"\n")?;
        }
    }
    Ok(())
}
