//! Shared production-bound BFS: exact keys, shortest witnesses, no unsafe merges.
use std::collections::{HashMap, VecDeque};

#[derive(Default, Clone, Debug)]
pub struct Counts {
    pub states: usize,
    pub transitions: u64,
    pub violations: u64,
    pub completions: u64,
    pub fires: u64,
    pub suppressed: u64,
    pub resets: u64,
    pub rejects: u64,
    pub terminal: u64,
    pub progress_failures: usize,
}
impl Counts {
    pub fn add(&mut self, other: &Self) {
        self.states += other.states;
        self.transitions += other.transitions;
        self.violations += other.violations;
        self.completions += other.completions;
        self.fires += other.fires;
        self.suppressed += other.suppressed;
        self.resets += other.resets;
        self.rejects += other.rejects;
        self.terminal += other.terminal;
        self.progress_failures += other.progress_failures;
    }
    pub fn print(&self, name: &str) {
        println!(
            "{name}: {} states; {} transitions; {} violations; {} completion edges; {} fired edges; {} suppressed edges; {} reset edges; {} rejection edges; {} terminal states",
            self.states,
            self.transitions,
            self.violations,
            self.completions,
            self.fires,
            self.suppressed,
            self.resets,
            self.rejects,
            self.terminal
        );
        println!(
            "{name}: {} states cannot reach a terminal via safe edges",
            self.progress_failures
        );
    }
}

// BFS retains shortest parents and exact semantic keys; RAM is losslessly
// encoded as nonzero (offset,value) pairs. Unvisited frontier owns snapshots.
pub fn graph<M: Clone>(
    name: &str,
    start: M,
    key: impl Fn(&M) -> String,
    edges: impl Fn(&M) -> Vec<(String, M, Option<String>, Counts)>,
    terminal: impl Fn(&M) -> bool,
) -> Counts {
    let mut seen = HashMap::from([(key(&start), 0usize)]);
    let mut parents: Vec<Option<(usize, String)>> = vec![None];
    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new()];
    let mut terminals = Vec::new();
    let mut todo = VecDeque::from([(start, 0usize)]);
    let mut counts = Counts::default();
    let mut first = false;
    while let Some((state, index)) = todo.pop_front() {
        if terminal(&state) {
            counts.terminal += 1;
            terminals.push(index);
        }
        for (action, next, violation, tally) in edges(&state) {
            counts.transitions += 1;
            counts.completions += tally.completions;
            counts.fires += tally.fires;
            counts.suppressed += tally.suppressed;
            counts.resets += tally.resets;
            counts.rejects += tally.rejects;
            if let Some(reason) = violation {
                counts.violations += 1;
                if !first {
                    first = true;
                    let mut path = vec![action];
                    let mut cursor = index;
                    while let Some((parent, step)) = &parents[cursor] {
                        path.push(step.clone());
                        cursor = *parent;
                    }
                    path.reverse();
                    println!("WITNESS {name}: {reason}; {} transitions", path.len());
                    for (i, step) in path.iter().enumerate() {
                        println!("  {}: {step}", i + 1);
                    }
                }
                // Violating edges are terminal. No unsafe-prefix state is
                // merged into a safe state or expanded to hide a violation.
                continue;
            }
            let k = key(&next);
            let id = if let Some(&id) = seen.get(&k) {
                id
            } else {
                let id = parents.len();
                seen.insert(k, id);
                parents.push(Some((index, action)));
                predecessors.push(Vec::new());
                assert!(
                    parents.len() < 500_000,
                    "explicit graph state bound reached"
                );
                todo.push_back((next, id));
                id
            };
            predecessors[id].push(index);
        }
    }
    counts.states = seen.len();
    let mut reaches_terminal = vec![false; counts.states];
    while let Some(index) = terminals.pop() {
        if reaches_terminal[index] {
            continue;
        }
        reaches_terminal[index] = true;
        terminals.extend(predecessors[index].iter().copied());
    }
    counts.progress_failures = reaches_terminal.iter().filter(|value| !**value).count();
    counts
}
