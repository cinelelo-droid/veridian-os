//! Presentation for the productivity tools. All surfaces use shared theme roles.
use crate::{
    canvas::{Paint, Pixels},
    controls,
    productivity::{self, ACTIONS, AUX, VALUE},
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
            t.palette.menu
        }),
    );
}
fn number(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, n: usize, selected: bool) {
    let mut b = [0; 20];
    let mut at = 20;
    let mut v = n;
    loop {
        at -= 1;
        b[at] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    label(p, t, x, y, &b[at..], 54, selected);
}
fn buttons(p: &mut dyn Pixels, t: &Theme, labels: [&[u8]; 4]) {
    for (area, label) in ACTIONS.iter().zip(labels) {
        controls::button(p, t, *area, label, false);
    }
}
fn firstline(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&b| b == b'\n').unwrap_or(b.len())]
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.productivity;
    match tool {
        Tool::Tasks => {
            let b = &s.tasks;
            crate::input_field::paint(p, t, FIELD, &b.input, true);
            let top = (b.selected / 6) * 6;
            for r in 0..6 {
                if let Some(i) = b.at(top + r) {
                    let area = productivity::row(r);
                    let selected = top + r == b.selected;
                    controls::button(p, t, area, b"", selected);
                    label(
                        p,
                        t,
                        136,
                        area.y + 6,
                        if b.tasks[i].done { b"[x]" } else { b"[ ]" },
                        32,
                        selected,
                    );
                    label(p, t, 174, area.y + 6, b.title(i), 488, selected);
                }
            }
            buttons(
                p,
                t,
                [
                    b"Concluir",
                    b"Editar titulo",
                    b"Apagar tarefa",
                    match b.filter {
                        0 => b"Filtro: todas",
                        1 => b"Filtro: abertas",
                        _ => b"Filtro: feitas",
                    },
                ],
            );
            controls::button(p, t, AUX, b"+ Tarefa", false);
            text(
                p,
                t,
                320,
                390,
                if b.editing {
                    b"Enter confirma / Esc cancela"
                } else {
                    b"Enter adiciona / Ctrl+S aplica"
                },
            );
        }
        Tool::Json => {
            let j = &s.json;
            if let Some(e) = j.error {
                text(p, t, 128, 174, b"Erro JSON no byte:");
                controls::number(p, t, 288, 174, e.offset as u64);
                text(p, t, 128, 212, e.message.as_bytes());
            } else {
                text(
                    p,
                    t,
                    128,
                    174,
                    if j.formatted {
                        b"Formatacao pronta. Aplicar substitui a nota numa etapa."
                    } else {
                        b"96 valores, 16 niveis; escapes e numeros sao preservados."
                    },
                );
                if j.preview {
                    for (r, line) in j
                        .output
                        .value()
                        .split(|&b| b == b'\n')
                        .skip(j.top)
                        .take(6)
                        .enumerate()
                    {
                        text(p, t, 136, 214 + r * 28, line);
                    }
                } else {
                    let top = (j.selected / 6) * 6;
                    for r in 0..6 {
                        let i = top + r;
                        if i >= j.len {
                            break;
                        }
                        let n = j.nodes[i];
                        let area = productivity::row(r);
                        let selected = i == j.selected;
                        controls::button(p, t, area, b"", selected);
                        let x = 136 + usize::from(n.depth.min(8)) * 8;
                        label(
                            p,
                            t,
                            x,
                            area.y + 6,
                            j.key(i),
                            324usize.saturating_sub(x + 2),
                            selected,
                        );
                        label(p, t, 332, area.y + 6, n.kind.name(), 70, selected);
                        label(p, t, 410, area.y + 6, firstline(j.value(i)), 252, selected);
                    }
                }
            }
            buttons(
                p,
                t,
                [
                    b"Formatar",
                    b"Compactar",
                    if j.preview {
                        b"Copiar saida"
                    } else {
                        b"Copiar valor"
                    },
                    b"Ver origem",
                ],
            );
            controls::button(
                p,
                t,
                AUX,
                if j.preview {
                    b"Ver arvore"
                } else {
                    b"Ver saida"
                },
                false,
            );
        }
        Tool::Merge => {
            let m = &s.merge;
            text(
                p,
                t,
                128,
                174,
                b"Destino: nota atual. Referencia capturada da nota:",
            );
            controls::number(p, t, 572, 174, (m.other + 1) as u64);
            if m.detail && m.len > 0 {
                let h = m.hunks[m.selected];
                text(p, t, 128, 190, b"Bytes destino / referencia:");
                controls::number(p, t, 342, 190, (h.end_a - h.a) as u64);
                controls::number(p, t, 480, 190, (h.end_b - h.b) as u64);
                for r in 0..6 {
                    let area = productivity::row(r);
                    controls::button(p, t, area, b"", false);
                    let left = m.target.bytes[usize::from(h.a)..usize::from(h.end_a)]
                        .split(|&b| b == b'\n')
                        .nth(m.top + r)
                        .unwrap_or(b"");
                    let right = m.reference.bytes[usize::from(h.b)..usize::from(h.end_b)]
                        .split(|&b| b == b'\n')
                        .nth(m.top + r)
                        .unwrap_or(b"");
                    label(p, t, 136, area.y + 6, left, 260, false);
                    label(p, t, 410, area.y + 6, right, 252, false);
                }
            } else {
                let top = (m.selected / 6) * 6;
                for r in 0..6 {
                    let i = top + r;
                    if i >= m.len {
                        break;
                    }
                    let h = m.hunks[i];
                    let area = productivity::row(r);
                    let selected = i == m.selected;
                    controls::button(p, t, area, b"", selected);
                    number(p, t, 136, area.y + 6, i + 1, selected);
                    label(
                        p,
                        t,
                        170,
                        area.y + 6,
                        firstline(&m.target.bytes[usize::from(h.a)..usize::from(h.end_a)]),
                        230,
                        selected,
                    );
                    label(
                        p,
                        t,
                        414,
                        area.y + 6,
                        firstline(&m.reference.bytes[usize::from(h.b)..usize::from(h.end_b)]),
                        248,
                        selected,
                    );
                }
            }
            if m.ready && m.len == 0 {
                text(
                    p,
                    t,
                    128,
                    216,
                    b"Sem diferencas. O rascunho coincide com a referencia.",
                );
            }
            text(
                p,
                t,
                128,
                390,
                b"Esquerda: destino / direita: referencia. Limite: 64 linhas.",
            );
            controls::button(p, t, ACTIONS[0], b"Integrar", false);
            controls::button(
                p,
                t,
                ACTIONS[1],
                if m.detail {
                    b"Ver lista"
                } else {
                    b"Ver trecho"
                },
                false,
            );
        }
        Tool::Replace => {
            let r = &s.replace;
            crate::input_field::paint(p, t, FIELD, &r.query, !r.value_focus);
            text(p, t, 128, 198, b"Substituir por (Tab muda o campo):");
            crate::input_field::paint(p, t, VALUE, &r.value, r.value_focus);
            for i in 0..4 {
                if w.notes.notebook.live[i] {
                    let y = 266 + i * 30;
                    text(p, t, 136, y, w.notes.tab_name(i));
                    controls::number(p, t, 474, y, r.matches[i] as u64);
                    text(
                        p,
                        t,
                        520,
                        y,
                        if r.changed[i] { b"altera" } else { b"mantem" },
                    );
                }
            }
            text(
                p,
                t,
                128,
                390,
                if r.ready {
                    b"Plano completo pronto. Aplicar valida novamente todas as notas."
                } else {
                    b"Enter prepara; nenhuma nota e alterada antes de aplicar."
                },
            );
            controls::button(
                p,
                t,
                ACTIONS[0],
                if r.case_sensitive {
                    b"Caixa: exata"
                } else {
                    b"Caixa: ignora"
                },
                false,
            );
        }
        Tool::Preset => {
            text(
                p,
                t,
                128,
                174,
                b"VERIDIAN-DESKTOP 1 - temas, quatro perfis e nomes dos espacos",
            );
            if let Some(preset) = &s.preset.preset {
                text(
                    p,
                    t,
                    128,
                    212,
                    b"Importacao validada. Aplicar muda o ambiente inteiro.",
                );
                for i in 0..4 {
                    text(p, t, 136, 246 + i * 30, preset.names[i].value());
                    text(p, t, 410, 246 + i * 30, preset.profiles[i].name.value());
                }
            } else {
                for (r, line) in s
                    .preset
                    .text
                    .value()
                    .split(|&b| b == b'\n')
                    .take(8)
                    .enumerate()
                {
                    text(p, t, 136, 210 + r * 22, line);
                }
            }
            text(
                p,
                t,
                128,
                390,
                b"Exportar para nota permite Guardar em RAM; nao persiste ao reiniciar.",
            );
            buttons(
                p,
                t,
                [
                    b"Exportar atual",
                    b"Ler nota atual",
                    b"Copiar pacote",
                    b"Nova nota",
                ],
            );
        }
        _ => {}
    }
    controls::button(p, t, BACK, b"Voltar / Esc", false);
    controls::button(
        p,
        t,
        SECOND,
        match tool {
            Tool::Merge => b"Outra referencia",
            Tool::Replace => b"Preparar plano",
            Tool::Preset => b"Ler nota",
            _ => b"Reler nota",
        },
        false,
    );
    controls::button(p, t, RUN, b"Aplicar", false);
    if let Some(status) = w.workbench.status {
        controls::name_label(
            p,
            128,
            444,
            status.as_bytes(),
            544,
            t.palette.muted,
            Paint::Solid(t.palette.paper),
        );
    }
    // A progress label is separate from the task title field.
    if tool == Tool::Tasks {
        let b = &s.tasks;
        text(p, t, 128, 390, b"Concluidas:");
        controls::number(p, t, 228, 390, b.completed() as u64);
        text(p, t, 260, 390, b"/");
        controls::number(p, t, 276, 390, b.len as u64);
    }
}
