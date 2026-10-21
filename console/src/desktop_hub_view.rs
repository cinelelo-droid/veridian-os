//! Theme-based views for command collections, note state and clipboard previews.
use crate::{
    canvas::{Paint, Pixels},
    controls,
    desktop_hub::{self as hub, ACTIONS, AUX},
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
fn text(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], width: usize) {
    controls::name_label(
        p,
        x,
        y,
        b,
        width,
        t.palette.ink,
        Paint::Solid(t.palette.paper),
    );
}
#[inline(never)]
pub fn catalog(w: &Workspace, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.workbench;
    crate::input_field::paint(p, t, FIELD, &s.query, true);
    for row in s.top..(s.top + 8).min(s.index.len) {
        let id = s.index.at(row).unwrap();
        let r = crate::workbench::row(row - s.top);
        let selected = row == s.selected;
        controls::button(p, t, r, b"", selected);
        let ink = if selected {
            t.palette.paper
        } else {
            t.palette.ink
        };
        let paper = Paint::Solid(if selected {
            t.palette.accent
        } else {
            t.palette.menu
        });
        controls::name_label(
            p,
            136,
            r.y + 7,
            crate::workbench::CATALOG[id].title,
            506,
            ink,
            paper,
        );
        if s.index.starred(id) {
            controls::name_label(p, 650, r.y + 7, b"*", 16, ink, paper);
        }
    }
    if s.index.len == 0 {
        text(p, t, 136, 218, b"Sem resultados nesta colecao.", 528);
    }
    if let Some(status) = s.status {
        text(p, t, 128, 448, status.as_bytes(), 544);
    }
    controls::button(p, t, BACK, b"Voltar / Esc", false);
    controls::button(p, t, AUX, b"Fixar / Ctrl+D", false);
    controls::button(
        p,
        t,
        SECOND,
        match s.index.filter {
            crate::command_index::Filter::All => b"Todos / Tab",
            crate::command_index::Filter::Favorites => b"Favoritos / Tab",
            crate::command_index::Filter::Recent => b"Recentes / Tab",
        },
        false,
    );
    controls::button(p, t, RUN, b"Executar", false);
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.workbench;
    crate::input_field::paint(p, t, FIELD, &s.query, true);
    for row in 0..4 {
        let i = if tool == Tool::Clips {
            hub::clip_at(w, row)
        } else {
            hub::note_at(w, row)
        };
        let Some(i) = i else {
            continue;
        };
        let selected = if tool == Tool::Clips {
            s.hub.clip == Some(w.notes.clips.ids[i])
        } else {
            s.hub.note.label == w.notes.notebook.labels[i]
        };
        let r = crate::layout::Rect::new(
            128,
            208 + row * 44,
            if tool == Tool::Clips { 244 } else { 544 },
            40,
        );
        controls::button(p, t, r, b"", selected);
        let ink = if selected {
            t.palette.paper
        } else {
            t.palette.ink
        };
        let paper = Paint::Solid(if selected {
            t.palette.accent
        } else {
            t.palette.menu
        });
        let bytes = if tool == Tool::Clips {
            w.notes.clips.entries[i].value()
        } else {
            w.notes.tab_name(i)
        };
        let first = bytes.split(|&b| b == b'\n').next().unwrap_or(&[]);
        controls::name_label(
            p,
            136,
            r.y + 4,
            if first.is_empty() {
                b"(linha vazia)"
            } else {
                first
            },
            r.width - 16,
            ink,
            paper,
        );
        let (state, len): (&[u8], usize) = if tool == Tool::Clips {
            (
                if w.notes.clips.pinned[i] {
                    b"Fixado" as &[u8]
                } else {
                    b"Livre"
                },
                bytes.len(),
            )
        } else {
            let active = i == w.notes.notebook.active;
            let pending = if active {
                w.notes.pending.is_some()
            } else {
                w.notes.notebook.slots[i].pending.is_some()
            };
            let dirty = if active {
                w.notes.dirty()
            } else {
                w.notes.notebook.slots[i].dirty()
            };
            (
                if pending {
                    b"A guardar"
                } else if w.notes.locked & (1 << i) != 0 {
                    b"Protegida"
                } else if dirty {
                    b"Alterada"
                } else {
                    b"Sem alteracoes"
                },
                crate::note_guard::bytes(&w.notes, i).len(),
            )
        };
        controls::name_label(p, 136, r.y + 22, state, 140, ink, paper);
        let mut digits = [0; 21];
        controls::name_label(
            p,
            r.x + r.width - 74,
            r.y + 22,
            crate::calculator::number(len as i64, &mut digits),
            64,
            ink,
            paper,
        );
    }
    if tool == Tool::Clips {
        text(p, t, 394, 210, b"Pre-visualizacao", 278);
        if let Some(i) = hub::clip_selected(w) {
            crate::context_help::lines(w.notes.clips.entries[i].value(), 278, &mut |n, line| {
                if n >= s.hub.preview_top && n < s.hub.preview_top + 6 {
                    text(p, t, 394, 238 + (n - s.hub.preview_top) * 22, line, 278);
                }
            });
        }
        text(p, t, 394, 382, b"PageUp/Down percorrem o texto.", 278);
    }
    let names: [&[u8]; 4] = if tool == Tool::Clips {
        [b"Fixar / soltar", b"Apagar", b"Copiar", b""]
    } else {
        [b"Duplicar", b"Proteger", b"Fechar", b"Nova nota"]
    };
    for (i, name) in names.iter().enumerate() {
        if !name.is_empty() {
            controls::button(p, t, ACTIONS[i], name, false);
        }
    }
    if let Some(status) = s.status {
        text(p, t, 128, 445, status.as_bytes(), 544);
    } else if tool == Tool::Clips {
        if let Some(n) = w.notes.clips.notice {
            text(p, t, 128, 445, n.message().as_bytes(), 544);
        }
    }
    controls::button(p, t, BACK, b"Voltar", false);
    controls::button(
        p,
        t,
        AUX,
        if tool == Tool::Clips {
            b"Nova nota"
        } else {
            b"Recuperacao"
        },
        false,
    );
    controls::button(
        p,
        t,
        SECOND,
        if tool == Tool::Clips {
            b"Limpar livres"
        } else {
            b"Atualizar"
        },
        false,
    );
    controls::button(
        p,
        t,
        RUN,
        if tool == Tool::Clips {
            b"Colar"
        } else {
            b"Abrir"
        },
        false,
    );
}
