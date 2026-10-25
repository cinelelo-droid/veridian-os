//! Strict versioned placement interchange. Application contents are never serialized.
use crate::{
    actions::App,
    buffer::Buffer,
    session::{APPS, State},
    view_arrangement::Map,
};
fn digit(b: &[u8]) -> Result<u8, &'static str> {
    if b.len() != 1 || !b[0].is_ascii_digit() {
        return Err("Layout: esperava um digito decimal.");
    }
    Ok(b[0] - b'0')
}
pub fn parse(bytes: &[u8]) -> Result<Map, &'static str> {
    if bytes.len() > 512 || bytes.iter().any(|c| *c != b'\n' && !(32..=126).contains(c)) {
        return Err("Layout: texto ASCII ate 512 bytes.");
    }
    let mut lines = bytes.split(|c| *c == b'\n');
    if lines.next() != Some(b"VERIDIAN-LAYOUT 1".as_slice()) {
        return Err("Layout: versao desconhecida.");
    }
    let space = digit(
        lines
            .next()
            .and_then(|l| l.strip_prefix(b"space="))
            .ok_or("Layout: falta space.")?,
    )?;
    let visible = digit(
        lines
            .next()
            .and_then(|l| l.strip_prefix(b"visible="))
            .ok_or("Layout: falta visible.")?,
    )?;
    if !(1..=4).contains(&space) || visible > 7 {
        return Err("Layout: espaco ou vista fora do limite.");
    }
    let mut m = Map {
        space: space - 1,
        homes: [0; 7],
        states: [State::Closed; 7],
        expanded: 0,
        visible: visible.checked_sub(1).map(|i| APPS[i as usize]),
    };
    let mut seen = 0u8;
    for _ in 0..7 {
        let line = lines
            .next()
            .and_then(|l| l.strip_prefix(b"view="))
            .ok_or("Layout: falta view.")?;
        let mut fields = line.split(|c| *c == b',');
        let mut v = [0u8; 4];
        for d in &mut v {
            *d = digit(fields.next().ok_or("Layout: campos em falta.")?)?;
        }
        if fields.next().is_some()
            || !(1..=7).contains(&v[0])
            || !(1..=4).contains(&v[1])
            || v[2] > 2
            || v[3] > 1
        {
            return Err("Layout: linha de vista invalida.");
        }
        let i = (v[0] - 1) as usize;
        let bit = 1 << i;
        if seen & bit != 0 {
            return Err("Layout: vista repetida.");
        }
        seen |= bit;
        m.homes[i] = v[1] - 1;
        m.states[i] = match v[2] {
            0 => State::Closed,
            1 => State::Open,
            _ => State::Minimized,
        };
        if v[3] == 1 {
            m.expanded |= bit;
        }
    }
    if !matches!(lines.next(), None | Some(b"")) || lines.next().is_some() {
        return Err("Layout: dados adicionais recusados.");
    }
    m.validate()?;
    Ok(m)
}
fn ordinal(app: Option<App>) -> u8 {
    app.map_or(0, |a| APPS.iter().position(|b| *b == a).unwrap() as u8 + 1)
}
pub fn write(map: &Map, out: &mut Buffer<1024>) -> Result<(), &'static str> {
    map.validate()?;
    out.clear();
    out.insert(b"VERIDIAN-LAYOUT 1\nspace=");
    out.insert(&[b'1' + map.space]);
    out.insert(b"\nvisible=");
    out.insert(&[b'0' + ordinal(map.visible)]);
    out.insert(b"\n");
    for i in 0..7 {
        out.insert(b"view=");
        out.insert(&[
            b'1' + i as u8,
            b',',
            b'1' + map.homes[i],
            b',',
            b'0' + match map.states[i] {
                State::Closed => 0,
                State::Open => 1,
                State::Minimized => 2,
            },
            b',',
            b'0' + u8::from(map.expanded & (1 << i) != 0),
            b'\n',
        ]);
    }
    Ok(())
}
