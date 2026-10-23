//! Shared themed presentation; no admission, mutation, file reads or payload copies.
use crate::{
    canvas::{Paint, Pixels},
    controls,
    file_jobs::{Operation, State},
    file_workflows::{self, ACTIONS, AUX, READER_NAMES},
    recent_documents::name,
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
pub fn state(s: State) -> &'static [u8] {
    match s {
        State::Waiting => b"Por iniciar",
        State::Running => b"Em curso",
        State::Done => b"Concluido",
        State::Failed => b"Falhou",
        State::Cancelled => b"Cancelado",
    }
}
fn line(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], width: usize, selected: bool) {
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
fn number(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, mut value: u64, selected: bool) {
    let mut bytes = [0; 20];
    let mut at = 20;
    loop {
        at -= 1;
        bytes[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    line(p, t, x, y, &bytes[at..], 128, selected);
}
#[inline(never)]
fn list(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    for visual in 0..file_workflows::PAGE {
        let at = w.workbench.top + visual;
        if at >= file_workflows::count(w, tool) {
            break;
        }
        let area = file_workflows::row(visual);
        let selected = if tool == Tool::RecentDocuments {
            file_workflows::recent_at(w, at).is_some_and(|e| Some(e.id) == w.fileflow.selected)
        } else {
            at == w.workbench.selected
        };
        controls::button(p, t, area, b"", selected);
        match tool {
            Tool::OpenWith => {
                line(p, t, 136, area.y + 4, READER_NAMES[at], 520, selected);
                line(
                    p,
                    t,
                    136,
                    area.y + 22,
                    match at {
                        0 => b"Abre uma copia editavel num novo separador.",
                        1 => b"Copia nova com pre-visualizacao Markdown.",
                        2 => b"Copia nova no editor de tabelas.",
                        3 => b"Copia nova na arvore JSON; mostra diagnosticos.",
                        _ => b"Inspeciona os bytes capturados, incluindo prefixos.",
                    },
                    520,
                    selected,
                );
            }
            Tool::RecentDocuments => {
                let e = file_workflows::recent_at(w, at).unwrap();
                line(p, t, 136, area.y + 4, name(&e.place.name), 390, selected);
                line(
                    p,
                    t,
                    136,
                    area.y + 22,
                    e.place.root.path().as_bytes(),
                    52,
                    selected,
                );
                line(
                    p,
                    t,
                    192,
                    area.y + 22,
                    READER_NAMES[e.reader as usize],
                    180,
                    selected,
                );
                if e.pinned {
                    line(p, t, 534, area.y + 4, b"Fixo", 110, selected);
                }
                number(p, t, 532, area.y + 22, e.bytes, selected);
            }
            Tool::SaveAll => {
                let tab = (0..4)
                    .filter(|&i| w.notes.notebook.live[i])
                    .nth(at)
                    .unwrap();
                line(p, t, 136, area.y + 4, w.notes.tab_name(tab), 510, selected);
                line(
                    p,
                    t,
                    136,
                    area.y + 22,
                    b"Copia numerada .txt; sem substituir ficheiros.",
                    460,
                    selected,
                );
            }
            Tool::CopyMany => {
                let s = w.fileflow.sources[at].unwrap();
                line(p, t, 136, area.y + 4, name(&s.name), 410, selected);
                line(
                    p,
                    t,
                    136,
                    area.y + 22,
                    s.root.path().as_bytes(),
                    60,
                    selected,
                );
                line(
                    p,
                    t,
                    212,
                    area.y + 22,
                    if w.fileflow.marked & (1 << at) != 0 {
                        b"Selecionado"
                    } else {
                        b"Espaco alterna"
                    },
                    220,
                    selected,
                );
                number(p, t, 532, area.y + 22, s.size, selected);
            }
            Tool::Transfers => {
                let j = w.fileflow.queue.items[at];
                line(p, t, 136, area.y + 4, name(&j.destination), 390, selected);
                line(p, t, 532, area.y + 4, state(j.state), 128, selected);
                line(
                    p,
                    t,
                    136,
                    area.y + 22,
                    j.detail.map(str::as_bytes).unwrap_or(match j.operation {
                        Operation::Save(_) => b"Gravar copia de uma revisao de nota.",
                        Operation::Copy(_) => b"Copiar ficheiro completo para a RAM.",
                    }),
                    510,
                    selected,
                );
            }
            _ => {}
        }
    }
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let paper = Paint::Solid(t.palette.paper);
    if tool == Tool::SaveAll || tool == Tool::CopyMany {
        crate::input_field::paint(p, t, FIELD, &w.fileflow.input, true);
    } else if tool == Tool::RecentDocuments {
        crate::input_field::paint(p, t, FIELD, &w.workbench.query, true);
    } else {
        controls::button(p, t, FIELD, b"", false);
        if tool == Tool::OpenWith {
            controls::name_label(
                p,
                136,
                172,
                w.fileflow
                    .origin
                    .as_ref()
                    .map_or(b"Sem captura disponivel" as &[u8], |o| name(&o.name)),
                520,
                t.palette.ink,
                Paint::Solid(t.palette.menu),
            );
        } else {
            controls::name_label(
                p,
                136,
                172,
                if w.fileflow.queue.paused {
                    "Em pausa; a operacao admitida termina normalmente."
                } else {
                    w.fileflow
                        .queue
                        .status
                        .unwrap_or("Fila de operacoes na RAM")
                }
                .as_bytes(),
                520,
                t.palette.ink,
                Paint::Solid(t.palette.menu),
            );
        }
    }
    list(w, tool, p, t);
    if file_workflows::count(w, tool) == 0 {
        controls::text(p, t, 136, 220, b"Sem entradas nesta vista.", true);
    }
    let labels: [&[u8]; 4] = match tool {
        Tool::OpenWith => [
            b"Outro leitor",
            b"Biblioteca",
            b"Ver ficheiro",
            b"Abrir copia",
        ],
        Tool::RecentDocuments => [b"Fixar", b"Mudar leitor", b"Esquecer", b"Limpar soltos"],
        Tool::SaveAll => [b"Preparar", b"Ver fila", b"Limpar prefixo", b"Preparar"],
        Tool::CopyMany => [b"Selecionar", b"Ver fila", b"Limpar selecao", b"Preparar"],
        _ => [b"Continuar", b"Pausar", b"Cancelar fila", b"Limpar lista"],
    };
    for i in 0..4 {
        controls::button(p, t, ACTIONS[i], labels[i], false);
    }
    let message = w
        .workbench
        .status
        .or(if tool == Tool::RecentDocuments {
            w.fileflow.library_notice
        } else {
            None
        })
        .map(str::as_bytes)
        .unwrap_or(match tool {
            Tool::RecentDocuments => match w.fileflow.filter {
                1 => b"Fixos. Tab muda filtro." as &[u8],
                2 => b"RAM. Tab muda filtro.",
                3 => b"Disco. Tab muda filtro.",
                _ => b"Todos. Enter volta a ler; Mudar leitor define Abrir com.",
            },
            Tool::CopyMany => b"Ate quatro ficheiros; prefixo + nome original. Sem substituir.",
            Tool::SaveAll => b"Prefixo-1.txt a Prefixo-4.txt. Preparar nao escreve.",
            Tool::Transfers => b"Continuar inicia a fila; pausas atuam entre operacoes.",
            _ => b"Texto completo ate 1024 bytes; hexadecimal admite prefixos.",
        });
    controls::name_label(p, 128, 448, message, 544, t.palette.muted, paper);
    controls::button(p, t, BACK, b"Voltar / Esc", false);
    controls::button(p, t, AUX, b"Biblioteca", false);
    controls::button(p, t, SECOND, b"Operacoes", false);
    controls::button(
        p,
        t,
        RUN,
        match tool {
            Tool::OpenWith => b"Abrir",
            Tool::RecentDocuments => b"Reler ficheiro",
            Tool::Transfers => b"Iniciar",
            _ => b"Preparar",
        },
        false,
    );
}
