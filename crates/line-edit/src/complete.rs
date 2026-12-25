//! Tab completion (pure). The shell supplies candidates (command
//! names, program names, directory entries); this module decides the
//! word being completed, which namespace to list, what to insert, and
//! how to lay the list out.

/// Longest candidate name tracked (the vfs wire bound is 32).
pub const NAME_CAP: usize = 32;

/// What the word under the cursor is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ctx {
    /// First word of the line: shell commands and program names.
    Command,
    /// Second word of `run`: program names.
    Program,
    /// Anything else: file names, routed by namespace prefix.
    Path,
}

/// Namespace prefix of a path word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ns {
    /// No prefix: the read-only default namespace (vfs).
    Default,
    Tmp,
    Disk,
    Blk,
}

impl Ns {
    pub fn prefix(self) -> &'static [u8] {
        match self {
            Ns::Default => b"",
            Ns::Tmp => b"tmp:",
            Ns::Disk => b"disk:",
            Ns::Blk => b"blk:",
        }
    }
}

/// The namespace prefixes themselves are offered as completions of an
/// un-prefixed word.
pub const NS_NAMES: [&[u8]; 3] = [b"tmp:", b"disk:", b"blk:"];

/// The word ending at `cursor`: `(start, context)`.
pub fn context(line: &[u8], cursor: usize) -> (usize, Ctx) {
    let cur = cursor.min(line.len());
    let start = line[..cur].iter().rposition(|&b| b == b' ').map_or(0, |i| i + 1);
    let head_at = match line[..start].iter().position(|&b| b != b' ') {
        None => return (start, Ctx::Command),
        Some(i) => i,
    };
    let head_end = line[head_at..start]
        .iter()
        .position(|&b| b == b' ')
        .map_or(start, |i| head_at + i);
    let only_head = line[head_end..start].iter().all(|&b| b == b' ');
    if &line[head_at..head_end] == b"run" && only_head {
        (start, Ctx::Program)
    } else {
        (start, Ctx::Path)
    }
}

/// Split a path word into its namespace and the name prefix inside it.
pub fn split_ns(word: &[u8]) -> (Ns, &[u8]) {
    for (ns, p) in [(Ns::Tmp, &b"tmp:"[..]), (Ns::Disk, b"disk:"), (Ns::Blk, b"blk:")] {
        if word.starts_with(p) {
            return (ns, &word[p.len()..]);
        }
    }
    (Ns::Default, word)
}

/// Accumulates the candidates that extend a prefix: how many, their
/// common prefix, and whether a lone match is "closed" (takes a
/// trailing space).
pub struct Matcher {
    prefix: [u8; NAME_CAP],
    plen: usize,
    too_long: bool,
    common: [u8; NAME_CAP],
    clen: usize,
    count: usize,
    closed: bool,
}

impl Matcher {
    pub fn new(prefix: &[u8]) -> Self {
        let too_long = prefix.len() > NAME_CAP;
        let mut p = [0u8; NAME_CAP];
        let n = prefix.len().min(NAME_CAP);
        p[..n].copy_from_slice(&prefix[..n]);
        Matcher { prefix: p, plen: n, too_long, common: [0; NAME_CAP], clen: 0, count: 0, closed: false }
    }

    pub fn prefix(&self) -> &[u8] {
        &self.prefix[..self.plen]
    }

    /// Does `name` extend the prefix?
    pub fn matches(&self, name: &[u8]) -> bool {
        !self.too_long && name.len() <= NAME_CAP && name.starts_with(self.prefix())
    }

    /// Offer one candidate. `closed`: nothing more can follow it
    /// (a file or command, not a directory or namespace prefix).
    pub fn offer(&mut self, name: &[u8], closed: bool) {
        if !self.matches(name) {
            return;
        }
        if self.count == 0 {
            self.common[..name.len()].copy_from_slice(name);
            self.clen = name.len();
            self.closed = closed;
        } else {
            let mut i = 0;
            while i < self.clen && i < name.len() && self.common[i] == name[i] {
                i += 1;
            }
            self.clen = i;
        }
        self.count += 1;
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Bytes that extend the prefix to the common prefix of all matches.
    pub fn extension(&self) -> &[u8] {
        if self.count == 0 {
            &[]
        } else {
            &self.common[self.plen..self.clen]
        }
    }

    /// A single match that ends the word: append a space.
    pub fn wants_space(&self) -> bool {
        self.count == 1 && self.closed
    }
}

/// Column layout of the candidate list: names separated by two
/// spaces, wrapped before `width`.
pub struct ListFmt {
    col: usize,
    width: usize,
}

impl ListFmt {
    pub const fn new(width: usize) -> Self {
        ListFmt { col: 0, width }
    }

    /// Bytes to write before `name` (separator or line break), then
    /// the name itself is written by the caller.
    pub fn sep(&mut self, name_len: usize) -> &'static [u8] {
        let sep: &'static [u8] = if self.col == 0 {
            b""
        } else if self.col + 2 + name_len > self.width {
            self.col = 0;
            b"\r\n"
        } else {
            self.col += 2;
            b"  "
        };
        self.col += name_len;
        sep
    }
}
