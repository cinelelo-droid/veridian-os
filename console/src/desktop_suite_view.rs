//! Theme-based presentation for the desktop suite; no model mutation.
use crate::desktop_suite::{
    AUX, PROFILE_SETTINGS, TABLE_ACTIONS, TABLE_ADD, cell, profile_row, recovery_row, space_card,
};
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    layout::Rect,
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
fn text(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, bytes: &[u8], muted: bool) {
    controls::text(p, t, x, y, bytes, muted);
}
fn num(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, n: usize) {
    let mut b = [0; 20];
    text(p, t, x, y, crate::files::number(n as u64, &mut b), false);
}
fn limited(
    p: &mut dyn Pixels,
    t: &Theme,
    x: usize,
    y: usize,
    bytes: &[u8],
    width: usize,
    selected: bool,
) {
    controls::name_label(
        p,
        x,
        y,
        bytes,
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
fn readonly(p: &mut dyn Pixels, t: &Theme, bytes: &[u8]) {
    controls::name_label(
        p,
        136,
        173,
        bytes,
        528,
        t.palette.muted,
        Paint::Solid(t.palette.paper),
    );
}
/// Keep a long cell and its insertion point inside the field, in every strip.
fn entry(p: &mut dyn Pixels, t: &Theme, bytes: &[u8], cursor: usize, mono: bool, active: bool) {
    let font = if mono {
        crate::fonts::MONO
    } else {
        crate::fonts::UI
    };
    controls::button(p, t, FIELD, b"", active);
    let cursor = cursor.min(bytes.len());
    let mut first = 0;
    while first < cursor && font.measure(&bytes[first..cursor]) > 516 {
        first += 1;
    }
    let ink = if active {
        t.palette.paper
    } else {
        t.palette.ink
    };
    let paper = Paint::Solid(if active {
        t.palette.accent
    } else {
        t.palette.menu
    });
    let mut clip = crate::damage::Clip {
        pixels: p,
        area: Rect::new(136, 171, 528, 23),
    };
    let mut x = 136;
    for &byte in &bytes[first..] {
        let printable = if matches!(byte, 32..=126) { byte } else { b'.' };
        canvas::label(&mut clip, x, 173, &[printable], font, ink, paper);
        x += font.measure(&[byte]);
        if x >= 664 {
            break;
        }
    }
    if active {
        let x = 136 + font.measure(&bytes[first..cursor]);
        canvas::rect(
            &mut clip,
            x,
            174,
            crate::accessibility::caret_width(t),
            16,
            Paint::Solid(ink),
        );
    }
}
pub fn space_badge(w: &Workspace, p: &mut dyn Pixels, t: &Theme) {
    canvas::rounded(
        p,
        crate::layout::SPACE_BADGE.x,
        4,
        crate::layout::SPACE_BADGE.width,
        19,
        5,
        Paint::Solid(t.palette.accent),
        Paint::Solid(t.palette.menu),
    );
    let b = [b'1' + w.session.space as u8];
    canvas::label(
        p,
        crate::layout::SPACE_BADGE.x + 5,
        5,
        &b,
        crate::fonts::UI,
        t.palette.paper,
        Paint::Solid(t.palette.accent),
    );
}
#[inline(never)]
pub fn paint(w: &Workspace, t: Tool, p: &mut dyn Pixels, theme: &Theme) {
    let bg = Paint::Solid(theme.palette.paper);
    match t {
        Tool::Spaces => {
            entry(
                p,
                theme,
                w.workbench.query.value(),
                w.workbench.query.cursor,
                true,
                true,
            );
            for i in 0..4 {
                let r = space_card(i);
                let selected = i == w.workbench.selected;
                controls::button(p, theme, r, b"", selected);
                limited(
                    p,
                    theme,
                    r.x + 12,
                    r.y + 10,
                    w.session.space_name(i),
                    240,
                    selected,
                );
                let ink = if selected {
                    theme.palette.paper
                } else {
                    theme.palette.muted
                };
                let paper = Paint::Solid(if selected {
                    theme.palette.accent
                } else {
                    theme.palette.menu
                });
                let mut b = [0; 20];
                canvas::label(
                    p,
                    r.x + 12,
                    r.y + 42,
                    b"Vistas:",
                    crate::fonts::UI,
                    ink,
                    paper,
                );
                canvas::label(
                    p,
                    r.x + 68,
                    r.y + 42,
                    crate::files::number(w.session.space_count(i) as u64, &mut b),
                    crate::fonts::UI,
                    ink,
                    paper,
                );
                if i == w.session.space {
                    canvas::label(
                        p,
                        r.x + 12,
                        r.y + 68,
                        b"Espaco atual",
                        crate::fonts::UI,
                        ink,
                        paper,
                    );
                }
            }
            controls::button(p, theme, AUX, b"Renomear", false);
            controls::button(p, theme, SECOND, b"Mover vista", false);
            controls::button(p, theme, RUN, b"Mudar espaco", false);
        }
        Tool::Profiles => {
            entry(
                p,
                theme,
                w.profiles.draft.name.value(),
                w.profiles.draft.name.cursor,
                false,
                w.profiles.naming,
            );
            for i in 0..4 {
                controls::button(p, theme, profile_row(i), b"", i == w.profiles.selected);
                let r = profile_row(i);
                limited(
                    p,
                    theme,
                    r.x + 8,
                    r.y + 10,
                    w.profiles.entries[i].name.value(),
                    158,
                    i == w.profiles.selected,
                );
            }
            let d = w.profiles.draft.settings;
            for i in 0..5 {
                controls::button(p, theme, PROFILE_SETTINGS[i], b"", false);
                let r = PROFILE_SETTINGS[i];
                let label = match i {
                    0 => b"T Tema" as &[u8],
                    1 => b"C Cor",
                    2 => b"K Contraste",
                    3 => b"B Cursor forte",
                    _ => b"U Usar configuracao atual",
                };
                controls::name_label(
                    p,
                    r.x + 8,
                    r.y + 8,
                    label,
                    192,
                    theme.palette.ink,
                    Paint::Solid(theme.palette.menu),
                );
                let value = match i {
                    0 => crate::theme::THEMES[d.theme].name,
                    1 => crate::appearance::label(d.accent),
                    2 => {
                        if d.access.contrast {
                            b"Sim"
                        } else {
                            b"Nao"
                        }
                    }
                    3 => {
                        if d.access.caret {
                            b"Sim"
                        } else {
                            b"Nao"
                        }
                    }
                    _ => b"",
                };
                controls::name_label(
                    p,
                    r.x + 200,
                    r.y + 8,
                    value,
                    140,
                    theme.palette.muted,
                    Paint::Solid(theme.palette.menu),
                );
            }
            controls::button(p, theme, AUX, b"Repor perfis", false);
            controls::button(p, theme, SECOND, b"Guardar perfil", false);
            controls::button(p, theme, RUN, b"Aplicar", false);
        }
        Tool::Recovery => {
            readonly(
                p,
                theme,
                b"Copias desta sessao. Restaurar abre sempre uma nova nota.",
            );
            if w.notes.recovery.len == 0 {
                text(
                    p,
                    theme,
                    144,
                    232,
                    b"Sem pontos. Guarda o primeiro ponto da nota atual.",
                    true,
                );
            }
            for i in 0..w.notes.recovery.len {
                let e = &w.notes.recovery.entries[i];
                let r = recovery_row(i);
                let selected = i == w.workbench.selected;
                controls::button(p, theme, r, b"", selected);
                let ink = if selected {
                    theme.palette.paper
                } else {
                    theme.palette.ink
                };
                let paper = Paint::Solid(if selected {
                    theme.palette.accent
                } else {
                    theme.palette.menu
                });
                let mut b = [0; 20];
                canvas::label(p, r.x + 8, r.y + 4, b"Ponto", crate::fonts::UI, ink, paper);
                canvas::label(
                    p,
                    r.x + 56,
                    r.y + 4,
                    crate::files::number(e.sequence, &mut b),
                    crate::fonts::UI,
                    ink,
                    paper,
                );
                let name = crate::file_compare::name(&e.name);
                limited(
                    p,
                    theme,
                    r.x + 108,
                    r.y + 4,
                    if name.is_empty() {
                        b"Nota sem nome"
                    } else {
                        name
                    },
                    286,
                    selected,
                );
                canvas::label(
                    p,
                    r.x + 456,
                    r.y + 4,
                    crate::files::number(e.text.len as u64, &mut b),
                    crate::fonts::UI,
                    ink,
                    paper,
                );
                let first = e
                    .text
                    .value()
                    .split(|&b| b == b'\n' || b == b'\r')
                    .next()
                    .unwrap_or(b"");
                limited(p, theme, r.x + 8, r.y + 26, first, 520, selected);
            }
            controls::button(p, theme, AUX, b"Guardar ponto", false);
            controls::button(p, theme, SECOND, b"Apagar ponto", false);
            controls::button(p, theme, RUN, b"Restaurar", false);
        }
        Tool::Table => {
            if w.table.editing {
                entry(
                    p,
                    theme,
                    w.table.input.value(),
                    w.table.input.cursor,
                    true,
                    true,
                );
            } else {
                readonly(
                    p,
                    theme,
                    b"Setas escolhem. Enter edita. Ctrl+S aplica numa etapa.",
                );
            }
            if w.table.ready {
                for c in 0..4 {
                    if w.table.left + c < w.table.table.cols {
                        let letter = [b'A' + (w.table.left + c) as u8];
                        text(p, theme, 168 + c * 128, 208, &letter, true);
                    }
                }
                for r in 0..6 {
                    let row = w.table.top + r;
                    if row >= w.table.table.rows {
                        break;
                    }
                    num(p, theme, 132, 240 + r * 28, row + 1);
                    for c in 0..4 {
                        let col = w.table.left + c;
                        if col >= w.table.table.cols {
                            break;
                        }
                        let rect = cell(r, c);
                        let selected = row == w.table.row && col == w.table.col;
                        controls::button(p, theme, rect, b"", selected);
                        let b = w
                            .table
                            .table
                            .cell(row, col)
                            .split(|&b| b == b'\n' || b == b'\r')
                            .next()
                            .unwrap_or(b"");
                        limited(p, theme, rect.x + 6, rect.y + 4, b, 114, selected);
                    }
                }
            } else {
                text(
                    p,
                    theme,
                    144,
                    248,
                    b"CSV invalido. Corrige a nota ou muda o separador e rele.",
                    true,
                );
            }
            for (i, label) in [
                b"Apagar linha" as &[u8],
                if w.table.header {
                    b"Cabecalho: sim"
                } else {
                    b"Cabecalho: nao"
                },
                match w.table.table.separator {
                    b',' => b"Separador: ,",
                    b';' => b"Separador: ;",
                    _ => b"Separador: Tab",
                },
                b"Reler nota",
            ]
            .iter()
            .enumerate()
            {
                controls::button(p, theme, TABLE_ACTIONS[i], label, false);
            }
            for (i, label) in [b"+ Linha" as &[u8], b"+ Coluna", b"Ordenar"]
                .iter()
                .enumerate()
            {
                controls::button(p, theme, TABLE_ADD[i], label, false);
            }
            controls::button(p, theme, RUN, b"Aplicar nota", false);
        }
        Tool::FileCompare => {
            readonly(p, theme, w.comparison.verdict_label());
            for (i, c) in [&w.comparison.left, &w.comparison.right].iter().enumerate() {
                let x = 136 + i * 284;
                text(p, theme, x, 208, if i == 0 { b"A" } else { b"B" }, false);
                text(
                    p,
                    theme,
                    x + 20,
                    208,
                    c.identity.root.path().as_bytes(),
                    true,
                );
                controls::name_label(
                    p,
                    x + 56,
                    208,
                    crate::file_compare::name(&c.identity.name),
                    200,
                    theme.palette.ink,
                    bg,
                );
                text(p, theme, x, 232, b"Capturados:", true);
                num(p, theme, x + 92, 232, c.data.len);
                text(p, theme, x + 146, 232, b"Total:", true);
                num(p, theme, x + 194, 232, c.data.total as usize);
            }
            let count = w.comparison.visit(|_| {});
            if count == 0 {
                text(
                    p,
                    theme,
                    144,
                    280,
                    b"Sem diferencas conhecidas nos bytes capturados.",
                    true,
                );
            }
            for row in 0..6 {
                let i = w.comparison.selected / 6 * 6 + row;
                let Some(d) = w.comparison.difference(i) else {
                    break;
                };
                let r = Rect::new(128, 264 + row * 24, 544, 22);
                let selected = i == w.comparison.selected;
                controls::button(p, theme, r, b"", selected);
                let ink = if selected {
                    theme.palette.paper
                } else {
                    theme.palette.ink
                };
                let paper = Paint::Solid(if selected {
                    theme.palette.accent
                } else {
                    theme.palette.menu
                });
                let mut b = [0; 20];
                canvas::label(
                    p,
                    136,
                    r.y + 2,
                    crate::files::number(d.offset as u64, &mut b),
                    crate::fonts::MONO,
                    ink,
                    paper,
                );
                for (j, v) in [d.left, d.right].iter().enumerate() {
                    let mut hex = *b"--";
                    if let Some(v) = v {
                        hex[0] = b"0123456789ABCDEF"[(v >> 4) as usize];
                        hex[1] = b"0123456789ABCDEF"[(v & 15) as usize];
                    }
                    canvas::label(
                        p,
                        256 + j * 284,
                        r.y + 2,
                        &hex,
                        crate::fonts::MONO,
                        ink,
                        paper,
                    );
                }
            }
            controls::button(
                p,
                theme,
                Rect::new(128, 410, 124, 28),
                b"Atualizar B",
                false,
            );
            controls::button(p, theme, Rect::new(548, 410, 124, 28), b"Limpar", false);
            controls::button(p, theme, AUX, b"Fixar A", false);
            controls::button(p, theme, SECOND, b"Copiar relatorio", false);
            controls::button(p, theme, RUN, b"Ver byte", false);
        }
        _ => {}
    }
    if let Some(status) = w.workbench.status {
        controls::name_label(p, 128, 448, status.as_bytes(), 544, theme.palette.muted, bg);
    }
    controls::button(p, theme, BACK, b"Voltar / Esc", false);
}
