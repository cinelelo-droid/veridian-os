//! Strict, versioned RGB/Dock interchange. No live mutations during parsing.
use crate::{
    buffer::Buffer,
    desktop_style::{self, Style},
};
fn put(out: &mut Buffer<1024>, b: &[u8]) -> Result<(), &'static str> {
    if out.insert(b) {
        Ok(())
    } else {
        Err("Configuracao acima de 1024 bytes.")
    }
}
pub fn export(s: Style, out: &mut Buffer<1024>) -> Result<(), &'static str> {
    s.validate()?;
    out.clear();
    put(out, b"VERIDIAN-STYLE 1\nwall ")?;
    put(out, &[b'0' + s.wallpaper])?;
    for c in s.wall_colours {
        put(out, b" ")?;
        put(out, &desktop_style::hex_text(c))?;
    }
    put(out, b"\ntheme ")?;
    put(out, &[b'0' + u8::from(s.custom_theme)])?;
    for c in s.colours {
        put(out, b" ")?;
        put(out, &desktop_style::hex_text(c))?;
    }
    put(out, b"\ndock ")?;
    for (i, id) in s.dock.order.iter().enumerate() {
        if i > 0 {
            put(out, b" ")?;
        }
        put(out, &[b"0123456789ABCDEF"[*id as usize]])?;
    }
    put(out, b"\nvisible ")?;
    for i in 0..7 {
        put(out, &[b'0' + u8::from(s.dock.visible & (1 << i) != 0)])?;
    }
    put(out, b"\n")
}
#[inline(never)]
pub fn parse(bytes: &[u8]) -> Result<Style, &'static str> {
    if bytes.len() > 1024 || bytes.iter().any(|b| *b != b'\n' && !(32..=126).contains(b)) {
        return Err("Configuracao: ASCII com LF, ate 1024 bytes.");
    }
    let mut lines = bytes.split(|b| *b == b'\n');
    if lines.next() != Some(b"VERIDIAN-STYLE 1" as &[u8]) {
        return Err("Formato de personalizacao ou versao desconhecido.");
    }
    let mut s = Style::new();
    for (key, wall) in [(b"wall " as &[u8], true), (b"theme ", false)] {
        let line = lines
            .next()
            .and_then(|b| b.strip_prefix(key))
            .ok_or("Falta campo de cores.")?;
        let mut fields = line.split(|b| *b == b' ');
        let code = fields
            .next()
            .filter(|b| b.len() == 1)
            .ok_or("Codigo visual invalido.")?[0];
        if wall {
            if !(b'0'..=b'6').contains(&code) {
                return Err("Fundo desconhecido.");
            }
            s.wallpaper = code - b'0';
        } else {
            if !matches!(code, b'0' | b'1') {
                return Err("Estado de tema invalido.");
            }
            s.custom_theme = code == b'1';
        }
        for i in 0..4 {
            let c = desktop_style::hex(fields.next().ok_or("Faltam cores.")?)?;
            if wall {
                s.wall_colours[i] = c;
            } else {
                s.colours[i] = c;
            }
        }
        if fields.next().is_some() {
            return Err("Campos de cores extra.");
        }
    }
    let mut ids = lines
        .next()
        .and_then(|b| b.strip_prefix(b"dock "))
        .ok_or("Falta o Dock.")?
        .split(|b| *b == b' ');
    for id in &mut s.dock.order {
        let value = ids
            .next()
            .filter(|b| b.len() == 1)
            .ok_or("Dock incompleto.")?[0];
        *id = match value {
            b'0'..=b'9' => value - b'0',
            b'A'..=b'F' => value - b'A' + 10,
            _ => return Err("Identidade do Dock invalida."),
        };
    }
    if ids.next().is_some() {
        return Err("Entradas de Dock extra.");
    }
    let visible = lines
        .next()
        .and_then(|b| b.strip_prefix(b"visible "))
        .ok_or("Falta a visibilidade.")?;
    if visible.len() != 7 || visible.iter().any(|b| !matches!(b, b'0' | b'1')) {
        return Err("Visibilidade invalida.");
    }
    s.dock.visible = 0;
    for (i, b) in visible.iter().enumerate() {
        if *b == b'1' {
            s.dock.visible |= 1 << i;
        }
    }
    if lines.next().is_some_and(|b| !b.is_empty()) || lines.next().is_some() {
        return Err("Conteudo extra depois da configuracao.");
    }
    s.validate()?;
    Ok(s)
}
