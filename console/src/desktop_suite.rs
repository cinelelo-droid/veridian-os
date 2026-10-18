//! Five desktop workflows. All effects stay in Workspace; models own their storage.
use crate::{
    actions::App,
    controls,
    desktop_events::Event,
    keyboard::{Edit, Navigation},
    layout::Rect,
    workbench::{BACK, FIELD, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const AUX: Rect = Rect::new(262, 466, 124, 28);
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::Spaces | Tool::Profiles | Tool::Recovery | Tool::Table | Tool::FileCompare
    )
}
pub fn space_card(i: usize) -> Rect {
    Rect::new(128 + (i % 2) * 276, 208 + (i / 2) * 106, 268, 96)
}
pub fn profile_row(i: usize) -> Rect {
    Rect::new(128, 208 + i * 44, 174, 40)
}
pub fn recovery_row(i: usize) -> Rect {
    Rect::new(128, 208 + i * 54, 544, 50)
}
pub fn cell(row: usize, col: usize) -> Rect {
    Rect::new(160 + col * 128, 234 + row * 28, 126, 26)
}
pub const PROFILE_SETTINGS: [Rect; 5] = [
    Rect::new(324, 208, 348, 38),
    Rect::new(324, 252, 348, 38),
    Rect::new(324, 296, 348, 38),
    Rect::new(324, 340, 348, 38),
    Rect::new(324, 384, 348, 38),
];
pub const TABLE_ACTIONS: [Rect; 4] = [
    Rect::new(128, 410, 124, 28),
    Rect::new(262, 410, 124, 28),
    Rect::new(394, 410, 144, 28),
    Rect::new(548, 410, 124, 28),
];
pub const TABLE_ADD: [Rect; 3] = [
    Rect::new(262, 466, 84, 28),
    Rect::new(354, 466, 84, 28),
    Rect::new(446, 466, 84, 28),
];
pub fn activate(w: &mut Workspace, t: Tool) {
    if t == Tool::FileCompare
        && (w.active != App::Files
            || w.files
                .preview
                .as_ref()
                .is_none_or(|p| p.loading || p.data.error.is_some() || !p.data.valid()))
    {
        w.workbench.status = Some("Abre um ficheiro em Ficheiros e espera pela leitura.");
        return;
    }
    if matches!(t, Tool::Recovery | Tool::Table) {
        let _ = w.open(App::Notes);
    }
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    w.workbench.selected = 0;
    w.workbench.top = 0;
    w.workbench.status = None;
    match t {
        Tool::Spaces => w.workbench.selected = w.session.space,
        Tool::Profiles => {
            w.profiles.initialize();
            w.profiles.select(w.profiles.selected);
        }
        Tool::Table => {
            w.workbench.status = w.table.load(&w.notes).err();
        }
        Tool::FileCompare => {
            let p = w.files.preview.as_ref().unwrap();
            w.workbench.status = w
                .comparison
                .capture(
                    crate::file_compare::Identity {
                        root: w.files.root,
                        name: p.name,
                    },
                    &p.data,
                )
                .err();
        }
        _ => {}
    }
}
fn outcome(w: &mut Workspace, r: Result<(), &'static str>, ok: &'static str) {
    w.workbench.status = Some(match r {
        Ok(()) => ok,
        Err(e) => e,
    });
}
fn chosen(i: usize, forward: bool, count: usize) -> usize {
    if forward {
        (i + 1).min(count.saturating_sub(1))
    } else {
        i.saturating_sub(1)
    }
}
fn switch_space(w: &mut Workspace) -> Command {
    if !w.session.switch_space(w.workbench.selected) {
        w.workbench.status = Some("Espaco indisponivel.");
        return Command::Paint;
    }
    w.workbench.open = false;
    w.pointer_capture = None;
    w.notes.tools.open = false;
    w.terminal_search = false;
    if let Some(app) = w.session.visible {
        return w.open(app);
    }
    Command::Paint
}
fn move_app(w: &mut Workspace) {
    let result = w
        .session
        .visible
        .is_some_and(|a| w.session.move_app(a, w.workbench.selected));
    if let Some(a) = w.session.visible {
        w.active = a;
    }
    w.workbench.status = Some(if result {
        "Vista movida; os dados da aplicacao foram preservados."
    } else {
        "Nao existe uma vista ativa para mover."
    });
}
fn apply_profile(w: &mut Workspace) -> Command {
    match w.profiles.draft.settings.apply(&mut w.preferences) {
        Ok(i) => {
            w.workbench.status = Some("Perfil aplicado a todas as aplicacoes.");
            Command::Theme(i)
        }
        Err(e) => {
            w.workbench.status = Some(e);
            Command::Paint
        }
    }
}
fn profile_setting(w: &mut Workspace, i: usize) {
    let s = &mut w.profiles.draft.settings;
    match i {
        0 => s.theme = (s.theme + 1) % crate::theme::THEMES.len(),
        1 => s.accent = (s.accent + 1) % crate::appearance::COUNT as u8,
        2 => s.access.contrast = !s.access.contrast,
        3 => s.access.caret = !s.access.caret,
        4 => w.profiles.use_current(&w.preferences),
        _ => {}
    }
}
fn checkpoint(w: &mut Workspace) {
    let result = w.notes.checkpoint();
    outcome(
        w,
        result,
        "Ponto guardado; independente de desfazer e da gravacao.",
    );
}
fn restore(w: &mut Workspace) {
    let result = w.notes.restore_checkpoint(w.workbench.selected);
    if result.is_ok() {
        w.workbench.open = false;
    }
    outcome(w, result, "Ponto recuperado numa nova nota.");
}
fn table_edit(w: &mut Workspace, action: usize) {
    if !w.table.ready && !matches!(action, 5 | 6) {
        w.workbench.status = Some("Carrega primeiro uma tabela valida.");
        return;
    }
    let result = match action {
        0 => w.table.grow(false),
        1 => w.table.grow(true),
        2 => w.table.sort(),
        3 => w.table.remove_row(),
        4 => {
            w.table.header = !w.table.header;
            Ok(())
        }
        5 => {
            w.table.table.separator = match w.table.table.separator {
                b',' => b';',
                b';' => b'\t',
                _ => b',',
            };
            Ok(())
        }
        6 => w.table.load(&w.notes),
        _ => w.table.apply(&mut w.notes),
    };
    if result.is_ok() && action <= 1 {
        if action == 0 {
            w.table.row = w.table.table.rows - 1;
        } else {
            w.table.col = w.table.table.cols - 1;
        }
        w.table.reveal();
    }
    outcome(
        w,
        result,
        if action == 7 {
            "Tabela aplicada na nota; Ctrl+Z desfaz numa etapa."
        } else {
            "Rascunho atualizado; Aplicar nota confirma as alteracoes."
        },
    );
}
fn comparison_refresh(w: &mut Workspace) {
    let result = match w.files.preview.as_ref() {
        Some(p) if !p.loading => w.comparison.capture(
            crate::file_compare::Identity {
                root: w.files.root,
                name: p.name,
            },
            &p.data,
        ),
        _ => Err("Abre um ficheiro e espera pela leitura."),
    };
    outcome(w, result, "Captura B atualizada; referencia A preservada.");
}
fn comparison_jump(w: &mut Workspace) {
    let Some(d) = w.comparison.difference(w.comparison.selected) else {
        w.workbench.status = Some("Sem diferenca capturada para visitar.");
        return;
    };
    let Some(p) = w.files.preview.as_mut() else {
        w.workbench.status = Some("Abre novamente o ficheiro B.");
        return;
    };
    let b = &w.comparison.right;
    if p.loading
        || p.data.error.is_some()
        || !p.data.valid()
        || p.name != b.identity.name
        || w.files.root != b.identity.root
        || p.data.len != b.data.len
        || p.data.total != b.data.total
        || p.data.bytes[..p.data.len] != b.data.bytes[..b.data.len]
        || d.right.is_none()
    {
        w.workbench.status = Some("A captura mudou ou o byte so existe em A; atualiza B.");
        return;
    }
    p.hex = true;
    p.page = d.offset / (crate::file_preview::HEX_WIDTH * crate::file_preview::LINES);
    w.workbench.open = false;
}
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    if e == Event::Key(27) {
        if t == Tool::Table && w.table.editing {
            w.table.editing = false;
            return Command::Paint;
        }
        w.workbench.show();
        return Command::Paint;
    }
    if matches!(e,Event::Click(x,y)if controls::contains(BACK,x,y)) {
        return handle(w, t, Event::Key(27));
    }
    match t {
        Tool::Spaces => match e {
            Event::Navigate(n) => {
                w.workbench.selected = chosen(
                    w.workbench.selected,
                    matches!(n, Navigation::Down | Navigation::PageDown),
                    4,
                );
                w.workbench.query.clear();
            }
            Event::Key(10 | 13) => return switch_space(w),
            Event::Key(b) => {
                w.workbench.query.key(b);
            }
            Event::Edit(k) => w.workbench.query.edit(k),
            Event::Click(x, y) => {
                if controls::contains(RUN, x, y) {
                    return switch_space(w);
                }
                if controls::contains(SECOND, x, y) {
                    move_app(w);
                } else if controls::contains(AUX, x, y) {
                    let r = w
                        .session
                        .rename_space(w.workbench.selected, w.workbench.query.value());
                    outcome(w, r, "Nome do espaco atualizado.");
                } else if let Some(i) = (0..4).find(|&i| controls::contains(space_card(i), x, y)) {
                    w.workbench.selected = i;
                    w.workbench.query.clear();
                }
            }
            _ => {}
        },
        Tool::Profiles => {
            if w.profiles.naming {
                match e {
                    Event::Key(9 | 10 | 13) => w.profiles.naming = false,
                    Event::Key(b) => {
                        if !w.profiles.draft.name.key(b) && matches!(b, 32..=126) {
                            w.workbench.status = Some("Nome do perfil: maximo de 24 caracteres.");
                        }
                    }
                    Event::Edit(k) => w.profiles.draft.name.edit(k),
                    _ => w.profiles.naming = false,
                }
                if !matches!(e, Event::Click(..)) {
                    return Command::Paint;
                }
            }
            match e {
                Event::Navigate(n) => {
                    w.profiles.select(chosen(
                        w.profiles.selected,
                        matches!(n, Navigation::Down | Navigation::PageDown),
                        4,
                    ));
                }
                Event::Key(9) => w.profiles.naming = true,
                Event::Key(10 | 13) => return apply_profile(w),
                Event::Key(b't' | b'T') => profile_setting(w, 0),
                Event::Key(b'c' | b'C') => profile_setting(w, 1),
                Event::Key(b'k' | b'K') => profile_setting(w, 2),
                Event::Key(b'b' | b'B') => profile_setting(w, 3),
                Event::Key(b'u' | b'U') => profile_setting(w, 4),
                Event::Key(b's' | b'S' | 19) => {
                    let r = w.profiles.save();
                    outcome(w, r, "Perfil guardado nesta sessao.");
                }
                Event::Click(x, y) => {
                    if controls::contains(FIELD, x, y) {
                        w.profiles.naming = true;
                    } else if controls::contains(RUN, x, y) {
                        return apply_profile(w);
                    } else if controls::contains(SECOND, x, y) {
                        let r = w.profiles.save();
                        outcome(w, r, "Perfil guardado nesta sessao.");
                    } else if controls::contains(AUX, x, y) {
                        w.profiles.reset();
                        w.workbench.status =
                            Some("Quatro perfis de origem repostos; aparencia atual preservada.");
                    } else if let Some(i) =
                        (0..4).find(|&i| controls::contains(profile_row(i), x, y))
                    {
                        w.profiles.select(i);
                    } else if let Some(i) = PROFILE_SETTINGS
                        .iter()
                        .position(|&r| controls::contains(r, x, y))
                    {
                        profile_setting(w, i);
                    }
                }
                _ => {}
            }
        }
        Tool::Recovery => match e {
            Event::Navigate(n) => {
                w.workbench.selected = chosen(
                    w.workbench.selected,
                    matches!(n, Navigation::Down | Navigation::PageDown),
                    w.notes.recovery.len,
                )
            }
            Event::Key(10 | 13) => restore(w),
            Event::Key(19) => checkpoint(w),
            Event::Key(4 | 127) => {
                w.notes.recovery.remove(w.workbench.selected);
                w.workbench.selected = w
                    .workbench
                    .selected
                    .min(w.notes.recovery.len.saturating_sub(1));
            }
            Event::Click(x, y) => {
                if controls::contains(RUN, x, y) {
                    restore(w);
                } else if controls::contains(AUX, x, y) {
                    checkpoint(w);
                    w.workbench.selected = 0;
                } else if controls::contains(SECOND, x, y) {
                    w.notes.recovery.remove(w.workbench.selected);
                    w.workbench.selected = w
                        .workbench
                        .selected
                        .min(w.notes.recovery.len.saturating_sub(1));
                } else if let Some(i) =
                    (0..w.notes.recovery.len).find(|&i| controls::contains(recovery_row(i), x, y))
                {
                    w.workbench.selected = i;
                }
            }
            _ => {}
        },
        Tool::Table => {
            if !w.table.ready && !matches!(e, Event::Click(..)) {
                return Command::Paint;
            }
            if w.table.editing {
                match e {
                    Event::Key(10 | 13) => {
                        let r = w.table.commit();
                        outcome(w, r, "Celula atualizada no rascunho.");
                        return Command::Paint;
                    }
                    Event::Key(9) => {
                        let r = w.table.commit();
                        if r.is_ok() {
                            w.table.col = (w.table.col + 1) % w.table.table.cols;
                            w.table.reveal();
                        }
                        outcome(w, r, "Celula atualizada no rascunho.");
                        return Command::Paint;
                    }
                    Event::Key(b) => {
                        if !w.table.input.key(b) && matches!(b, 32..=126) {
                            w.workbench.status = Some("Celula: maximo de 128 bytes.");
                        }
                        return Command::Paint;
                    }
                    Event::Edit(k) => {
                        w.table.input.edit(k);
                        return Command::Paint;
                    }
                    Event::Navigate(_) => return Command::Paint,
                    _ => {}
                }
            }
            match e {
                Event::Key(10 | 13) => w.table.begin(),
                Event::Key(19) => table_edit(w, 7),
                Event::Key(14) => table_edit(w, 0),
                Event::Key(11) => table_edit(w, 1),
                Event::Key(15) => table_edit(w, 2),
                Event::Key(9) => {
                    w.table.col = (w.table.col + 1) % w.table.table.cols;
                    w.table.reveal();
                }
                Event::Navigate(n) => {
                    let step = if matches!(n, Navigation::PageUp | Navigation::PageDown) {
                        6
                    } else {
                        1
                    };
                    w.table.row = if matches!(n, Navigation::Down | Navigation::PageDown) {
                        (w.table.row + step).min(w.table.table.rows - 1)
                    } else {
                        w.table.row.saturating_sub(step)
                    };
                    w.table.reveal();
                }
                Event::Edit(k) => {
                    w.table.col = match k {
                        Edit::Left => w.table.col.saturating_sub(1),
                        Edit::Right => (w.table.col + 1).min(w.table.table.cols - 1),
                        Edit::Home => 0,
                        Edit::End => w.table.table.cols - 1,
                    };
                    w.table.reveal();
                }
                Event::Click(x, y) => {
                    if controls::contains(RUN, x, y) {
                        table_edit(w, 7);
                    } else if let Some(i) =
                        TABLE_ADD.iter().position(|&r| controls::contains(r, x, y))
                    {
                        table_edit(w, i);
                    } else if let Some(i) = TABLE_ACTIONS
                        .iter()
                        .position(|&r| controls::contains(r, x, y))
                    {
                        table_edit(w, i + 3);
                    } else if controls::contains(FIELD, x, y) {
                        w.table.begin();
                    } else {
                        for r in 0..6 {
                            for c in 0..4 {
                                if controls::contains(cell(r, c), x, y)
                                    && w.table.top + r < w.table.table.rows
                                    && w.table.left + c < w.table.table.cols
                                {
                                    let result = w.table.commit();
                                    if result.is_ok() {
                                        w.table.row = w.table.top + r;
                                        w.table.col = w.table.left + c;
                                    }
                                    outcome(
                                        w,
                                        result,
                                        "Enter edita a celula; Aplicar nota confirma a tabela.",
                                    );
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Tool::FileCompare => match e {
            Event::Navigate(n) => {
                w.comparison.selected = chosen(
                    w.comparison.selected,
                    matches!(n, Navigation::Down | Navigation::PageDown),
                    w.comparison.visit(|_| {}),
                )
            }
            Event::Key(10 | 13) => comparison_jump(w),
            Event::Key(b'p' | b'P') => {
                let r = w.comparison.pin();
                outcome(w, r, "Captura atual fixada como referencia A.");
            }
            Event::Key(b'r' | b'R') => comparison_refresh(w),
            Event::Click(x, y) => {
                if controls::contains(RUN, x, y) {
                    comparison_jump(w);
                } else if controls::contains(AUX, x, y) {
                    let r = w.comparison.pin();
                    outcome(w, r, "Captura atual fixada como referencia A.");
                } else if controls::contains(SECOND, x, y) {
                    w.comparison.make_report();
                    let r = w.notes.copy_external(w.comparison.report.value());
                    outcome(w, r, "Relatorio copiado; sem alterar documentos.");
                } else if controls::contains(Rect::new(128, 410, 124, 28), x, y) {
                    comparison_refresh(w);
                } else if controls::contains(Rect::new(548, 410, 124, 28), x, y) {
                    w.comparison.clear();
                    w.workbench.status = Some("Capturas apagadas desta sessao.");
                } else if y >= 264 && y < 408 {
                    let i = w.comparison.selected / 6 * 6 + (y - 264) / 24;
                    if i < w.comparison.visit(|_| {}) {
                        w.comparison.selected = i;
                    }
                }
            }
            _ => {}
        },
        _ => {}
    }
    Command::Paint
}
pub use crate::desktop_suite_view::{paint, space_badge};
