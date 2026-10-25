//! Shared palette renderer for the file-discovery suite. No requests or mutations.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    file_discovery::{self as suite, ACTIONS, AUX, PAGE},
    file_index::{self as model, ROOTS},
    theme::Theme,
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
    let _ = crate::file_inventory::number(n, &mut |b| {
        text(p, t, x, y, b, selected, 128);
        Ok(())
    });
}
#[inline(never)]
fn summary(w: &Workspace, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.discovery;
    let all = model::totals(&s.index, s.input.value(), s.scope, None);
    match all {
        Err(e) => text(p, t, 136, 248, e.as_bytes(), false, 528),
        Ok(all) => {
            text(p, t, 128, 244, b"Ficheiros", false, 120);
            number(p, t, 248, 244, all.files, false);
            text(p, t, 360, 244, b"Bytes observados", false, 200);
            number(p, t, 552, 244, all.bytes, false);
            if w.workbench.selected == 0 {
                for (i, root) in ROOTS.into_iter().enumerate() {
                    let y = 284 + i * 46;
                    text(p, t, 136, y, root.path().as_bytes(), false, 80);
                    if !s.index.current[i].ready {
                        text(p, t, 232, y, b"Por consultar", false, 400);
                    } else if model::scope(root, s.scope) {
                        if let Ok(v) = model::totals(&s.index, s.input.value(), i as u8 + 1, None) {
                            number(p, t, 232, y, v.files, false);
                            text(p, t, 340, y, b"ficheiros", false, 120);
                            number(p, t, 456, y, v.bytes, false);
                            text(p, t, 588, y, b"bytes", false, 80);
                        }
                    } else {
                        text(p, t, 232, y, b"Fora do ambito", false, 400);
                    }
                }
            } else {
                for i in 0..5 {
                    let y = 274 + i * 24;
                    let Ok(v) = model::totals(&s.index, s.input.value(), s.scope, Some(i)) else {
                        continue;
                    };
                    text(p, t, 136, y, model::CATEGORIES[i], false, 180);
                    number(p, t, 320, y, v.files + v.directories, false);
                    number(p, t, 380, y, v.bytes, false);
                    canvas::rect(p, 536, y + 4, 128, 8, Paint::Solid(t.palette.menu));
                    canvas::rect(
                        p,
                        536,
                        y + 4,
                        model::bar(v.bytes, all.bytes) / 2,
                        8,
                        Paint::Solid(t.palette.accent),
                    );
                }
            }
        }
    }
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.discovery;
    if tool == Tool::SavedFileSearch {
        crate::input_field::paint(p, t, FIELD, &s.name, !s.field);
        crate::input_field::paint(p, t, suite::QUERY, &s.input, s.field);
        text(p, t, 128, 386, b"Ambito do filtro:", false, 180);
        text(
            p,
            t,
            320,
            386,
            [b"Todos".as_slice(), b"Disco", b"RAM"][s.scope as usize],
            false,
            220,
        );
    } else {
        crate::input_field::paint(p, t, FIELD, &s.input, true);
        text(p, t, 128, 208, b"Disco #", false, 90);
        if s.index.current[0].ready {
            number(p, t, 208, 208, s.index.current[0].sequence, false);
        } else {
            text(p, t, 208, 208, b"?", false, 80);
        }
        text(p, t, 312, 208, b"RAM #", false, 80);
        if s.index.current[1].ready {
            number(p, t, 384, 208, s.index.current[1].sequence, false);
        } else {
            text(p, t, 384, 208, b"?", false, 80);
        }
        text(
            p,
            t,
            480,
            208,
            [b"Todos".as_slice(), b"Disco", b"RAM"][s.scope as usize],
            false,
            180,
        );
    }
    if tool == Tool::StorageSummary {
        summary(w, p, t);
    } else if tool == Tool::FileInventory {
        if s.planned.is_some() {
            for (i, line) in w
                .workbench
                .scratch
                .value()
                .split(|b| *b == b'\n')
                .take(8)
                .enumerate()
            {
                text(p, t, 136, 232 + i * 18, line, false, 528);
            }
        } else {
            for (i, label) in crate::file_inventory::SCOPES.iter().enumerate() {
                let r = crate::layout::Rect::new(128, 240 + i * 34, 544, 30);
                let selected = s.report_scope == i;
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
                text(p, t, 136, r.y + 6, label, selected, 528);
            }
        }
        text(p, t, 128, 386, b"Pagina", false, 100);
        number(p, t, 208, 386, s.page as u64 + 1, false);
    } else {
        for visual in 0..PAGE {
            let at = w.workbench.top + visual;
            if at >= suite::count(w, tool) {
                break;
            }
            let r = suite::row(visual);
            let selected = match tool {
                Tool::FileIndex => s
                    .index
                    .at(s.input.value(), s.scope, at)
                    .is_some_and(|(_, e)| Some(e.id) == s.selected),
                Tool::SavedFileSearch => {
                    s.searches.entries[at].is_some_and(|e| Some(e.id) == s.selected)
                }
                _ => at == w.workbench.selected,
            };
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
            if tool == Tool::FileIndex {
                let (root, e) = s.index.at(s.input.value(), s.scope, at).unwrap();
                text(p, t, 136, r.y + 6, e.row.name(), selected, 360);
                text(p, t, 536, r.y + 6, root.path().as_bytes(), selected, 120);
                text(
                    p,
                    t,
                    136,
                    r.y + 24,
                    if e.row.directory {
                        b"Diretorio"
                    } else if e.row.executable {
                        b"Executavel"
                    } else {
                        b"Ficheiro"
                    },
                    selected,
                    240,
                );
                number(p, t, 400, r.y + 24, e.row.size, selected);
                text(p, t, 560, r.y + 24, b"bytes", selected, 100);
            } else if tool == Tool::SavedFileSearch {
                let e = s.searches.entries[at].unwrap();
                text(p, t, 136, r.y + 6, e.name.value(), selected, 360);
                text(
                    p,
                    t,
                    536,
                    r.y + 6,
                    [b"Todos".as_slice(), b"Disco", b"RAM"][e.scope as usize],
                    selected,
                    120,
                );
                text(p, t, 136, r.y + 24, e.query.value(), selected, 520);
            } else {
                let d = s.index.delta(s.input.value(), s.scope, at).unwrap();
                text(
                    p,
                    t,
                    136,
                    r.y + 6,
                    crate::recent_documents::name(&d.place.name),
                    selected,
                    320,
                );
                text(p, t, 472, r.y + 6, model::delta_name(d.kind), selected, 190);
                text(
                    p,
                    t,
                    136,
                    r.y + 24,
                    d.place.root.path().as_bytes(),
                    selected,
                    90,
                );
                if d.before_flags == 0 {
                    text(p, t, 248, r.y + 24, b"-", selected, 32);
                } else {
                    number(p, t, 248, r.y + 24, d.before, selected);
                }
                text(p, t, 376, r.y + 24, b">", selected, 16);
                if d.after_flags == 0 {
                    text(p, t, 412, r.y + 24, b"-", selected, 32);
                } else {
                    number(p, t, 412, r.y + 24, d.after, selected);
                }
                text(p, t, 560, r.y + 24, b"bytes", selected, 100);
            }
        }
        if suite::count(w, tool) == 0 {
            text(
                p,
                t,
                136,
                248,
                if tool == Tool::DirectoryCompare && s.compared.is_none() {
                    b"Fixa a base, atualiza as listagens e compara."
                } else {
                    b"Sem resultados nas listagens observadas."
                },
                false,
                528,
            );
        }
    }
    let labels: [&[u8]; 4] = match tool {
        Tool::FileIndex => [
            b"Atualizar Disco",
            b"Atualizar RAM",
            b"Abrir ficheiro",
            b"Guardar filtro",
        ],
        Tool::SavedFileSearch => [
            b"Abrir pesquisa",
            b"Guardar nova",
            b"Carregar edicao",
            b"Retirar",
        ],
        Tool::DirectoryCompare => [b"Fixar base", b"Comparar", b"Limpar base", b"Inventario"],
        Tool::StorageSummary => [
            b"Atualizar Disco",
            b"Atualizar RAM",
            b"Mudar vista",
            b"Inventario",
        ],
        _ => [b"Preparar", b"Nova nota", b"Pagina ant.", b"Pagina seg."],
    };
    for (i, label) in labels.iter().enumerate() {
        controls::button(p, t, ACTIONS[i], label, false);
    }
    let status = if w.files.loading {
        "A consultar; ultimas listagens conservadas."
    } else if s.index.errors.iter().any(Option::is_some) {
        "Falha na consulta; ultima listagem valida conservada."
    } else if let Some(e) = w.workbench.status {
        e
    } else if s.index.ready() & (if s.scope == 0 { 3 } else { 1 << (s.scope - 1) })
        != (if s.scope == 0 { 3 } else { 1 << (s.scope - 1) })
    {
        "Localizacao por consultar; usa Atualizar Disco ou RAM."
    } else {
        "Leituras separadas; metadados, sem verificar conteudo ou espaco livre."
    };
    text(p, t, 128, 444, status.as_bytes(), false, 544);
    controls::button(p, t, BACK, b"Catalogo", false);
    controls::button(p, t, AUX, b"Limpar filtro", false);
    controls::button(p, t, SECOND, b"Mudar ambito", false);
    controls::button(
        p,
        t,
        RUN,
        match tool {
            Tool::FileIndex => b"Alteracoes",
            Tool::SavedFileSearch => b"Guardar alter.",
            Tool::DirectoryCompare => b"Resumo",
            Tool::StorageSummary => b"Inventario",
            _ => b"Indice",
        },
        false,
    );
}
