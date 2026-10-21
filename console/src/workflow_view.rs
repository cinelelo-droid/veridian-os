//! Shared read-only renderer for workflow snapshots; role-based themes and clipped output.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workflow_suite::{ACTIONS, AUX},
    workspace::Workspace,
};
fn label(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], width: usize) {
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
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.workflows;
    let out = &w.workbench.scratch;
    if matches!(tool, Tool::Pattern | Tool::TemplateFill) {
        crate::input_field::paint(p, t, FIELD, &s.input, true);
    } else {
        label(
            p,
            t,
            128,
            174,
            match tool {
                Tool::Chart => b"CSV: nome,inteiro. Setas percorrem todas as barras.",
                Tool::Report => crate::table_report::FORMATS[s.format],
                _ => b"ASCII: contagens exatas; leitura estimada a 200 palavras/min.",
            },
            544,
        );
    }
    if s.ready && tool == Tool::Chart {
        for i in s.top..(s.top + 8).min(s.chart.len) {
            let y = 218 + (i - s.top) * 22;
            label(p, t, 136, y, s.chart.label(i, out), 124);
            let width = s.chart.width(i);
            let negative = s.chart.values[i] < 0;
            canvas::rect(p, 396, y, 1, 18, Paint::Solid(t.palette.muted));
            canvas::rect(
                p,
                if negative { 396 - width } else { 397 },
                y + 4,
                width,
                10,
                Paint::Solid(if negative {
                    t.palette.muted
                } else {
                    t.palette.accent
                }),
            );
            let mut digits = [0; 21];
            label(
                p,
                t,
                532,
                y,
                crate::calculator::number(s.chart.values[i], &mut digits),
                140,
            );
        }
    } else if s.ready {
        for (i, line) in out
            .value()
            .split(|&b| b == b'\n')
            .skip(s.top)
            .take(8)
            .enumerate()
        {
            let y = 218 + i * 22;
            if tool == Tool::Pattern && i + s.top == s.selected && s.selected < s.hits.len {
                controls::button(p, t, crate::layout::Rect::new(128, y, 544, 21), b"", true);
                controls::name_label(
                    p,
                    136,
                    y + 2,
                    line,
                    528,
                    t.palette.paper,
                    Paint::Solid(t.palette.accent),
                );
            } else {
                label(p, t, 136, y, line, 528);
            }
        }
    } else {
        label(
            p,
            t,
            128,
            232,
            match tool {
                Tool::Pattern => b"? = um byte; * = varios; \\ cita o proximo. Enter prepara.",
                Tool::TemplateFill => b"Nota: Ola {{nome}}. Campo: nome=Ada;cidade=Porto",
                Tool::Report => b"CSV capturado com virgulas. Transpor troca linhas e colunas.",
                Tool::Chart => {
                    b"Primeira linha e cabecalho. Valores inteiros, positivos e negativos."
                }
                _ => b"Palavras ASCII alfanumericas. Frequencias sem distinguir caixa.",
            },
            544,
        );
        label(
            p,
            t,
            128,
            266,
            b"Pre-visualizar preserva a origem. Nova nota exporta o resultado.",
            544,
        );
    }
    let names: [&[u8]; 4] = match tool {
        Tool::Chart => [
            if s.first {
                b"Cabecalho: sim"
            } else {
                b"Cabecalho: nao"
            },
            if s.separator == b',' {
                b"Separador: ,"
            } else {
                b"Separador: ;"
            },
            b"Preparar",
            b"Copiar",
        ],
        Tool::Pattern => [
            if s.first { b"Contem" } else { b"Linha inteira" },
            if s.second {
                b"Ignorar caixa"
            } else {
                b"Caixa exata"
            },
            b"Pesquisar",
            b"Copiar",
        ],
        Tool::TemplateFill => [b"Limpar campos", b"Exemplo", b"Preparar", b"Copiar"],
        Tool::Report => [
            b"Mudar formato",
            if s.first {
                b"Transpor: sim"
            } else {
                b"Transpor: nao"
            },
            b"Preparar",
            b"Copiar",
        ],
        _ => [b"", b"", b"Analisar", b"Copiar"],
    };
    for (i, name) in names.iter().enumerate() {
        if !name.is_empty() {
            controls::button(p, t, ACTIONS[i], name, false);
        }
    }
    controls::button(p, t, BACK, b"Voltar", false);
    controls::button(p, t, AUX, b"Nova nota", false);
    controls::button(p, t, SECOND, b"Reler nota", false);
    controls::button(
        p,
        t,
        RUN,
        match tool {
            Tool::Pattern => b"Ir a linha",
            Tool::TemplateFill | Tool::Report => b"Aplicar",
            _ => b"Preparar",
        },
        false,
    );
    if let Some(status) = w.workbench.status {
        label(p, t, 128, 445, status.as_bytes(), 544);
    }
}
