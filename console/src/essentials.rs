//! Event adapter for desktop utilities. All effects remain provider-owned.
pub use crate::productivity::{ACTIONS, AUX, VALUE};
pub const EDIT_EVENT: Rect = Rect::new(568, 246, 104, 18);
use crate::{
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    workbench::{BACK, FIELD, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub struct Suite {
    pub agenda: crate::calendar::Agenda,
    pub snippets: crate::snippets::Library,
    pub codec: crate::data_codec::Codec,
    pub finance: crate::finance::Finance,
    pub layouts: crate::layout_library::Layouts,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            agenda: crate::calendar::Agenda::new(),
            snippets: crate::snippets::Library::new(),
            codec: crate::data_codec::Codec::new(),
            finance: crate::finance::Finance::new(),
            layouts: crate::layout_library::Layouts::new(),
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::Agenda | Tool::Snippets | Tool::Codec | Tool::Finance | Tool::Layouts
    )
}
pub fn slot(i: usize) -> Rect {
    Rect::new(128, 208 + i * 38, 244, 32)
}
pub fn day(i: usize) -> Rect {
    Rect::new(128 + (i % 7) * 40, 266 + (i / 7) * 22, 38, 21)
}
pub fn appointment(i: usize) -> Rect {
    Rect::new(426, 266 + i * 22, 246, 20)
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    if matches!(t, Tool::Snippets | Tool::Codec) {
        let _ = w.open(crate::actions::App::Notes);
    }
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.status = None;
    w.workbench.query.clear();
    match t {
        Tool::Agenda => {
            w.essentials.agenda.initialize();
            w.essentials.agenda.cancel();
            w.essentials.agenda.armed = 0;
        }
        Tool::Snippets => w.essentials.snippets.armed = false,
        Tool::Codec => w.workbench.status = w.essentials.codec.load(&w.notes).err(),
        Tool::Layouts => w.essentials.layouts.armed = 0,
        _ => {}
    }
}
fn outcome(w: &mut Workspace, r: Result<(), &'static str>, ok: &'static str) {
    w.workbench.status = Some(r.err().unwrap_or(ok));
}
fn new_note(n: &mut crate::notes::Notes, bytes: &[u8]) -> Result<(), &'static str> {
    crate::document::Document::validate(bytes)?;
    if bytes.len() > 1024 {
        return Err("Resultado excede uma nota.");
    }
    n.new_tab().map_err(|e| e.message())?;
    n.apply_bytes(bytes, true)
}
#[inline(never)]
fn action(w: &mut Workspace, t: Tool, i: usize) {
    let r = match t {
        Tool::Agenda => match i {
            0 => w.essentials.agenda.shift(false),
            1 => w.essentials.agenda.shift(true),
            2 => w.essentials.agenda.toggle(),
            _ => w.essentials.agenda.remove(),
        },
        Tool::Snippets => match i {
            0 => w.essentials.snippets.capture(&w.notes, false),
            1 => w.essentials.snippets.rename(),
            2 => w.essentials.snippets.capture(&w.notes, true),
            _ => w.essentials.snippets.remove(),
        },
        Tool::Codec => match i {
            0 => {
                let c = &mut w.essentials.codec;
                c.format = c.format.next();
                c.invalidate();
                Ok(())
            }
            1 => {
                let c = &mut w.essentials.codec;
                c.decode = !c.decode;
                c.invalidate();
                Ok(())
            }
            2 => w.essentials.codec.convert(),
            _ => {
                let c = &w.essentials.codec;
                if !c.ready {
                    Err("Converte primeiro a origem.")
                } else if !c.textual() {
                    Err("Saida binaria: nao pode ser copiada como texto.")
                } else {
                    w.notes.copy_external(c.output.value())
                }
            }
        },
        Tool::Finance => match i {
            0 => {
                let f = &mut w.essentials.finance;
                f.mode = f.mode.next();
                f.invalidate();
                Ok(())
            }
            1 => w.essentials.finance.calculate(),
            2 | 3 => {
                let f = &w.essentials.finance;
                if !f.ready {
                    Err("Calcula primeiro um resultado.")
                } else if i == 2 {
                    w.notes.copy_external(f.output.value())
                } else {
                    new_note(&mut w.notes, f.output.value())
                }
            }
            _ => Ok(()),
        },
        Tool::Layouts => match i {
            0 => w.essentials.layouts.save(&w.session),
            1 => w.essentials.layouts.rename(),
            2 => w.essentials.layouts.remove(),
            _ => Ok(()),
        },
        _ => Ok(()),
    };
    outcome(w, r, "Operacao concluida. Dados apenas nesta sessao.");
}
#[inline(never)]
fn run(w: &mut Workspace, t: Tool) -> Command {
    let r = match t {
        Tool::Agenda => w.essentials.agenda.add(),
        Tool::Snippets => w.essentials.snippets.insert(&mut w.notes),
        Tool::Codec => w.essentials.codec.apply(&mut w.notes),
        Tool::Finance => w.essentials.finance.calculate(),
        Tool::Layouts => {
            let r = w.essentials.layouts.apply(&mut w.session);
            if r.is_ok() {
                if let Some(app) = w.session.visible {
                    w.active = app;
                }
                w.workbench.open = false;
                w.pointer_capture = None;
                w.launcher.close();
            }
            r
        }
        _ => Ok(()),
    };
    outcome(
        w,
        r,
        "Aplicado. Os modelos das aplicacoes foram preservados.",
    );
    Command::Paint
}
#[inline(never)]
fn secondary(w: &mut Workspace, t: Tool) {
    let r = match t {
        Tool::Agenda => w.essentials.agenda.import(w.notes.document.text.value()),
        Tool::Snippets => w
            .essentials
            .snippets
            .text()
            .and_then(|b| w.notes.copy_external(b)),
        Tool::Codec => w.essentials.codec.load(&w.notes),
        Tool::Finance => {
            let f = &mut w.essentials.finance;
            f.amount.clear();
            f.rate.clear();
            f.invalidate();
            Ok(())
        }
        _ => Ok(()),
    };
    outcome(w, r, "Operacao concluida; a nota original foi preservada.");
}
fn field(w: &mut Workspace, t: Tool, byte: Option<u8>, edit: Option<crate::keyboard::Edit>) {
    macro_rules! change {
        ($b:expr) => {
            if let Some(b) = byte {
                $b.key(b);
            }
            if let Some(k) = edit {
                $b.edit(k);
            }
        };
    }
    match t {
        Tool::Agenda => {
            let a = &mut w.essentials.agenda;
            a.armed = 0;
            if a.focus {
                change!(a.title);
            } else {
                change!(a.input);
            }
        }
        Tool::Snippets => {
            w.essentials.snippets.armed = false;
            change!(w.essentials.snippets.name);
        }
        Tool::Finance => {
            let f = &mut w.essentials.finance;
            if byte.is_some() {
                f.invalidate();
            }
            if f.focus {
                change!(f.rate);
            } else {
                change!(f.amount);
            }
        }
        Tool::Layouts => {
            w.essentials.layouts.armed = 0;
            change!(w.essentials.layouts.name);
        }
        _ => {}
    }
}
fn navigate(w: &mut Workspace, t: Tool, key: Navigation) {
    let forward = matches!(key, Navigation::Down | Navigation::PageDown);
    let step = if matches!(key, Navigation::PageDown | Navigation::PageUp) {
        6
    } else {
        1
    };
    let next = |i: usize, len: usize| {
        if forward {
            (i + step).min(len.saturating_sub(1))
        } else {
            i.saturating_sub(step)
        }
    };
    match t {
        Tool::Agenda => {
            let a = &mut w.essentials.agenda;
            if a.editing.is_some() {
                return;
            }
            a.selected = next(a.selected, a.len);
            a.armed = 0;
        }
        Tool::Snippets => {
            let s = &mut w.essentials.snippets;
            let i = next(s.selected, s.len);
            s.select(i);
        }
        Tool::Codec => {
            let c = &mut w.essentials.codec;
            let lines = if c.textual() {
                c.output.value().split(|&b| b == b'\n').count()
            } else {
                c.output.len.div_ceil(8)
            };
            c.top = next(c.top, lines);
        }
        Tool::Layouts => {
            let s = &mut w.essentials.layouts;
            let i = next(s.selected, 4);
            s.select(i);
        }
        _ => {}
    }
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    match e {
        Event::Key(27) if t == Tool::Agenda && w.essentials.agenda.editing.is_some() => {
            w.essentials.agenda.cancel();
        }
        Event::Key(27) => {
            w.workbench.show();
            return Command::Paint;
        }
        Event::Key(9) => match t {
            Tool::Agenda => w.essentials.agenda.focus = !w.essentials.agenda.focus,
            Tool::Finance => w.essentials.finance.focus = !w.essentials.finance.focus,
            _ => {}
        },
        Event::Key(19) if t == Tool::Layouts => action(w, t, 0),
        Event::Key(19) => return run(w, t),
        Event::Key(10 | 13) if t == Tool::Codec => action(w, t, 2),
        Event::Key(10 | 13) if t == Tool::Agenda && !w.essentials.agenda.focus => {
            let r = w.essentials.agenda.accept_date();
            outcome(w, r, "Data selecionada; Tab edita o titulo.");
        }
        Event::Key(10 | 13) => return run(w, t),
        Event::Key(b) => field(w, t, Some(b), None),
        Event::Edit(k) => field(w, t, None, Some(k)),
        Event::Navigate(k) => navigate(w, t, k),
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
            } else if controls::contains(RUN, x, y) {
                return run(w, t);
            } else if controls::contains(SECOND, x, y) {
                secondary(w, t);
            } else if t == Tool::Agenda && controls::contains(AUX, x, y) {
                w.essentials.agenda.export();
                let r = w.notes.copy_external(w.essentials.agenda.output.value());
                outcome(w, r, "Agenda copiada; cola numa nota para guardar em RAM.");
            } else if t == Tool::Agenda && controls::contains(EDIT_EVENT, x, y) {
                let r = w.essentials.agenda.begin();
                outcome(
                    w,
                    r,
                    "Edita a data e o titulo; Guardar confirma, Esc cancela.",
                );
            } else if let Some(i) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                action(w, t, i);
            } else if controls::contains(FIELD, x, y) {
                match t {
                    Tool::Agenda => w.essentials.agenda.focus = false,
                    Tool::Finance => w.essentials.finance.focus = false,
                    _ => {}
                }
            } else if controls::contains(VALUE, x, y) {
                match t {
                    Tool::Agenda => w.essentials.agenda.focus = true,
                    Tool::Finance => w.essentials.finance.focus = true,
                    _ => {}
                }
            } else {
                match t {
                    Tool::Agenda => {
                        let a = &mut w.essentials.agenda;
                        let first = crate::calendar::Date { day: 1, ..a.date }.weekday();
                        if let Some(i) = (0..42).find(|&i| controls::contains(day(i), x, y)) {
                            if i >= first
                                && i - first
                                    < usize::from(crate::calendar::days(a.date.year, a.date.month))
                            {
                                a.set_date(crate::calendar::Date {
                                    day: (i - first + 1) as u8,
                                    ..a.date
                                });
                            }
                        } else if let Some(i) =
                            (0..6).find(|&i| controls::contains(appointment(i), x, y))
                        {
                            let at = (a.selected / 6) * 6 + i;
                            if at < a.len && a.editing.is_none() {
                                a.selected = at;
                                a.armed = 0;
                            }
                        }
                    }
                    Tool::Snippets => {
                        let s = &mut w.essentials.snippets;
                        let top = (s.selected / 5) * 5;
                        if let Some(i) = (0..5).find(|&i| controls::contains(slot(i), x, y)) {
                            s.select(top + i);
                        }
                    }
                    Tool::Layouts => {
                        if let Some(i) = (0..4).find(|&i| controls::contains(slot(i), x, y)) {
                            w.essentials.layouts.select(i);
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
pub fn paint(
    w: &Workspace,
    t: Tool,
    p: &mut dyn crate::canvas::Pixels,
    theme: &crate::theme::Theme,
) {
    crate::essentials_view::paint(w, t, p, theme);
}
