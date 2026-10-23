//! Shared theme roles and bounded previews for desktop customization.
use crate::{
    canvas::{self, Paint, Pixels},
    controls, desktop_style,
    personalization::{self as model, ACTIONS, AUX, PAGE, ROLES, WALL_ROLES},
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
pub fn control_value(w: &Workspace, i: usize) -> &'static [u8] {
    match i {
        0 => crate::theme::THEMES[w.preferences.theme_index % crate::theme::THEMES.len()].name,
        1 => crate::appearance::label(w.preferences.accent),
        2 => {
            if w.preferences.access.contrast {
                b"Ligado"
            } else {
                b"Desligado"
            }
        }
        3 => {
            if w.preferences.access.caret {
                b"Ligado"
            } else {
                b"Desligado"
            }
        }
        4 => {
            if w.activity.quiet {
                b"Ligado"
            } else {
                b"Desligado"
            }
        }
        5 => desktop_style::WALL_NAMES[w.personal.live.wallpaper as usize],
        _ => {
            if w.personal.live.custom_theme {
                b"Ligado"
            } else {
                b"Desligado"
            }
        }
    }
}
#[inline(never)]
fn list(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.personal;
    for v in 0..PAGE {
        let at = w.workbench.top + v;
        if at >= model::count(tool) {
            break;
        }
        let area = model::row(v);
        let selected = at == w.workbench.selected;
        controls::button(p, t, area, b"", selected);
        let title = match tool {
            Tool::Wallpaper => desktop_style::WALL_NAMES[at],
            Tool::Dock => crate::actions::title(s.draft.dock.order[at]),
            Tool::ThemeEditor => ROLES[at],
            Tool::ControlCentre => model::CONTROL_NAMES[at],
            _ => [
                b"Fundo" as &[u8],
                b"Tema pessoal",
                b"Ordem e visibilidade do Dock",
                b"Origem da captura",
            ][at],
        };
        line(p, t, 136, area.y + 10, title, selected, 310);
        match tool {
            Tool::Wallpaper => {
                if s.draft.wallpaper as usize == at {
                    line(p, t, 490, area.y + 10, b"Rascunho", selected, 170);
                } else if s.live.wallpaper as usize == at {
                    line(p, t, 490, area.y + 10, b"Atual", selected, 170);
                }
            }
            Tool::Dock => line(
                p,
                t,
                490,
                area.y + 10,
                if s.draft.dock.shown(s.draft.dock.order[at]) {
                    b"Visivel"
                } else {
                    b"Oculto"
                },
                selected,
                170,
            ),
            Tool::ThemeEditor => {
                line(
                    p,
                    t,
                    530,
                    area.y + 10,
                    &desktop_style::hex_text(s.draft.colours[at]),
                    selected,
                    128,
                );
                canvas::rect(
                    p,
                    494,
                    area.y + 8,
                    24,
                    20,
                    Paint::Solid(s.draft.colours[at]),
                );
            }
            Tool::ControlCentre => {
                line(p, t, 490, area.y + 10, control_value(w, at), selected, 170)
            }
            _ => {
                if let Some(candidate) = s.imported {
                    match at {
                        0 => line(
                            p,
                            t,
                            490,
                            area.y + 10,
                            desktop_style::WALL_NAMES[candidate.wallpaper as usize],
                            selected,
                            170,
                        ),
                        1 => line(
                            p,
                            t,
                            490,
                            area.y + 10,
                            if candidate.custom_theme {
                                b"Pessoal"
                            } else {
                                b"Do sistema"
                            },
                            selected,
                            170,
                        ),
                        2 => {
                            let mut ids = [b' '; 13];
                            for (i, id) in candidate.dock.ids().iter().enumerate() {
                                ids[i * 2] = b"0123456789ABCDEF"[*id as usize];
                            }
                            line(p, t, 490, area.y + 10, &ids, selected, 170);
                        }
                        _ => line(p, t, 490, area.y + 10, b"Nota validada", selected, 170),
                    }
                } else {
                    line(p, t, 490, area.y + 10, b"Sem captura", selected, 170);
                }
            }
        }
    }
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.personal;
    if matches!(tool, Tool::Wallpaper | Tool::ThemeEditor) {
        crate::input_field::paint(p, t, FIELD, &s.input, true);
        canvas::label(
            p,
            236,
            172,
            if tool == Tool::Wallpaper {
                WALL_ROLES[s.wall_role]
            } else {
                ROLES[w.workbench.selected.min(3)]
            },
            crate::fonts::UI,
            t.palette.paper,
            Paint::Solid(t.palette.accent),
        );
    } else {
        controls::button(p, t, FIELD, b"", false);
        line(
            p,
            t,
            136,
            172,
            if tool == Tool::ControlCentre {
                b"Enter ou Espaco alterna o controlo escolhido."
            } else if tool == Tool::Dock {
                b"Setas escolhem. Espaco mostra ou oculta."
            } else {
                b"Valida a nota ativa; aplicar exige a mesma revisao."
            },
            false,
            520,
        );
    }
    list(w, tool, p, t);
    if tool == Tool::Wallpaper {
        // Sample the same wallpaper function in desktop coordinates, without an image buffer.
        let wall = s.draft.wall(t.wallpaper);
        for y in 0..24 {
            for x in 0..544 {
                p.pixel(128 + x, 378 + y, wall.at(x * 800 / 544, y * 600 / 24));
            }
        }
    } else if tool == Tool::ThemeEditor {
        canvas::rect(p, 128, 378, 544, 24, Paint::Solid(s.draft.colours[0]));
        canvas::label(
            p,
            136,
            382,
            b"Pre-visualizacao: texto",
            crate::fonts::UI,
            s.draft.colours[1],
            Paint::Solid(s.draft.colours[0]),
        );
        canvas::label(
            p,
            318,
            382,
            b"Realce",
            crate::fonts::UI,
            s.draft.colours[2],
            Paint::Solid(s.draft.colours[0]),
        );
        canvas::label(
            p,
            404,
            382,
            b"Texto secundario",
            crate::fonts::UI,
            s.draft.colours[3],
            Paint::Solid(s.draft.colours[0]),
        );
    } else {
        controls::text(
            p,
            t,
            128,
            382,
            if s.draft != s.live {
                b"Ha alteracoes no rascunho; Aplicar confirma."
            } else {
                b"Definicoes da sessao; exporta para uma nota."
            },
            true,
        );
    }
    let labels: [&[u8]; 4] = match tool {
        Tool::Wallpaper => [b"Usar fundo", b"Cor RGB", b"Proxima cor", b"Do tema"],
        Tool::Dock => [b"Mostrar/ocultar", b"Esquerda", b"Direita", b"Padrao"],
        Tool::ThemeEditor => [b"Cor RGB", b"Ativar tema", b"Tema base", b"Padrao"],
        Tool::ControlCentre => [b"Fundos", b"Dock", b"Editor de tema", b"Configuracao"],
        _ => [
            b"Exportar nota",
            b"Validar nota",
            b"Aplicar import.",
            b"Limpar captura",
        ],
    };
    for (i, label) in labels.iter().enumerate() {
        controls::button(p, t, ACTIONS[i], label, false);
    }
    if let Some(status) = w.workbench.status {
        controls::name_label(
            p,
            128,
            444,
            status.as_bytes(),
            544,
            t.palette.ink,
            Paint::Solid(t.palette.paper),
        );
    }
    controls::button(p, t, BACK, b"Catalogo", false);
    controls::button(p, t, AUX, b"Cancelar rasc.", false);
    controls::button(p, t, SECOND, b"Repor anterior", false);
    controls::button(
        p,
        t,
        RUN,
        if tool == Tool::ControlCentre {
            b"Alternar"
        } else if tool == Tool::StyleExchange {
            if s.imported.is_some() {
                b"Aplicar import."
            } else {
                b"Validar nota"
            }
        } else {
            b"Aplicar"
        },
        false,
    );
}
