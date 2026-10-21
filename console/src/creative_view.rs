//! Read-only tool views on the shared theme roles and clipping primitives.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    creative_suite::{self as suite, ACTIONS, AUX, VALUE},
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
fn text(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8]) {
    controls::name_label(
        p,
        x,
        y,
        b,
        672usize.saturating_sub(x),
        t.palette.ink,
        Paint::Solid(t.palette.paper),
    );
}
fn buttons(p: &mut dyn Pixels, t: &Theme, names: [&[u8]; 4]) {
    for (i, b) in names.iter().enumerate() {
        controls::button(p, t, ACTIONS[i], b, false);
    }
}
fn item(p: &mut dyn Pixels, t: &Theme, r: crate::layout::Rect, b: &[u8], selected: bool) {
    controls::button(p, t, r, b"", selected);
    controls::name_label(
        p,
        r.x + 5,
        r.y + 2,
        b,
        r.width - 10,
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
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.creative;
    match tool {
        Tool::Studio => {
            let d = &s.studio;
            text(p, t, 128, 174, d.brush.name());
            text(p, t, 540, 216, b"24 x 12");
            text(p, t, 540, 244, b"PBM P1");
            text(p, t, 540, 280, b"Setas movem");
            text(p, t, 540, 304, b"Espaco pinta");
            text(p, t, 540, 340, b"Ctrl+Z troca");
            text(p, t, 540, 364, b"Esc cancela");
            for i in 0..288 {
                let r = suite::pixel(i);
                canvas::rect(p, r.x, r.y, 16, 16, Paint::Solid(t.palette.window_rule));
                canvas::rect(
                    p,
                    r.x + 1,
                    r.y + 1,
                    14,
                    14,
                    Paint::Solid(if d.pixel(i) {
                        t.palette.ink
                    } else {
                        t.palette.paper
                    }),
                );
                if i == d.cursor || d.anchor == Some(i) {
                    canvas::rect(p, r.x + 3, r.y + 3, 10, 2, Paint::Solid(t.palette.accent));
                }
            }
            buttons(
                p,
                t,
                [b"Ferramenta", b"Desfazer/refazer", b"Limpar", b"Copiar PBM"],
            );
            controls::button(p, t, AUX, b"Nova nota", false);
            controls::button(p, t, SECOND, b"Importar nota", false);
            controls::button(p, t, RUN, b"Pintar", false);
        }
        Tool::Contacts => {
            let c = &s.contacts;
            crate::input_field::paint(p, t, FIELD, &c.query, c.focus == 0);
            for i in 0..8 {
                if let Some(at) = c.at(i) {
                    item(
                        p,
                        t,
                        suite::contact(i),
                        c.entries[at].name.value(),
                        at == c.selected,
                    );
                }
            }
            for (i, label) in [b"Nome" as &[u8], b"Email", b"Telefone"].iter().enumerate() {
                text(p, t, 394, 198 + i * 50, label);
            }
            crate::input_field::paint(p, t, suite::contact_field(0), &c.draft.name, c.focus == 1);
            crate::input_field::paint(p, t, suite::contact_field(1), &c.draft.email, c.focus == 2);
            crate::input_field::paint(p, t, suite::contact_field(2), &c.draft.phone, c.focus == 3);
            text(
                p,
                t,
                394,
                358,
                if c.editing.is_some() {
                    b"A editar contacto"
                } else {
                    b"Novo contacto"
                },
            );
            text(p, t, 394, 382, b"Tab muda de campo.");
            buttons(p, t, [b"Novo", b"Editar", b"Apagar", b"Copiar contacto"]);
            controls::button(p, t, AUX, b"Exportar todos", false);
            controls::button(p, t, SECOND, b"Importar nota", false);
            controls::button(p, t, RUN, b"Guardar", false);
        }
        Tool::Worksheet => {
            let c = &s.sheet;
            crate::input_field::paint(p, t, FIELD, &c.input, true);
            for i in 0..16 {
                let r = suite::cell(i);
                let selected = i == c.selected;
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
                    r.x + 4,
                    r.y + 1,
                    &[b'A' + (i % 4) as u8, b'1' + (i / 4) as u8],
                    28,
                    ink,
                    paper,
                );
                let mut digits = [0; 21];
                let bytes = if c.formulas {
                    c.cells[i].value()
                } else {
                    match c.values[i] {
                        Ok(v) => crate::calculator::number(v, &mut digits),
                        Err(e) => e.text(),
                    }
                };
                controls::name_label(p, r.x + 5, r.y + 21, bytes, r.width - 10, ink, paper);
            }
            buttons(
                p,
                t,
                [
                    b"Formula/valor",
                    b"Limpar folha",
                    b"Copiar formulas",
                    b"Copiar valores",
                ],
            );
            controls::button(p, t, AUX, b"Nova nota", false);
            controls::button(p, t, SECOND, b"Importar nota", false);
            controls::button(p, t, RUN, b"Guardar celula", false);
        }
        Tool::Transform => {
            let c = &s.pipeline;
            crate::input_field::paint(p, t, FIELD, &c.prefix, !c.focus);
            crate::input_field::paint(p, t, VALUE, &c.width, c.focus);
            if c.ready {
                for (i, line) in c
                    .output
                    .value()
                    .split(|&b| b == b'\n')
                    .skip(c.top)
                    .take(6)
                    .enumerate()
                {
                    text(p, t, 136, 258 + i * 22, line);
                }
            } else {
                text(p, t, 128, 258, c.case.name());
                text(
                    p,
                    t,
                    128,
                    290,
                    if c.numbered {
                        b"Numeracao ativa"
                    } else {
                        b"Sem numeracao"
                    },
                );
                text(
                    p,
                    t,
                    128,
                    322,
                    b"Prefixo acima; largura abaixo (0 ou 20-100).",
                );
                text(
                    p,
                    t,
                    128,
                    354,
                    b"Selecao capturada; sem selecao usa a nota inteira.",
                );
                text(
                    p,
                    t,
                    128,
                    386,
                    b"Enter prepara. Aplicar confirma numa etapa de desfazer.",
                );
            }
            buttons(
                p,
                t,
                [
                    b"Maiusculas",
                    b"Numerar",
                    b"Pre-visualizar",
                    b"Copiar saida",
                ],
            );
            controls::button(p, t, SECOND, b"Reler nota", false);
            controls::button(p, t, RUN, b"Aplicar", false);
        }
        Tool::Digest => {
            let d = &s.digest;
            crate::input_field::paint(p, t, FIELD, &d.expected, true);
            text(
                p,
                t,
                128,
                210,
                if d.file {
                    b"Origem: captura de Ficheiros"
                } else {
                    b"Origem: captura da nota ativa"
                },
            );
            text(p, t, 128, 240, b"SHA-256");
            text(p, t, 136, 268, &d.hash.value()[..d.hash.len.min(32)]);
            text(p, t, 136, 292, &d.hash.value()[d.hash.len.min(32)..]);
            text(
                p,
                t,
                128,
                326,
                if d.total > d.bytes as u64 {
                    b"APENAS PREFIXO: nao verifica o ficheiro completo."
                } else {
                    b"Conteudo capturado completo."
                },
            );
            text(p, t, 128, 354, b"Bytes capturados:");
            controls::number(p, t, 300, 354, d.bytes as u64);
            text(
                p,
                t,
                128,
                382,
                match d.compared {
                    None => b"Escreve o SHA-256 esperado para comparar.",
                    Some(true) => b"SHA-256 correspondente a captura.",
                    Some(false) => b"SHA-256 diferente da captura.",
                },
            );
            buttons(
                p,
                t,
                [
                    b"Capturar nota",
                    b"Capturar ficheiro",
                    b"Copiar resumo",
                    b"Nova nota",
                ],
            );
            controls::button(p, t, SECOND, b"Limpar esperado", false);
            controls::button(p, t, RUN, b"Comparar", false);
        }
        _ => {}
    }
    if let Some(b) = w.workbench.status {
        text(p, t, 128, 448, b.as_bytes());
    }
    controls::button(p, t, BACK, b"Catalogo", false);
}
