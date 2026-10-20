//! Bounded CSV/TSV parsing and transactional table edits. No allocation or I/O.
use crate::buffer::Buffer;
pub const ROWS: usize = 16;
pub const COLS: usize = 8;
pub const CELL: usize = 128;
#[derive(Clone, Copy)]
struct Span {
    start: u16,
    len: u16,
}
const EMPTY: Span = Span { start: 0, len: 0 };
pub struct Table {
    pub rows: usize,
    pub cols: usize,
    pub separator: u8,
    data: Buffer<1024>,
    cells: [Span; ROWS * COLS],
}
impl Table {
    pub const fn new() -> Self {
        Self {
            rows: 1,
            cols: 1,
            separator: b',',
            data: Buffer::new(),
            cells: [EMPTY; ROWS * COLS],
        }
    }
    pub fn cell(&self, row: usize, col: usize) -> &[u8] {
        if row >= self.rows || col >= self.cols {
            return &[];
        }
        let s = self.cells[row * COLS + col];
        &self.data.bytes[s.start as usize..s.start as usize + s.len as usize]
    }
    fn field(&mut self, row: usize, col: usize, bytes: &[u8]) -> Result<(), &'static str> {
        if bytes.len() > CELL {
            return Err("Celula: maximo de 128 bytes.");
        }
        if bytes.len() > 1024 - self.data.len {
            return Err("Tabela: maximo de 1024 bytes descodificados.");
        }
        self.cells[row * COLS + col] = Span {
            start: self.data.len as u16,
            len: bytes.len() as u16,
        };
        self.data.insert(bytes);
        Ok(())
    }
    /// Failed parses may alter this scratch table; publish only after success.
    pub fn parse(&mut self, bytes: &[u8], separator: u8) -> Result<(), &'static str> {
        if bytes.len() > 1024 {
            return Err("CSV de origem: maximo de 1024 bytes.");
        }
        if !matches!(separator, b',' | b';' | b'\t') {
            return Err("Separador invalido.");
        }
        crate::document::Document::validate(bytes)?;
        self.data.clear();
        self.cells.fill(EMPTY);
        self.rows = 1;
        self.cols = 1;
        self.separator = separator;
        if bytes.is_empty() {
            return Ok(());
        }
        let (mut at, mut row, mut col) = (0, 0, 0);
        loop {
            if row >= ROWS || col >= COLS {
                return Err("Tabela: maximo de 16 linhas e 8 colunas.");
            }
            let start = self.data.len;
            if bytes.get(at) == Some(&b'"') {
                at += 1;
                loop {
                    let b = *bytes.get(at).ok_or("Aspas CSV por fechar.")?;
                    at += 1;
                    if b == b'"' {
                        if bytes.get(at) == Some(&b'"') {
                            at += 1;
                        } else {
                            break;
                        }
                    }
                    if self.data.len - start == CELL || self.data.len == 1024 {
                        return Err("Tabela ou celula sem capacidade.");
                    }
                    self.data.insert(&[b]);
                }
                if at < bytes.len() && bytes[at] != separator && !matches!(bytes[at], b'\r' | b'\n')
                {
                    return Err("Texto depois das aspas CSV.");
                }
            } else {
                while at < bytes.len()
                    && bytes[at] != separator
                    && !matches!(bytes[at], b'\r' | b'\n')
                {
                    if bytes[at] == b'"' {
                        return Err("Aspas dentro de campo sem delimitacao.");
                    }
                    if self.data.len - start == CELL || self.data.len == 1024 {
                        return Err("Tabela ou celula sem capacidade.");
                    }
                    self.data.insert(&bytes[at..at + 1]);
                    at += 1;
                }
            }
            self.cells[row * COLS + col] = Span {
                start: start as u16,
                len: (self.data.len - start) as u16,
            };
            self.cols = self.cols.max(col + 1);
            self.rows = row + 1;
            if at == bytes.len() {
                return Ok(());
            }
            if bytes[at] == separator {
                at += 1;
                col += 1;
                continue;
            }
            if bytes[at] == b'\r' {
                at += 1;
                if bytes.get(at) == Some(&b'\n') {
                    at += 1;
                }
            } else {
                at += 1;
            }
            if at == bytes.len() {
                return Ok(());
            }
            row += 1;
            col = 0;
        }
    }
    fn reset(&mut self, rows: usize, cols: usize, separator: u8) {
        self.rows = rows;
        self.cols = cols;
        self.separator = separator;
        self.data.clear();
        self.cells.fill(EMPTY);
    }
    pub fn replace(
        &self,
        target: &mut Self,
        row: usize,
        col: usize,
        bytes: &[u8],
    ) -> Result<(), &'static str> {
        if row >= self.rows || col >= self.cols {
            return Err("Celula invalida.");
        }
        crate::document::Document::validate(bytes)?;
        target.reset(self.rows, self.cols, self.separator);
        for r in 0..self.rows {
            for c in 0..self.cols {
                target.field(
                    r,
                    c,
                    if r == row && c == col {
                        bytes
                    } else {
                        self.cell(r, c)
                    },
                )?;
            }
        }
        Ok(())
    }
    pub fn resize(
        &self,
        target: &mut Self,
        rows: usize,
        cols: usize,
        remove: Option<usize>,
    ) -> Result<(), &'static str> {
        if rows == 0
            || rows > ROWS
            || cols == 0
            || cols > COLS
            || remove.is_some_and(|r| r >= self.rows)
        {
            return Err("Limite de linhas ou colunas.");
        }
        target.reset(rows, cols, self.separator);
        for r in 0..rows {
            let from = r + usize::from(remove.is_some_and(|deleted| r >= deleted));
            for c in 0..cols {
                target.field(r, c, self.cell(from, c))?;
            }
        }
        Ok(())
    }
    pub fn sort(&self, target: &mut Self, col: usize, header: bool) -> Result<(), &'static str> {
        if col >= self.cols {
            return Err("Coluna invalida.");
        }
        let mut order = core::array::from_fn::<_, ROWS, _>(|i| i);
        let first = usize::from(header).min(self.rows);
        for i in first..self.rows {
            let mut j = i;
            while j > first && self.cell(order[j - 1], col) > self.cell(order[j], col) {
                order.swap(j - 1, j);
                j -= 1;
            }
        }
        target.reset(self.rows, self.cols, self.separator);
        for r in 0..self.rows {
            for c in 0..self.cols {
                target.field(r, c, self.cell(order[r], c))?;
            }
        }
        Ok(())
    }
    pub fn serialize(&self, out: &mut Buffer<1024>) -> Result<(), &'static str> {
        let mut size = 0;
        for r in 0..self.rows {
            for c in 0..self.cols {
                let b = self.cell(r, c);
                let quoted = b
                    .iter()
                    .any(|x| *x == self.separator || matches!(x, b'"' | b'\r' | b'\n'));
                size += b.len()
                    + if quoted {
                        2 + b.iter().filter(|&&x| x == b'"').count()
                    } else {
                        0
                    }
                    + usize::from(c + 1 < self.cols);
            }
            size += 1;
        }
        if size > 1024 {
            return Err("CSV final excede 1024 bytes; nota mantida.");
        }
        out.clear();
        for r in 0..self.rows {
            for c in 0..self.cols {
                let b = self.cell(r, c);
                let quoted = b
                    .iter()
                    .any(|x| *x == self.separator || matches!(x, b'"' | b'\r' | b'\n'));
                if quoted {
                    out.insert(b"\"");
                }
                for &x in b {
                    out.insert(&[x]);
                    if quoted && x == b'"' {
                        out.insert(b"\"");
                    }
                }
                if quoted {
                    out.insert(b"\"");
                }
                if c + 1 < self.cols {
                    out.insert(&[self.separator]);
                }
            }
            out.insert(b"\n");
        }
        Ok(())
    }
    fn swap(&mut self, other: &mut Self) {
        self.data.bytes.swap_with_slice(&mut other.data.bytes);
        core::mem::swap(&mut self.data.len, &mut other.data.len);
        core::mem::swap(&mut self.data.cursor, &mut other.data.cursor);
        self.cells.swap_with_slice(&mut other.cells);
        core::mem::swap(&mut self.rows, &mut other.rows);
        core::mem::swap(&mut self.cols, &mut other.cols);
        core::mem::swap(&mut self.separator, &mut other.separator);
    }
}
pub struct Editor {
    pub table: Table,
    spare: Table,
    pub output: Buffer<1024>,
    pub input: Buffer<CELL>,
    pub row: usize,
    pub col: usize,
    pub top: usize,
    pub left: usize,
    pub editing: bool,
    pub ready: bool,
    pub header: bool,
    pub tab: usize,
    pub label: u64,
    pub revision: u64,
}
impl Editor {
    /// A shared parser workspace; never publishes over the live table or its draft.
    pub fn scratch_parse(&mut self, bytes: &[u8], separator: u8) -> Result<&Table, &'static str> {
        self.spare.parse(bytes, separator)?;
        Ok(&self.spare)
    }
    pub const fn new() -> Self {
        Self {
            table: Table::new(),
            spare: Table::new(),
            output: Buffer::new(),
            input: Buffer::new(),
            row: 0,
            col: 0,
            top: 0,
            left: 0,
            editing: false,
            ready: false,
            header: true,
            tab: 0,
            label: 0,
            revision: 0,
        }
    }
    pub fn load(&mut self, n: &crate::notes::Notes) -> Result<(), &'static str> {
        self.ready = false;
        self.spare
            .parse(n.document.text.value(), self.table.separator)?;
        self.table.swap(&mut self.spare);
        self.row = 0;
        self.col = 0;
        self.top = 0;
        self.left = 0;
        self.editing = false;
        self.ready = true;
        self.tab = n.notebook.active;
        self.label = n.notebook.labels[self.tab];
        self.revision = n.revision;
        Ok(())
    }
    pub fn begin(&mut self) {
        if !self.ready {
            return;
        }
        self.input.clear();
        self.input.insert(self.table.cell(self.row, self.col));
        self.editing = true;
    }
    pub fn commit(&mut self) -> Result<(), &'static str> {
        if !self.editing {
            return Ok(());
        }
        self.table
            .replace(&mut self.spare, self.row, self.col, self.input.value())?;
        self.table.swap(&mut self.spare);
        self.editing = false;
        Ok(())
    }
    pub fn grow(&mut self, column: bool) -> Result<(), &'static str> {
        self.commit()?;
        self.table.resize(
            &mut self.spare,
            self.table.rows + usize::from(!column),
            self.table.cols + usize::from(column),
            None,
        )?;
        self.table.swap(&mut self.spare);
        Ok(())
    }
    pub fn remove_row(&mut self) -> Result<(), &'static str> {
        self.commit()?;
        self.table.resize(
            &mut self.spare,
            self.table.rows.saturating_sub(1),
            self.table.cols,
            Some(self.row),
        )?;
        self.table.swap(&mut self.spare);
        self.row = self.row.min(self.table.rows - 1);
        self.reveal();
        Ok(())
    }
    pub fn sort(&mut self) -> Result<(), &'static str> {
        self.commit()?;
        self.table.sort(&mut self.spare, self.col, self.header)?;
        self.table.swap(&mut self.spare);
        Ok(())
    }
    pub fn reveal(&mut self) {
        self.top = self.row / 6 * 6;
        self.left = self.col / 4 * 4;
    }
    pub fn apply(&mut self, n: &mut crate::notes::Notes) -> Result<(), &'static str> {
        if !self.ready {
            return Err("Carrega primeiro uma tabela valida.");
        }
        if n.notebook.active != self.tab
            || n.notebook.labels[self.tab] != self.label
            || n.revision != self.revision
        {
            return Err("A nota mudou; volta a carregar a tabela.");
        }
        self.commit()?;
        self.table.serialize(&mut self.output)?;
        n.apply_bytes(self.output.value(), true)?;
        self.revision = n.revision;
        Ok(())
    }
}
