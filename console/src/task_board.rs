//! Editable Markdown tasks; all mutations remain in a guarded draft until Apply.
use crate::{
    buffer::Buffer,
    note_guard::{self, Seal},
    notes::Notes,
};
#[derive(Clone, Copy)]
pub struct Task {
    pub start: usize,
    pub end: usize,
    pub done: bool,
}
impl Task {
    const EMPTY: Self = Self {
        start: 0,
        end: 0,
        done: false,
    };
}
pub struct Board {
    pub text: Buffer<1024>,
    pub input: Buffer<128>,
    pub tasks: [Task; 32],
    pub len: usize,
    pub selected: usize,
    pub filter: u8,
    pub editing: bool,
    pub ready: bool,
    pub seal: Seal,
}
impl Board {
    pub const fn new() -> Self {
        Self {
            text: Buffer::new(),
            input: Buffer::new(),
            tasks: [Task::EMPTY; 32],
            len: 0,
            selected: 0,
            filter: 0,
            editing: false,
            ready: false,
            seal: Seal::EMPTY,
        }
    }
    pub fn scan(bytes: &[u8], tasks: &mut [Task; 32]) -> Result<usize, &'static str> {
        let (mut start, mut len, mut fenced) = (0, 0, false);
        for line in bytes.split(|&b| b == b'\n') {
            if line.starts_with(b"```") {
                fenced = !fenced;
            }
            if !fenced
                && (line.starts_with(b"- [ ] ")
                    || line.starts_with(b"- [x] ")
                    || line.starts_with(b"- [X] ")
                    || line.starts_with(b"* [ ] ")
                    || line.starts_with(b"* [x] ")
                    || line.starts_with(b"* [X] "))
            {
                if len == 32 {
                    return Err("Maximo de 32 tarefas; nota mantida.");
                }
                tasks[len] = Task {
                    start,
                    end: start + line.len(),
                    done: line[3] != b' ',
                };
                len += 1;
            }
            start += line.len() + 1;
        }
        tasks[len..].fill(Task::EMPTY);
        Ok(len)
    }
    pub fn load(&mut self, n: &Notes) -> Result<(), &'static str> {
        self.ready = false;
        self.len = 0;
        self.selected = 0;
        self.editing = false;
        self.input.clear();
        let len = Self::scan(n.document.text.value(), &mut self.tasks)?;
        self.text = n.document.text;
        self.seal = Seal::capture(n, n.notebook.active)?;
        self.len = len;
        self.selected = 0;
        self.filter = 0;
        self.editing = false;
        self.input.clear();
        self.ready = true;
        Ok(())
    }
    pub fn visible(&self) -> usize {
        (0..self.len)
            .filter(|&i| self.filter == 0 || self.tasks[i].done == (self.filter == 2))
            .count()
    }
    pub fn at(&self, row: usize) -> Option<usize> {
        (0..self.len)
            .filter(|&i| self.filter == 0 || self.tasks[i].done == (self.filter == 2))
            .nth(row)
    }
    pub fn title(&self, i: usize) -> &[u8] {
        let t = self.tasks[i];
        &self.text.bytes[t.start + 6..t.end]
    }
    pub fn completed(&self) -> usize {
        self.tasks[..self.len].iter().filter(|t| t.done).count()
    }
    fn rescan(&mut self) {
        self.len = Self::scan(self.text.value(), &mut self.tasks).expect("preflighted task bound");
        self.selected = self.selected.min(self.visible().saturating_sub(1));
    }
    fn available(&self) -> Result<(), &'static str> {
        if self.ready {
            Ok(())
        } else {
            Err("Carrega primeiro uma nota valida.")
        }
    }
    pub fn toggle(&mut self) -> Result<(), &'static str> {
        if self.editing {
            return Err("Confirma ou cancela o titulo em edicao.");
        }
        self.available()?;
        let i = self
            .at(self.selected)
            .ok_or("Nao existe tarefa selecionada.")?;
        let t = self.tasks[i];
        self.text.bytes[t.start + 3] = if t.done { b' ' } else { b'x' };
        self.rescan();
        Ok(())
    }
    pub fn begin(&mut self) -> Result<(), &'static str> {
        if self.editing {
            return Err("Confirma ou cancela o titulo em edicao.");
        }
        self.available()?;
        let i = self
            .at(self.selected)
            .ok_or("Nao existe tarefa selecionada.")?;
        if self.title(i).len() > 128 {
            return Err("Editar titulo: maximo de 128 bytes.");
        }
        self.input.clear();
        let t = self.tasks[i];
        self.input.insert(&self.text.bytes[t.start + 6..t.end]);
        self.editing = true;
        Ok(())
    }
    pub fn commit(&mut self, add: bool) -> Result<(), &'static str> {
        if add && self.editing {
            return Err("Confirma ou cancela o titulo em edicao.");
        }
        self.available()?;
        if self.input.value().is_empty() || self.input.value().iter().all(|&b| b == b' ') {
            return Err("Escreve um titulo para a tarefa.");
        }
        if self.input.value().iter().any(|b| !(32..=126).contains(b)) {
            return Err("Titulo ASCII numa unica linha.");
        }
        if add {
            if self.len == 32 {
                return Err("Maximo de 32 tarefas.");
            }
            let newline =
                usize::from(self.text.len > 0 && self.text.bytes[self.text.len - 1] != b'\n');
            if self.text.len + newline + 6 + self.input.len + 1 > 1024 {
                return Err("Limite de 1024 bytes; rascunho mantido.");
            }
            self.text.cursor = self.text.len;
            if newline != 0 {
                self.text.insert(b"\n");
            }
            self.text.insert(b"- [ ] ");
            self.text.insert(self.input.value());
            self.text.insert(b"\n");
        } else {
            let i = self
                .at(self.selected)
                .ok_or("Nao existe tarefa selecionada.")?;
            let t = self.tasks[i];
            note_guard::replace(&mut self.text, t.start + 6, t.end, self.input.value())?;
        }
        self.editing = false;
        self.rescan();
        Ok(())
    }
    pub fn remove(&mut self) -> Result<(), &'static str> {
        if self.editing {
            return Err("Confirma ou cancela o titulo em edicao.");
        }
        self.available()?;
        let i = self
            .at(self.selected)
            .ok_or("Nao existe tarefa selecionada.")?;
        let t = self.tasks[i];
        let end = t.end
            + usize::from(self.text.bytes.get(t.end) == Some(&b'\n') && t.end < self.text.len);
        note_guard::replace(&mut self.text, t.start, end, b"")?;
        self.rescan();
        Ok(())
    }
    pub fn apply(&mut self, n: &mut Notes) -> Result<(), &'static str> {
        self.available()?;
        if self.editing {
            return Err("Confirma ou cancela o titulo em edicao.");
        }
        note_guard::apply(&mut self.seal, n, self.text.value())
    }
}
