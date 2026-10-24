//! Structured tool presentation. Painting never mutates the document or a plan.
use crate::{
    canvas::{Paint, Pixels},
    controls,
    editing_suite::{self as suite, ACTIONS, AUX, PAGE, VALUE},
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
fn text(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], selected: bool) {
    controls::name_label(
        p,
        x,
        y,
        b,
        528,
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
fn row_text(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], selected: bool) {
    controls::name_label(
        p,
        x,
        y,
        b,
        528,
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
fn number(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, mut n: u64, selected: bool) {
    let mut b = [0; 20];
    let mut at = 20;
    loop {
        at -= 1;
        b[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    row_text(p, t, x, y, &b[at..], selected);
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.editing;
    if tool == Tool::Delimiters {
        controls::text(p, t, 128, 174, suite::options(tool)[s.option], true);
    } else {
        crate::input_field::paint(p, t, FIELD, &s.input, !(tool == Tool::NoteMarks && s.field));
    }
    if tool == Tool::NoteMarks {
        crate::input_field::paint(p, t, VALUE, &s.value, s.field);
    } else if suite::transforming(tool) {
        controls::text(
            p,
            t,
            128,
            206,
            if s.ready {
                b"Previa do documento completo:"
            } else {
                b"Linhas inicio fim; vazio usa a selecao ou a linha do cursor."
            },
            true,
        );
    } else {
        controls::text(
            p,
            t,
            128,
            206,
            b"Analise de delimitadores; nao executa nem valida a linguagem.",
            true,
        );
    }
    if suite::transforming(tool) && s.ready {
        for (i, b) in w
            .workbench
            .scratch
            .value()
            .split(|c| *c == b'\n')
            .take(8)
            .enumerate()
        {
            text(p, t, 136, 232 + i * 18, b, false);
        }
    } else {
        let count = if tool == Tool::NoteMarks {
            s.marks.len
        } else if tool == Tool::Delimiters {
            if s.analyzed { s.scan.count() } else { 0 }
        } else {
            suite::options(tool).len()
        };
        for v in 0..PAGE {
            let at = w.workbench.top + v;
            if at >= count {
                break;
            }
            let r = suite::row(v);
            let selected = if tool == Tool::NoteMarks {
                s.marks.entries[at].is_some_and(|m| Some(m.id) == s.selected)
            } else {
                at == w.workbench.selected
            };
            controls::button(p, t, r, b"", selected);
            if tool == Tool::NoteMarks {
                let m = s.marks.entries[at].unwrap();
                row_text(p, t, 136, r.y + 6, m.name.value(), selected);
                row_text(
                    p,
                    t,
                    136,
                    r.y + 24,
                    if m.source.check(&w.notes).is_ok() {
                        b"Revisao disponivel; Abrir regressa a esta posicao."
                    } else {
                        b"Origem alterada ou retirada; nao sera redirecionada."
                    },
                    selected,
                );
            } else if tool == Tool::Delimiters {
                if let Some((offset, message)) = s.scan.error {
                    row_text(p, t, 136, r.y + 6, message.as_bytes(), selected);
                    number(p, t, 136, r.y + 24, offset as u64 + 1, selected);
                } else {
                    let pair = s.scan.pairs[at];
                    row_text(
                        p,
                        t,
                        136,
                        r.y + 6,
                        match pair.byte {
                            b'(' => b"Par ( )",
                            b'[' => b"Par [ ]",
                            _ => b"Par { }",
                        },
                        selected,
                    );
                    let mut label = crate::buffer::Buffer::<64>::new();
                    for b in b"Bytes de abertura e fecho (a partir de 1):" {
                        label.insert(&[*b]);
                    }
                    row_text(p, t, 136, r.y + 24, label.value(), selected);
                    number(p, t, 500, r.y + 6, pair.open as u64 + 1, selected);
                    number(p, t, 580, r.y + 6, pair.close as u64 + 1, selected);
                }
            } else {
                row_text(p, t, 136, r.y + 12, suite::options(tool)[at], selected);
            }
        }
    }
    let labels: [&[u8]; 4] = if suite::transforming(tool) {
        [b"Preparar", b"Aplicar", b"Retirar previa", b"Reler origem"]
    } else if tool == Tool::Delimiters {
        [b"Analisar", b"Ir abertura", b"Ir fecho", b"Mudar modo"]
    } else {
        [b"Guardar", b"Abrir", b"Retirar", b"Atualizar pos."]
    };
    for (i, label) in labels.iter().enumerate() {
        controls::button(p, t, ACTIONS[i], label, false);
    }
    if let Some(message) = w.workbench.status {
        controls::name_label(
            p,
            128,
            444,
            message.as_bytes(),
            544,
            t.palette.ink,
            Paint::Solid(t.palette.paper),
        );
    }
    controls::button(p, t, BACK, b"Catalogo", false);
    controls::button(p, t, AUX, b"Limpar campos", false);
    controls::button(p, t, SECOND, b"Reler origem", false);
    controls::button(
        p,
        t,
        RUN,
        if suite::transforming(tool) {
            b"Aplicar"
        } else {
            b"Abrir"
        },
        false,
    );
}
