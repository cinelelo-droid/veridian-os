//! Theme-based, clipped presentation. No mutation, IPC or device access.
use crate::{
    buffer::Buffer,
    canvas::{Paint, Pixels},
    controls,
    essentials::{ACTIONS, AUX, VALUE},
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
fn label(
    p: &mut dyn Pixels,
    t: &Theme,
    x: usize,
    y: usize,
    b: &[u8],
    width: usize,
    selected: bool,
) {
    controls::name_label(
        p,
        x,
        y,
        b,
        width,
        if selected {
            t.palette.paper
        } else {
            t.palette.ink
        },
        Paint::Solid(if selected {
            t.palette.accent
        } else {
            t.palette.paper
        }),
    );
}
fn text(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8]) {
    label(p, t, x, y, b, 672usize.saturating_sub(x), false);
}
fn buttons(p: &mut dyn Pixels, t: &Theme, names: [&[u8]; 4]) {
    for (i, b) in names.iter().enumerate() {
        if !b.is_empty() {
            controls::button(p, t, ACTIONS[i], b, false);
        }
    }
}
fn slot(p: &mut dyn Pixels, t: &Theme, i: usize, name: &[u8], selected: bool) {
    let r = crate::essentials::slot(i);
    controls::button(p, t, r, b"", selected);
    item(p, t, r.x + 6, r.y + 6, name, r.width - 12, selected);
}
fn item(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], width: usize, selected: bool) {
    controls::name_label(
        p,
        x,
        y,
        b,
        width,
        if selected {
            t.palette.paper
        } else {
            t.palette.ink
        },
        Paint::Solid(if selected {
            t.palette.accent
        } else {
            t.palette.menu
        }),
    );
}
fn preview(p: &mut dyn Pixels, t: &Theme, b: &[u8], x: usize, y: usize, width: usize, rows: usize) {
    for (i, line) in b.split(|&b| b == b'\n').take(rows).enumerate() {
        label(p, t, x, y + i * 22, line, width, false);
    }
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.essentials;
    match tool {
        Tool::Agenda => {
            let a = &s.agenda;
            crate::input_field::paint(p, t, FIELD, &a.input, !a.focus);
            crate::input_field::paint(p, t, VALUE, &a.title, a.focus);
            for (i, name) in [b"Se", b"Te", b"Qa", b"Qi", b"Sx", b"Sa", b"Do"]
                .iter()
                .enumerate()
            {
                text(p, t, 132 + i * 40, 248, *name);
            }
            text(p, t, 426, 248, b"Agenda / setas");
            controls::button(p, t, crate::essentials::EDIT_EVENT, b"Editar", false);
            let first = crate::calendar::Date { day: 1, ..a.date }.weekday();
            let count = usize::from(crate::calendar::days(a.date.year, a.date.month));
            for i in 0..42 {
                if i >= first && i < first + count {
                    let n = i - first + 1;
                    let r = crate::essentials::day(i);
                    let selected = n == usize::from(a.date.day);
                    controls::button(p, t, r, b"", selected);
                    let mut b = Buffer::<4>::new();
                    crate::finance::number(&mut b, n as u64);
                    // Dots denote at least one appointment, including completed entries.
                    if a.entries[..a.len].iter().any(|e| {
                        e.date.year == a.date.year
                            && e.date.month == a.date.month
                            && usize::from(e.date.day) == n
                    }) {
                        b.insert(b".");
                    }
                    item(p, t, r.x + 4, r.y + 2, b.value(), 32, selected);
                }
            }
            let top = (a.selected / 6) * 6;
            for i in 0..6 {
                let at = top + i;
                if at >= a.len {
                    break;
                }
                let e = &a.entries[at];
                let r = crate::essentials::appointment(i);
                let selected = at == a.selected;
                controls::button(p, t, r, b"", selected);
                // All sixteen appointments remain reachable, even outside this month.
                let mut b = Buffer::<80>::new();
                b.insert(&e.date.write());
                b.insert(if e.done { b" [x] " } else { b" [ ] " });
                b.insert(e.title.value());
                item(p, t, r.x + 4, r.y + 2, b.value(), 238, selected);
            }
            buttons(
                p,
                t,
                [
                    b"Mes anterior",
                    b"Mes seguinte",
                    b"Concluir evento",
                    b"Apagar evento",
                ],
            );
            controls::button(p, t, AUX, b"Copiar agenda", false);
            controls::button(p, t, SECOND, b"Importar nota", false);
            controls::button(
                p,
                t,
                RUN,
                if a.editing.is_some() {
                    b"Guardar"
                } else {
                    b"Adicionar"
                },
                false,
            );
        }
        Tool::Snippets => {
            let s = &s.snippets;
            crate::input_field::paint(p, t, FIELD, &s.name, true);
            for i in 0..5 {
                let at = (s.selected / 5) * 5 + i;
                if at >= s.len {
                    break;
                }
                slot(p, t, i, s.entries[at].name.value(), at == s.selected);
            }
            text(p, t, 394, 208, b"Conteudo do trecho");
            if let Ok(b) = s.text() {
                preview(p, t, b, 394, 238, 278, 7);
            } else {
                text(p, t, 394, 238, b"Seleciona texto nas Notas.");
            }
            buttons(
                p,
                t,
                [b"Capturar nota", b"Renomear", b"Atualizar", b"Apagar"],
            );
            controls::button(p, t, SECOND, b"Copiar trecho", false);
            controls::button(p, t, RUN, b"Inserir", false);
        }
        Tool::Codec => {
            let c = &s.codec;
            text(p, t, 128, 174, c.format.name());
            text(
                p,
                t,
                332,
                174,
                if c.decode {
                    b"Descodificar"
                } else {
                    b"Codificar"
                },
            );
            if let Some(e) = c.error {
                text(p, t, 128, 210, b"Erro no byte:");
                controls::number(p, t, 248, 210, e.offset as u64);
                text(p, t, 128, 242, e.message.as_bytes());
            } else if !c.ready {
                text(
                    p,
                    t,
                    128,
                    216,
                    b"A origem e uma captura imutavel da nota atual.",
                );
                text(
                    p,
                    t,
                    128,
                    248,
                    b"Escolhe formato e direcao; Enter prepara o resultado.",
                );
            } else if c.textual() {
                for (i, line) in c
                    .output
                    .value()
                    .split(|&b| b == b'\n')
                    .skip(c.top)
                    .take(7)
                    .enumerate()
                {
                    text(p, t, 136, 212 + i * 24, line);
                }
            } else {
                text(
                    p,
                    t,
                    128,
                    206,
                    b"Saida binaria (hex); aplicar em Notas esta bloqueado.",
                );
                for (i, bytes) in c.output.value().chunks(8).skip(c.top).take(6).enumerate() {
                    let mut b = Buffer::<64>::new();
                    crate::finance::number(&mut b, ((c.top + i) * 8) as u64);
                    b.insert(b": ");
                    for &v in bytes {
                        const H: &[u8; 16] = b"0123456789ABCDEF";
                        b.insert(&[H[(v >> 4) as usize], H[(v & 15) as usize], b' ']);
                    }
                    text(p, t, 136, 238 + i * 24, b.value());
                }
            }
            buttons(
                p,
                t,
                [b"Formato", b"Direcao", b"Converter", b"Copiar saida"],
            );
            controls::button(p, t, SECOND, b"Reler nota", false);
            controls::button(p, t, RUN, b"Aplicar", false);
        }
        Tool::Finance => {
            let f = &s.finance;
            crate::input_field::paint(p, t, FIELD, &f.amount, !f.focus);
            crate::input_field::paint(p, t, VALUE, &f.rate, f.focus);
            if f.ready {
                preview(p, t, f.output.value(), 136, 258, 528, 6);
            } else {
                text(p, t, 128, 258, f.mode.name());
                text(
                    p,
                    t,
                    128,
                    290,
                    b"Montante acima; taxa (%) ou numero de partes abaixo.",
                );
                text(
                    p,
                    t,
                    128,
                    322,
                    b"Decimais com ponto; Tab muda de campo. Enter calcula.",
                );
            }
            buttons(
                p,
                t,
                [b"Operacao", b"Calcular", b"Copiar resumo", b"Nova nota"],
            );
            controls::button(p, t, SECOND, b"Limpar campos", false);
            controls::button(p, t, RUN, b"Calcular", false);
        }
        Tool::Layouts => {
            let l = &s.layouts;
            crate::input_field::paint(p, t, FIELD, &l.name, true);
            for i in 0..4 {
                let name = l.entries[i]
                    .as_ref()
                    .map(|e| e.name.value())
                    .unwrap_or(b"(vazio)");
                slot(p, t, i, name, i == l.selected);
            }
            if let Some(e) = &l.entries[l.selected] {
                for (i, &app) in crate::session::APPS.iter().enumerate() {
                    let (home, state, max) = e.arrangement.view(app);
                    let mut b = Buffer::<64>::new();
                    b.insert(
                        crate::actions::ACTIONS
                            .iter()
                            .find(|a| a.id == app as u8)
                            .unwrap()
                            .title,
                    );
                    b.insert(b" / ");
                    crate::finance::number(&mut b, (home + 1) as u64);
                    b.insert(match state {
                        crate::session::State::Open => b" aberta",
                        crate::session::State::Closed => b" fechada",
                        crate::session::State::Minimized => b" minimizada",
                    });
                    if max {
                        b.insert(b" +");
                    }
                    text(p, t, 390, 212 + i * 24, b.value());
                }
            } else {
                preview(p,t,b"Guarda a disposicao atual.\nQuatro espacos e sete vistas.\nAs notas nao sao copiadas.\nApenas nesta sessao.",390,212,282,6);
            }
            buttons(p, t, [b"Guardar layout", b"Renomear", b"Apagar", b""]);
            controls::button(p, t, RUN, b"Aplicar", false);
        }
        _ => {}
    }
    if let Some(status) = w.workbench.status {
        text(p, t, 128, 448, status.as_bytes());
    }
    controls::button(p, t, BACK, b"Catalogo", false);
}
