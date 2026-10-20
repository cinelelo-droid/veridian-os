//! Five snapshot tools sharing one input, one source and the workbench result buffer.
pub use crate::productivity::{ACTIONS, AUX};
use crate::{
    buffer::Buffer,
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    note_guard::{self, Seal},
    report_text::Output,
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub struct Suite {
    pub source: Buffer<1024>,
    pub input: Buffer<128>,
    pub seal: Seal,
    pub chart: crate::graph_data::Chart,
    pub hits: crate::pattern_query::Hits,
    pub ready: bool,
    pub first: bool,
    pub second: bool,
    pub separator: u8,
    pub format: usize,
    pub top: usize,
    pub selected: usize,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            source: Buffer::new(),
            input: Buffer::new(),
            seal: Seal::EMPTY,
            chart: crate::graph_data::Chart::new(),
            hits: crate::pattern_query::Hits::new(),
            ready: false,
            first: true,
            second: true,
            separator: b',',
            format: 0,
            top: 0,
            selected: 0,
        }
    }
    pub fn invalidate(&mut self, out: &mut Output) {
        self.ready = false;
        self.top = 0;
        self.selected = 0;
        self.chart.len = 0;
        self.hits.len = 0;
        out.clear();
    }
    pub fn load(&mut self, n: &crate::notes::Notes, out: &mut Output) -> Result<(), &'static str> {
        self.invalidate(out);
        self.seal = Seal::capture(n, n.notebook.active)?;
        self.source = n.document.text;
        Ok(())
    }
    #[inline(never)]
    pub fn prepare(
        &mut self,
        t: Tool,
        table: &mut crate::csv_table::Editor,
        out: &mut Output,
    ) -> Result<(), &'static str> {
        self.invalidate(out);
        let r = match t {
            Tool::Chart | Tool::Report => table
                .scratch_parse(self.source.value(), self.separator)
                .and_then(|table| {
                    if t == Tool::Chart {
                        self.chart.build(table, self.first, out)
                    } else {
                        crate::table_report::build(table, self.format, self.first, out)
                    }
                }),
            Tool::Pattern => self.hits.build(
                self.source.value(),
                self.input.value(),
                self.first,
                self.second,
                out,
            ),
            Tool::TemplateFill => {
                crate::template_fill::build(self.source.value(), self.input.value(), out)
            }
            Tool::Metrics => crate::document_metrics::build(self.source.value(), out),
            _ => Err("Ferramenta indisponivel."),
        };
        if r.is_ok() {
            self.ready = true;
        } else {
            self.invalidate(out);
        }
        r
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::Chart | Tool::Pattern | Tool::TemplateFill | Tool::Report | Tool::Metrics
    )
}
fn outcome(w: &mut Workspace, r: Result<(), &'static str>, ok: &'static str) {
    w.workbench.status = Some(r.err().unwrap_or(ok));
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    let _ = w.open(crate::actions::App::Notes);
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    let s = &mut w.workflows;
    s.input.clear();
    s.first = t != Tool::Report;
    s.second = true;
    s.format = 0;
    s.separator = b',';
    let r = s.load(&w.notes, &mut w.workbench.scratch);
    outcome(w, r, "Captura da nota. Prepara para ver o resultado.");
}
#[inline(never)]
fn prepare(w: &mut Workspace, t: Tool) {
    let r = w
        .workflows
        .prepare(t, &mut w.table, &mut w.workbench.scratch);
    outcome(w, r, "Pre-visualizacao pronta; a nota foi preservada.");
}
#[inline(never)]
fn run(w: &mut Workspace, t: Tool) {
    if !w.workflows.ready {
        prepare(w, t);
        return;
    }
    let s = &mut w.workflows;
    let r = match t {
        Tool::TemplateFill | Tool::Report => {
            note_guard::apply(&mut s.seal, &mut w.notes, w.workbench.scratch.value())
        }
        Tool::Pattern => s.seal.check(&w.notes).and_then(|()| {
            if s.selected >= s.hits.len {
                return Err("Nao existe resultado selecionado.");
            }
            w.notes.switch_tab(s.seal.tab).map_err(|e| e.message())?;
            w.notes.anchor = None;
            w.notes.document.text.cursor = usize::from(s.hits.starts[s.selected]);
            w.notes.document.sync_cursor();
            w.workbench.open = false;
            Ok(())
        }),
        _ => {
            prepare(w, t);
            return;
        }
    };
    if r.is_ok() && matches!(t, Tool::TemplateFill | Tool::Report) {
        s.ready = false;
    }
    outcome(
        w,
        r,
        if t == Tool::Pattern {
            "Resultado aberto na nota de origem."
        } else {
            "Aplicado. Ctrl+Z desfaz numa etapa."
        },
    );
}
fn ready(w: &Workspace) -> Result<(), &'static str> {
    if w.workflows.ready {
        Ok(())
    } else {
        Err("Prepara primeiro uma pre-visualizacao valida.")
    }
}
#[inline(never)]
fn action(w: &mut Workspace, t: Tool, i: usize) {
    if i == 2 {
        prepare(w, t);
        return;
    }
    if i == 3 {
        let r = ready(w).and_then(|()| w.notes.copy_external(w.workbench.scratch.value()));
        outcome(w, r, "Resultado copiado.");
        return;
    }
    let s = &mut w.workflows;
    match (t, i) {
        (Tool::Chart, 0) | (Tool::Pattern, 0) | (Tool::Report, 1) => s.first = !s.first,
        (Tool::Chart, 1) => s.separator = if s.separator == b',' { b';' } else { b',' },
        (Tool::Pattern, 1) => s.second = !s.second,
        (Tool::Report, 0) => s.format = (s.format + 1) % crate::table_report::FORMATS.len(),
        (Tool::TemplateFill, 0) => s.input.clear(),
        (Tool::TemplateFill, 1) => {
            if s.input.len != 0 {
                w.workbench.status = Some("Limpa os campos antes de carregar o exemplo.");
                return;
            }
            s.input.insert(b"nome=Ada");
        }
        _ => return,
    }
    s.invalidate(&mut w.workbench.scratch);
    w.workbench.status = None;
}
fn navigate(w: &mut Workspace, t: Tool, k: Navigation) {
    let s = &mut w.workflows;
    if !s.ready {
        return;
    }
    let rows = match t {
        Tool::Chart => s.chart.len,
        Tool::Pattern => s.hits.len,
        _ => w.workbench.scratch.value().split(|&b| b == b'\n').count(),
    };
    let position = if matches!(t, Tool::Chart | Tool::Pattern) {
        s.selected
    } else {
        s.top
    };
    let step = if matches!(k, Navigation::PageUp | Navigation::PageDown) {
        8
    } else {
        1
    };
    let next = if matches!(k, Navigation::Up | Navigation::PageUp) {
        position.saturating_sub(step)
    } else {
        position.saturating_add(step).min(rows.saturating_sub(1))
    };
    if matches!(t, Tool::Chart | Tool::Pattern) {
        s.selected = next;
        s.top = next / 8 * 8;
    } else {
        s.top = next;
    }
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, event: Event) -> Command {
    match event {
        Event::Key(27) => w.workbench.show(),
        Event::Key(10 | 13) => prepare(w, t),
        Event::Key(19) => run(w, t),
        Event::Key(b) if matches!(t, Tool::Pattern | Tool::TemplateFill) => {
            if w.workflows.input.key(b) {
                w.workflows.invalidate(&mut w.workbench.scratch);
                w.workbench.status = None;
            }
        }
        Event::Edit(k) if matches!(t, Tool::Pattern | Tool::TemplateFill) => {
            w.workflows.input.edit(k)
        }
        Event::Navigate(k) => navigate(w, t, k),
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
            } else if controls::contains(RUN, x, y) {
                run(w, t);
            } else if controls::contains(SECOND, x, y) {
                let r = w.workflows.load(&w.notes, &mut w.workbench.scratch);
                outcome(w, r, "Captura atualizada; prepara novamente.");
            } else if controls::contains(AUX, x, y) {
                let r = ready(w).and_then(|()| {
                    crate::document::Document::validate(w.workbench.scratch.value())?;
                    w.notes.new_tab().map_err(|e| e.message())?;
                    w.notes.apply_bytes(w.workbench.scratch.value(), true)
                });
                outcome(
                    w,
                    r,
                    "Resultado aberto numa nova nota; grava para conservar em RAM.",
                );
            } else if let Some(i) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                action(w, t, i);
            } else if t == Tool::Pattern && w.workflows.ready && (218..394).contains(&y) {
                let i = w.workflows.top + (y - 218) / 22;
                if (128..672).contains(&x) && i < w.workflows.hits.len {
                    w.workflows.selected = i;
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
