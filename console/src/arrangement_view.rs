//! Shared theme painter for view organisation. No state changes or I/O.
use crate::{
    actions,
    arrangement_suite::{self as suite, ACTIONS, AUX, PAGE},
    canvas::{self, Paint, Pixels},
    controls,
    theme::Theme,
    view_arrangement::{self as model, Map},
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
fn text(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], selected: bool, width: usize) {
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
fn number(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, n: u64, selected: bool) {
    let mut b = [0; 20];
    let mut at = 20;
    let mut n = n;
    loop {
        at -= 1;
        b[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    text(p, t, x, y, &b[at..], selected, 80);
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.arrange;
    crate::input_field::paint(p, t, FIELD, &s.input, true);
    text(
        p,
        t,
        128,
        208,
        if s.plan.is_some() {
            b"Plano preparado"
        } else {
            b"Disposicao atual"
        },
        false,
        220,
    );
    text(p, t, 360, 208, b"Espaco:", false, 80);
    number(p, t, 424, 208, w.session.space as u64 + 1, false);
    if tool == Tool::MoveViews {
        text(p, t, 480, 208, b"Destino:", false, 80);
        number(p, t, 556, 208, s.destination as u64 + 1, false);
    } else {
        text(p, t, 480, 208, b"Marcadas:", false, 100);
        number(p, t, 576, 208, s.mask.count_ones() as u64, false);
    }
    if tool == Tool::LayoutExchange && s.plan.is_none() {
        if w.workbench.scratch.len == 0 {
            text(
                p,
                t,
                136,
                244,
                b"Exporta o ambiente ou valida a nota ativa.",
                false,
                520,
            );
        }
        for (i, line) in w
            .workbench
            .scratch
            .value()
            .split(|c| *c == b'\n')
            .take(8)
            .enumerate()
        {
            text(p, t, 136, 232 + i * 18, line, false, 528);
        }
    } else if tool == Tool::LayoutHistory && s.plan.is_none() {
        for (row, at) in (0..s.history.len).rev().take(4).enumerate() {
            let r = s.history.entries[at].unwrap();
            let y = 232 + row * 40;
            canvas::rect(p, 128, y, 544, 36, Paint::Solid(t.palette.paper));
            number(p, t, 136, y + 6, r.id, false);
            text(
                p,
                t,
                224,
                y + 6,
                crate::arrangement_history::label(r.kind),
                false,
                400,
            );
            text(
                p,
                t,
                136,
                y + 24,
                if at < s.history.cursor {
                    b"Aplicada"
                } else {
                    b"Por refazer"
                },
                false,
                400,
            );
        }
        if s.history.len == 0 {
            text(
                p,
                t,
                136,
                244,
                b"Ainda nao ha alteracoes feitas nestas ferramentas.",
                false,
                528,
            );
        }
    } else {
        let before = model::current(&w.session);
        let after = s.plan.map(|p| Map::capture(&p.after)).unwrap_or(before);
        for row in 0..PAGE {
            let Some(app) = suite::at(w, w.workbench.top + row) else {
                continue;
            };
            let i = model::index(app);
            let r = suite::row(row);
            let selected = s.selected == Some(app);
            controls::button(p, t, r, b"", selected);
            if !selected {
                canvas::rect(
                    p,
                    r.x + 2,
                    r.y + 2,
                    r.width - 4,
                    r.height - 4,
                    Paint::Solid(t.palette.paper),
                );
            }
            text(
                p,
                t,
                472,
                r.y + 6,
                if after.expanded & (1 << i) != 0 {
                    b"Expandida"
                } else {
                    b"Normal"
                },
                selected,
                110,
            );
            text(p, t, 136, r.y + 6, actions::title(app as u8), selected, 260);
            text(
                p,
                t,
                340,
                r.y + 6,
                model::state(after.states[i]),
                selected,
                210,
            );
            text(
                p,
                t,
                608,
                r.y + 6,
                if s.mask & (1 << i) != 0 {
                    b"[x]"
                } else {
                    b"[ ]"
                },
                selected,
                48,
            );
            if s.plan.is_some() {
                text(p, t, 520, r.y + 24, b"E", selected, 16);
                number(p, t, 536, r.y + 24, before.homes[i] as u64 + 1, selected);
                text(p, t, 560, r.y + 24, b">", selected, 16);
                number(p, t, 580, r.y + 24, after.homes[i] as u64 + 1, selected);
                text(
                    p,
                    t,
                    136,
                    r.y + 24,
                    model::state(before.states[i]),
                    selected,
                    180,
                );
                text(p, t, 308, r.y + 24, b">", selected, 16);
                text(
                    p,
                    t,
                    332,
                    r.y + 24,
                    model::state(after.states[i]),
                    selected,
                    190,
                );
            } else {
                text(p, t, 136, r.y + 24, b"Espaco", selected, 80);
                number(p, t, 204, r.y + 24, after.homes[i] as u64 + 1, selected);
                text(
                    p,
                    t,
                    280,
                    r.y + 24,
                    if after.expanded & (1 << i) != 0 {
                        b"Expandida"
                    } else {
                        b"Normal"
                    },
                    selected,
                    200,
                );
            }
        }
        if suite::count(w) == 0 {
            text(p, t, 136, 244, b"Sem vistas neste filtro.", false, 528);
        }
        if s.plan.is_some() {
            text(p, t, 128, 386, b"Vistas alteradas:", false, 180);
            number(p, t, 308, 386, before.changes(&after) as u64, false);
        }
    }
    let labels: [&[u8]; 4] = match tool {
        Tool::ViewManager => [b"Abrir vista", b"Minimizar", b"Expandir", b"Restaurar"],
        Tool::MoveViews => [
            b"Preparar",
            b"Marcar / Espaco",
            b"Destino seguinte",
            b"Desmarcar",
        ],
        Tool::FocusViews => [
            b"Preparar foco",
            b"Marcar / Espaco",
            b"Todas locais",
            b"Desmarcar",
        ],
        Tool::LayoutHistory => [
            b"Prever desfazer",
            b"Aplicar plano",
            b"Prever refazer",
            b"Limpar",
        ],
        _ => [
            b"Exportar nota",
            b"Validar nota",
            b"Aplicar import.",
            b"Limpar previa",
        ],
    };
    for (i, label) in labels.iter().enumerate() {
        controls::button(p, t, ACTIONS[i], label, false);
    }
    text(
        p,
        t,
        128,
        444,
        w.workbench
            .status
            .unwrap_or("Organizacao na sessao; conteudos das aplicacoes preservados.")
            .as_bytes(),
        false,
        544,
    );
    controls::button(p, t, BACK, b"Catalogo", false);
    controls::button(p, t, AUX, b"Limpar filtro", false);
    controls::button(
        p,
        t,
        SECOND,
        if tool == Tool::LayoutHistory {
            b"Portatil"
        } else {
            b"Historico"
        },
        false,
    );
    controls::button(p, t, RUN, b"Aplicar plano", false);
}
