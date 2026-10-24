//! Read-only process diagnostic presentation; no refresh or report side effects.
use crate::{
    canvas::{Paint, Pixels},
    controls, process_compare as cmp,
    process_suite::{self as suite, ACTIONS, AUX, PAGE},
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
    selected: bool,
    inside: bool,
    width: usize,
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
        } else if inside {
            t.palette.menu
        } else {
            t.palette.paper
        }),
    );
}
fn num(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, n: u64, selected: bool, inside: bool) {
    let _ = crate::process_report::number(n, &mut |b| {
        label(p, t, x, y, b, selected, inside, 100);
        Ok(())
    });
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.process;
    let j = &s.journal;
    crate::input_field::paint(p, t, FIELD, &s.input, true);
    controls::text(p, t, 128, 208, b"Captura PM (us):", true);
    num(p, t, 260, 208, j.last.observed_us, false, false);
    if tool == Tool::ProcessCompare && j.base_ready {
        controls::text(p, t, 432, 208, b"Base:", true);
        num(p, t, 488, 208, j.base.observed_us, false, false);
    } else if tool == Tool::ProcessWatch {
        controls::text(p, t, 432, 208, b"Alertas:", true);
        num(p, t, 504, 208, j.alerts() as u64, false, false);
    } else {
        controls::text(p, t, 432, 208, b"Processos:", true);
        num(p, t, 524, 208, j.last.len as u64, false, false);
    }
    if tool == Tool::ProcessReport && s.planned.is_some() {
        for (i, line) in w
            .workbench
            .scratch
            .value()
            .split(|b| *b == b'\n')
            .take(8)
            .enumerate()
        {
            label(p, t, 136, 232 + i * 18, line, false, false, 528);
        }
    } else if tool == Tool::ProcessInspect && s.detail {
        if let Some(r) = s.selected.and_then(|pid| cmp::by_pid(&j.last, pid)) {
            for (i, key) in [b"Nome" as &[u8], b"PID", b"Estado", b"Codigo"]
                .iter()
                .enumerate()
            {
                controls::text(p, t, 136, 242 + i * 32, key, true);
            }
            label(p, t, 280, 242, r.name(), false, false, 380);
            num(p, t, 280, 274, r.pid, false, false);
            label(p, t, 280, 306, r.state_name(), false, false, 360);
            num(p, t, 280, 338, u64::from(r.code), false, false);
            controls::text(
                p,
                t,
                136,
                374,
                b"Dados da captura indicada, sem comandos de controlo.",
                true,
            );
        } else {
            controls::text(
                p,
                t,
                136,
                252,
                b"O PID escolhido esta ausente; seleciona novamente.",
                true,
            );
        }
    } else {
        let count = suite::count(w, tool);
        if count == 0 {
            let message = match tool {
                Tool::ProcessCompare if !j.base_ready => {
                    b"Fixa uma referencia antes de comparar." as &[u8]
                }
                Tool::ProcessCompare if !suite::compared(w) => {
                    b"Compara novamente as capturas atuais."
                }
                Tool::ProcessCompare => b"Sem diferencas nesta comparacao.",
                Tool::ProcessWatch => b"Escolhe um PID no inspetor e usa Seguir PID.",
                Tool::ProcessEvents => b"Sem alteracoes entre capturas observadas.",
                _ if !j.ready => b"Atualizar consulta os processos no gestor nativo.",
                _ => b"Sem resultados neste filtro.",
            };
            label(p, t, 136, 252, message, false, false, 528);
        }
        for v in 0..PAGE {
            let at = w.workbench.top + v;
            if at >= count {
                break;
            }
            let r = suite::row(v);
            let selected = match tool {
                Tool::ProcessInspect => {
                    suite::process_at(w, at).is_some_and(|v| Some(v.pid) == s.selected)
                }
                Tool::ProcessCompare => {
                    suite::delta_at(w, at).is_some_and(|v| Some(v.pid) == s.selected)
                }
                Tool::ProcessWatch => {
                    suite::watch_at(w, at).is_some_and(|v| Some(v.id) == s.selected)
                }
                Tool::ProcessEvents => {
                    suite::event_at(w, at).is_some_and(|v| Some(v.sequence) == s.selected)
                }
                _ => at == w.workbench.selected,
            };
            controls::button(p, t, r, b"", selected);
            if tool == Tool::ProcessReport {
                label(
                    p,
                    t,
                    136,
                    r.y + 12,
                    crate::process_report::SCOPES[at],
                    selected,
                    true,
                    520,
                );
            } else if tool == Tool::ProcessInspect {
                let value = suite::process_at(w, at).unwrap();
                label(p, t, 136, r.y + 6, value.name(), selected, true, 410);
                num(p, t, 576, r.y + 6, value.pid, selected, true);
                label(p, t, 136, r.y + 24, value.state_name(), selected, true, 320);
                label(p, t, 472, r.y + 24, b"codigo", selected, true, 90);
                num(p, t, 576, r.y + 24, u64::from(value.code), selected, true);
            } else if tool == Tool::ProcessWatch {
                let value = suite::watch_at(w, at).unwrap();
                label(
                    p,
                    t,
                    136,
                    r.y + 6,
                    cmp::name(&value.name),
                    selected,
                    true,
                    410,
                );
                num(p, t, 576, r.y + 6, value.pid, selected, true);
                label(
                    p,
                    t,
                    136,
                    r.y + 24,
                    if value.present {
                        cmp::state(value.word)
                    } else {
                        b"Ausente"
                    },
                    selected,
                    true,
                    320,
                );
                label(
                    p,
                    t,
                    472,
                    r.y + 24,
                    if value.alert {
                        b"Alerta"
                    } else {
                        b"Sem alerta"
                    },
                    selected,
                    true,
                    180,
                );
            } else {
                let (d, event) = if tool == Tool::ProcessEvents {
                    let e = suite::event_at(w, at).unwrap();
                    (e.delta, Some(e.sequence))
                } else {
                    (suite::delta_at(w, at).unwrap(), None)
                };
                label(p, t, 136, r.y + 6, cmp::name(&d.name), selected, true, 340);
                if let Some(id) = event {
                    num(p, t, 472, r.y + 6, id, selected, true);
                }
                num(p, t, 576, r.y + 6, d.pid, selected, true);
                label(
                    p,
                    t,
                    136,
                    r.y + 24,
                    cmp::state(d.before),
                    selected,
                    true,
                    160,
                );
                label(p, t, 308, r.y + 24, b">", selected, true, 16);
                label(
                    p,
                    t,
                    332,
                    r.y + 24,
                    cmp::state(d.after),
                    selected,
                    true,
                    240,
                );
            }
        }
    }
    if tool == Tool::ProcessReport {
        controls::text(p, t, 128, 386, b"Pagina de relatorio:", true);
        num(p, t, 308, 386, s.page as u64 + 1, false, false);
    } else if tool == Tool::ProcessEvents {
        controls::text(p, t, 128, 386, b"Eventos expulsos:", true);
        num(p, t, 284, 386, j.dropped, false, false);
    }
    let labels: [&[u8]; 4] = match tool {
        Tool::ProcessInspect => [b"Atualizar", b"Seguir PID", b"Mudar filtro", b"Ficha/lista"],
        Tool::ProcessCompare => [b"Fixar base", b"Comparar", b"Acompanhados", b"Limpar base"],
        Tool::ProcessWatch => [b"Reconhecer", b"Retirar", b"Atualizar", b"Reconhecer todos"],
        Tool::ProcessEvents => [b"Atualizar", b"Ir PID", b"Exportar pag.", b"Limpar"],
        _ => [b"Preparar", b"Nova nota", b"Pagina ant.", b"Pagina seg."],
    };
    for (i, b) in labels.iter().enumerate() {
        controls::button(p, t, ACTIONS[i], b, false);
    }
    let message: &[u8] = if let Some(message) = w.workbench.status {
        message.as_bytes()
    } else if w.monitor.loading {
        b"A consultar; ultima captura conservada."
    } else if s.error.is_some() || w.monitor.error.is_some() {
        b"Atualizacao recusada; ultima captura conservada."
    } else {
        b"Capturas manuais; nao mede utilizacao de CPU ou memoria."
    };
    label(p, t, 128, 444, message, false, false, 544);
    controls::button(p, t, BACK, b"Catalogo", false);
    controls::button(p, t, AUX, b"Limpar filtro", false);
    controls::button(
        p,
        t,
        SECOND,
        if tool == Tool::ProcessWatch {
            b"Comparacao"
        } else if tool == Tool::ProcessReport {
            b"Historico"
        } else {
            b"Relatorios"
        },
        false,
    );
    controls::button(
        p,
        t,
        RUN,
        match tool {
            Tool::ProcessInspect => b"Ficha/lista",
            Tool::ProcessCompare => b"Comparar",
            Tool::ProcessWatch => b"Reconhecer",
            Tool::ProcessEvents => b"Ir PID",
            _ => b"Nova nota",
        },
        false,
    );
}
