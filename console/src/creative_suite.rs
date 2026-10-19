//! Typed event adapter for five bounded creative/data tools. No I/O or IPC.
pub use crate::productivity::{ACTIONS, AUX, VALUE};
use crate::{
    buffer::Buffer,
    controls,
    desktop_events::Event,
    keyboard::{Edit, Navigation},
    layout::Rect,
    workbench::{BACK, FIELD, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub struct Suite {
    pub studio: crate::pixel_studio::Studio,
    pub contacts: crate::contact_book::Book,
    pub sheet: crate::worksheet::Sheet,
    pub pipeline: crate::text_pipeline::Pipeline,
    pub digest: crate::data_digest::Digest,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            studio: crate::pixel_studio::Studio::new(),
            contacts: crate::contact_book::Book::new(),
            sheet: crate::worksheet::Sheet::new(),
            pipeline: crate::text_pipeline::Pipeline::new(),
            digest: crate::data_digest::Digest::new(),
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::Studio | Tool::Contacts | Tool::Worksheet | Tool::Transform | Tool::Digest
    )
}
pub fn pixel(i: usize) -> Rect {
    Rect::new(128 + i % 24 * 16, 208 + i / 24 * 16, 16, 16)
}
pub fn contact(i: usize) -> Rect {
    Rect::new(128, 208 + i * 24, 244, 22)
}
pub fn contact_field(i: usize) -> Rect {
    Rect::new(394, 216 + i * 50, 278, 30)
}
pub fn cell(i: usize) -> Rect {
    Rect::new(128 + i % 4 * 136, 214 + i / 4 * 44, 134, 42)
}
fn status(w: &mut Workspace, r: Result<(), &'static str>, ok: &'static str) {
    w.workbench.status = Some(r.err().unwrap_or(ok));
}
fn note(n: &mut crate::notes::Notes, b: &[u8]) -> Result<(), &'static str> {
    crate::document::Document::validate(b)?;
    if b.len() > 1024 {
        return Err("Resultado excede uma nota.");
    }
    n.new_tab().map_err(|e| e.message())?;
    n.apply_bytes(b, true)
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    if t == Tool::Transform {
        let _ = w.open(crate::actions::App::Notes);
    }
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    w.workbench.status = None;
    let r = match t {
        Tool::Studio => {
            w.creative.studio.anchor = None;
            w.creative.studio.armed = false;
            Ok(())
        }
        Tool::Contacts => {
            w.creative.contacts.armed = 0;
            Ok(())
        }
        Tool::Worksheet => {
            w.creative.sheet.armed = 0;
            Ok(())
        }
        Tool::Transform => w.creative.pipeline.load(&w.notes),
        Tool::Digest => {
            let d = &mut w.creative.digest;
            d.load(
                w.notes.document.text.value(),
                w.notes.document.text.len as u64,
                false,
            );
            Ok(())
        }
        _ => Ok(()),
    };
    if let Err(e) = r {
        w.workbench.status = Some(e);
    }
}
#[inline(never)]
fn action(w: &mut Workspace, t: Tool, i: usize) {
    let s = &mut w.creative;
    let r = match t {
        Tool::Studio => match i {
            0 => {
                s.studio.cycle();
                Ok(())
            }
            1 => s.studio.reverse(),
            2 => s.studio.clear(),
            _ => {
                s.studio.export();
                w.notes.copy_external(s.studio.output.value())
            }
        },
        Tool::Contacts => match i {
            0 => {
                s.contacts.fresh();
                Ok(())
            }
            1 => s.contacts.begin(),
            2 => s.contacts.remove(),
            _ => {
                let c = s
                    .contacts
                    .entries
                    .get(s.contacts.selected)
                    .filter(|_| s.contacts.matches(s.contacts.selected));
                if let Some(c) = c {
                    w.workbench.scratch.clear();
                    w.workbench.scratch.insert(c.name.value());
                    w.workbench.scratch.insert(b"\n");
                    w.workbench.scratch.insert(c.email.value());
                    w.workbench.scratch.insert(b"\n");
                    w.workbench.scratch.insert(c.phone.value());
                    w.notes.copy_external(w.workbench.scratch.value())
                } else {
                    Err("Seleciona um contacto visivel.")
                }
            }
        },
        Tool::Worksheet => match i {
            0 => {
                s.sheet.formulas = !s.sheet.formulas;
                Ok(())
            }
            1 => s.sheet.clear(),
            2 => {
                s.sheet.export(true);
                w.notes.copy_external(s.sheet.output.value())
            }
            _ => {
                s.sheet.export(false);
                w.notes.copy_external(s.sheet.output.value())
            }
        },
        Tool::Transform => match i {
            0 => {
                s.pipeline.case = s.pipeline.case.next();
                s.pipeline.invalidate();
                Ok(())
            }
            1 => {
                s.pipeline.numbered = !s.pipeline.numbered;
                s.pipeline.invalidate();
                Ok(())
            }
            2 => s.pipeline.prepare(),
            _ => {
                if s.pipeline.ready {
                    w.notes.copy_external(s.pipeline.output.value())
                } else {
                    Err("Prepara a pre-visualizacao antes de copiar.")
                }
            }
        },
        Tool::Digest => match i {
            0 => {
                s.digest.load(
                    w.notes.document.text.value(),
                    w.notes.document.text.len as u64,
                    false,
                );
                Ok(())
            }
            1 => {
                if let Some(p) = w
                    .files
                    .preview
                    .as_ref()
                    .filter(|p| !p.loading && p.data.error.is_none() && p.data.valid())
                {
                    s.digest
                        .load(&p.data.bytes[..p.data.len], p.data.total, true);
                    Ok(())
                } else {
                    Err("Abre um ficheiro em Ficheiros e espera pela leitura.")
                }
            }
            2 => w.notes.copy_external(s.digest.output.value()),
            _ => note(&mut w.notes, s.digest.output.value()),
        },
        _ => Ok(()),
    };
    status(w, r, "Operacao concluida. Dados apenas nesta sessao.");
}
#[inline(never)]
fn run(w: &mut Workspace, t: Tool) -> Command {
    let s = &mut w.creative;
    let r = match t {
        Tool::Studio => {
            let at = s.studio.cursor;
            s.studio.draw(at);
            Ok(())
        }
        Tool::Contacts => {
            if s.contacts.focus == 0 {
                s.contacts.begin()
            } else {
                s.contacts.save()
            }
        }
        Tool::Worksheet => {
            s.sheet.commit();
            Ok(())
        }
        Tool::Transform => s.pipeline.apply(&mut w.notes),
        Tool::Digest => s.digest.compare(),
        _ => Ok(()),
    };
    status(w, r, "Operacao concluida.");
    Command::Paint
}
#[inline(never)]
fn secondary(w: &mut Workspace, t: Tool) {
    let s = &mut w.creative;
    let r = match t {
        Tool::Studio => s.studio.import(w.notes.document.text.value()),
        Tool::Contacts => s.contacts.import(w.notes.document.text.value()),
        Tool::Worksheet => s.sheet.import(w.notes.document.text.value()),
        Tool::Transform => s.pipeline.load(&w.notes),
        Tool::Digest => {
            s.digest.expected.clear();
            s.digest.compared = None;
            Ok(())
        }
        _ => Ok(()),
    };
    status(w, r, "Origem carregada. A nota foi preservada.");
}
fn change<const N: usize>(b: &mut Buffer<N>, byte: Option<u8>, edit: Option<Edit>) -> bool {
    if let Some(k) = edit {
        b.edit(k);
    }
    byte.is_some_and(|k| b.key(k))
}
fn field(w: &mut Workspace, t: Tool, byte: Option<u8>, edit: Option<Edit>) {
    let s = &mut w.creative;
    match t {
        Tool::Contacts => {
            let c = &mut s.contacts;
            let before = c.query;
            if c.focus == 0 {
                change(&mut c.query, byte, edit);
            } else if c.focus == 1 {
                change(&mut c.draft.name, byte, edit);
            } else if c.focus == 2 {
                change(&mut c.draft.email, byte, edit);
            } else {
                change(&mut c.draft.phone, byte, edit);
            }
            if byte.is_some() {
                c.armed = 0;
            }
            if c.query != before && !c.matches(c.selected) {
                c.selected = c.at(0).unwrap_or(0);
            }
        }
        Tool::Worksheet => {
            if change(&mut s.sheet.input, byte, edit) {
                s.sheet.armed = 0;
            }
        }
        Tool::Transform => {
            let p = &mut s.pipeline;
            let changed = if p.focus {
                change(&mut p.width, byte, edit)
            } else {
                change(&mut p.prefix, byte, edit)
            };
            if changed {
                p.invalidate();
            }
        }
        Tool::Digest => {
            if change(&mut s.digest.expected, byte, edit) {
                s.digest.compared = None;
            }
        }
        _ => {}
    }
}
fn navigate(w: &mut Workspace, t: Tool, k: Navigation) {
    let forward = matches!(k, Navigation::Down | Navigation::PageDown);
    let s = &mut w.creative;
    match t {
        Tool::Studio => {
            s.studio.cursor = if forward {
                (s.studio.cursor + 24).min(287)
            } else {
                s.studio.cursor.saturating_sub(24)
            };
            s.studio.armed = false;
        }
        Tool::Contacts => {
            let c = &mut s.contacts;
            let row = (0..c.visible())
                .find(|&i| c.at(i) == Some(c.selected))
                .unwrap_or(0);
            let next = if forward {
                (row + 1).min(c.visible().saturating_sub(1))
            } else {
                row.saturating_sub(1)
            };
            c.selected = c.at(next).unwrap_or(0);
            c.armed = 0;
        }
        Tool::Worksheet => {
            let c = &mut s.sheet;
            if c.input != c.cells[c.selected] {
                w.workbench.status = Some("Enter guarda a celula antes de mudar.");
                return;
            }
            let at = if forward {
                (c.selected + 4).min(15)
            } else {
                c.selected.saturating_sub(4)
            };
            c.select(at);
        }
        Tool::Transform => {
            s.pipeline.top = if forward {
                (s.pipeline.top + 1).min(
                    s.pipeline
                        .output
                        .value()
                        .split(|&v| v == b'\n')
                        .count()
                        .saturating_sub(1),
                )
            } else {
                s.pipeline.top.saturating_sub(1)
            };
        }
        _ => {}
    }
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    match e {
        Event::Key(27) if t == Tool::Studio && w.creative.studio.anchor.is_some() => {
            w.creative.studio.anchor = None
        }
        Event::Key(27) => w.workbench.show(),
        Event::Key(9) => match t {
            Tool::Contacts => w.creative.contacts.focus = (w.creative.contacts.focus + 1) % 4,
            Tool::Transform => w.creative.pipeline.focus = !w.creative.pipeline.focus,
            _ => {}
        },
        Event::Key(26) if t == Tool::Studio => action(w, t, 1),
        Event::Key(32) if t == Tool::Studio => return run(w, t),
        Event::Key(10 | 13) if t == Tool::Transform => action(w, t, 2),
        Event::Key(10 | 13 | 19) => return run(w, t),
        Event::Key(b) => field(w, t, Some(b), None),
        Event::Edit(k) if t == Tool::Studio => {
            let s = &mut w.creative.studio;
            s.cursor = match k {
                Edit::Left => s.cursor.saturating_sub(1),
                Edit::Right => (s.cursor + 1).min(287),
                Edit::Home => (s.cursor / 24) * 24,
                Edit::End => (s.cursor / 24) * 24 + 23,
            };
            s.armed = false;
        }
        Event::Edit(k) => field(w, t, None, Some(k)),
        Event::Navigate(k) => navigate(w, t, k),
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
            } else if controls::contains(RUN, x, y) {
                return run(w, t);
            } else if controls::contains(SECOND, x, y) {
                secondary(w, t);
            } else if controls::contains(AUX, x, y) {
                match t {
                    Tool::Studio => {
                        w.creative.studio.export();
                        let r = note(&mut w.notes, w.creative.studio.output.value());
                        status(w, r, "PBM aberto numa nova nota.");
                    }
                    Tool::Contacts => {
                        w.creative.contacts.export();
                        let r = w.notes.copy_external(w.creative.contacts.output.value());
                        status(
                            w,
                            r,
                            "Contactos copiados; cola numa nota para guardar em RAM.",
                        );
                    }
                    Tool::Worksheet => {
                        w.creative.sheet.export(w.creative.sheet.formulas);
                        let r = note(&mut w.notes, w.creative.sheet.output.value());
                        status(w, r, "Folha aberta numa nova nota.");
                    }
                    _ => {}
                }
            } else if let Some(i) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                action(w, t, i);
            } else if controls::contains(FIELD, x, y) {
                match t {
                    Tool::Contacts => w.creative.contacts.focus = 0,
                    Tool::Transform => w.creative.pipeline.focus = false,
                    _ => {}
                }
            } else {
                match t {
                    Tool::Studio => {
                        if let Some(i) = (0..288).find(|&i| controls::contains(pixel(i), x, y)) {
                            w.creative.studio.draw(i);
                        }
                    }
                    Tool::Contacts => {
                        let c = &mut w.creative.contacts;
                        if let Some(i) =
                            (0..3).find(|&i| controls::contains(contact_field(i), x, y))
                        {
                            c.focus = i + 1;
                        } else if let Some(i) =
                            (0..8).find(|&i| controls::contains(contact(i), x, y))
                        {
                            if let Some(at) = c.at(i) {
                                c.selected = at;
                                c.armed = 0;
                            }
                        }
                    }
                    Tool::Worksheet => {
                        if let Some(i) = (0..16).find(|&i| controls::contains(cell(i), x, y)) {
                            let s = &mut w.creative.sheet;
                            if s.input != s.cells[s.selected] {
                                w.workbench.status = Some("Enter guarda a celula antes de mudar.");
                            } else {
                                s.select(i);
                            }
                        }
                    }
                    Tool::Transform => {
                        if controls::contains(VALUE, x, y) {
                            w.creative.pipeline.focus = true;
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
