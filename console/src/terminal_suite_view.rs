//! Terminal workflow presentation; the painter never stages input or changes a document.
use crate::{
    canvas::{Paint, Pixels},
    controls,
    terminal_reader::PROGRAMS,
    terminal_suite::{self as suite, ACTIONS, AUX, PAGE, VALUE},
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
fn line(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], selected: bool, width: usize) {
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
#[inline(never)]
fn list(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    for v in 0..PAGE {
        let at = w.workbench.top + v;
        if at >= suite::count(w, tool) {
            break;
        }
        let r = suite::row(v, tool == Tool::SavedCommands);
        let selected = if tool == Tool::CommandComposer {
            at == w.workbench.selected
        } else if tool == Tool::TerminalMarks {
            w.term.marks.rows[at].is_some_and(|m| Some(m.id) == w.term.selected)
        } else {
            suite::entry(w, tool, at).is_some_and(|e| Some(e.id) == w.term.selected)
        };
        controls::button(p, t, r, b"", selected);
        match tool {
            Tool::CommandHistory => {
                let e = suite::entry(w, tool, at).unwrap();
                line(p, t, 136, r.y + 6, e.command.value(), selected, 520);
                line(
                    p,
                    t,
                    136,
                    r.y + 24,
                    b"Enviado ao shell; resultado nao registado.",
                    selected,
                    520,
                );
            }
            Tool::SavedCommands => {
                let e = suite::entry(w, tool, at).unwrap();
                line(p, t, 136, r.y + 6, e.name.value(), selected, 520);
                line(p, t, 136, r.y + 24, e.command.value(), selected, 520);
            }
            Tool::CommandComposer => {
                line(p, t, 136, r.y + 6, PROGRAMS[at], selected, 520);
                line(
                    p,
                    t,
                    136,
                    r.y + 24,
                    [
                        b"Mostra texto literal." as &[u8],
                        b"Le um ficheiro.",
                        b"Consulta um ficheiro.",
                        b"Lista ficheiros.",
                        b"Conta linhas, palavras e bytes.",
                        b"Consulta ajuda.",
                    ][at],
                    selected,
                    520,
                );
            }
            Tool::TerminalMarks => {
                let m = w.term.marks.rows[at].unwrap();
                line(p, t, 136, r.y + 6, m.name.value(), selected, 520);
                line(
                    p,
                    t,
                    136,
                    r.y + 24,
                    if w.term.available[at] {
                        w.term.previews[at].value()
                    } else {
                        b"Linha retirada ou Terminal limpo."
                    },
                    selected,
                    520,
                );
            }
            _ => {}
        }
    }
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    crate::input_field::paint(
        p,
        t,
        FIELD,
        &w.term.input,
        !(tool == Tool::SavedCommands && w.term.field),
    );
    if tool == Tool::SavedCommands {
        crate::input_field::paint(p, t, VALUE, &w.term.value, w.term.field);
    }
    if tool == Tool::TerminalCapture {
        if let Some(c) = w.term.capture {
            for (i, b) in w
                .workbench
                .scratch
                .value()
                .split(|b| *b == b'\n')
                .take(8)
                .enumerate()
            {
                controls::name_label(
                    p,
                    136,
                    208 + i * 18,
                    b,
                    528,
                    t.palette.ink,
                    Paint::Solid(t.palette.paper),
                );
            }
            controls::text(p, t, 128, 374, b"Linhas capturadas:", true);
            controls::number(p, t, 264, 374, (c.end - c.start) as u64);
        } else {
            controls::text(
                p,
                t,
                136,
                220,
                b"Atualiza para preparar uma captura da saida.",
                true,
            );
        }
    } else {
        list(w, tool, p, t);
        if tool == Tool::CommandComposer {
            controls::name_label(
                p,
                128,
                378,
                if w.term.ready {
                    w.term.value.value()
                } else {
                    b"Escolhe o comando, escreve o argumento e prepara."
                },
                544,
                t.palette.ink,
                Paint::Solid(t.palette.paper),
            );
        } else if tool == Tool::CommandHistory {
            controls::text(
                p,
                t,
                128,
                378,
                b"Oito linhas completas ate 64 caracteres; sem Enter automatico.",
                true,
            );
        } else if tool == Tool::TerminalMarks {
            controls::text(
                p,
                t,
                128,
                378,
                b"Referencias a linhas retidas; nao guardam copias da saida.",
                true,
            );
        }
    }
    let labels: [&[u8]; 4] = match tool {
        Tool::CommandHistory => [b"Preparar", b"Guardar", b"Retirar", b"Limpar"],
        Tool::SavedCommands => [b"Guardar", b"Carregar", b"Retirar", b"Preparar"],
        Tool::CommandComposer => [b"Preparar", b"Limpar arg.", b"Guardar", b"Nova nota"],
        Tool::TerminalCapture => [
            b"Atualizar",
            b"Nova nota",
            b"Marcar inicio",
            b"Limpar previa",
        ],
        _ => [b"Ir a linha", b"Marcar vista", b"Retirar", b"Atualizar"],
    };
    for (i, b) in labels.iter().enumerate() {
        controls::button(p, t, ACTIONS[i], b, false);
    }
    if let Some(s) = w.workbench.status {
        controls::name_label(
            p,
            128,
            444,
            s.as_bytes(),
            544,
            t.palette.ink,
            Paint::Solid(t.palette.paper),
        );
    }
    controls::button(p, t, BACK, b"Catalogo", false);
    controls::button(p, t, AUX, b"Novo rascunho", false);
    controls::button(p, t, SECOND, b"Biblioteca", false);
    controls::button(
        p,
        t,
        RUN,
        if tool == Tool::TerminalCapture {
            b"Nova nota"
        } else if tool == Tool::TerminalMarks {
            b"Ir a linha"
        } else {
            b"Ao Terminal"
        },
        false,
    );
}
