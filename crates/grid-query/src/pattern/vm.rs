// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A syntax tree to steps, and steps run over a text with every
//! possible place followed at once.

use super::PatternError;
use super::parse::{Assert, Class, Node};

#[derive(Clone, Debug)]
enum Step {
    Char(char),
    Any,
    Class(usize),
    Assert(Assert),
    /// Go on at both.
    Split(usize, usize),
    Jump(usize),
    Match,
}

/// Compiled steps.
#[derive(Clone, Debug)]
pub(super) struct Program {
    steps: Vec<Step>,
    classes: Vec<Class>,
}

struct Compiler {
    steps: Vec<Step>,
    classes: Vec<Class>,
    limit: usize,
}

pub(super) fn compile(
    node: &Node,
    whole_words: bool,
    limit: usize,
) -> Result<Program, PatternError> {
    let mut compiler = Compiler { steps: Vec::new(), classes: Vec::new(), limit };
    if whole_words {
        compiler.push(Step::Assert(Assert::NoWordBefore))?;
    }
    compiler.node(node)?;
    if whole_words {
        compiler.push(Step::Assert(Assert::NoWordAfter))?;
    }
    compiler.push(Step::Match)?;
    Ok(Program { steps: compiler.steps, classes: compiler.classes })
}

impl Compiler {
    fn push(&mut self, step: Step) -> Result<usize, PatternError> {
        if self.steps.len() >= self.limit {
            return Err(PatternError::TooLarge);
        }
        self.steps.push(step);
        Ok(self.steps.len() - 1)
    }

    fn patch(&mut self, at: usize, step: Step) {
        if let Some(slot) = self.steps.get_mut(at) {
            *slot = step;
        }
    }

    fn node(&mut self, node: &Node) -> Result<(), PatternError> {
        match node {
            Node::Empty => {}
            Node::Char(c) => _ = self.push(Step::Char(*c))?,
            Node::Any => _ = self.push(Step::Any)?,
            Node::Class(class) => {
                self.classes.push(class.clone());
                self.push(Step::Class(self.classes.len() - 1))?;
            }
            Node::Assert(test) => _ = self.push(Step::Assert(*test))?,
            Node::Concat(parts) => {
                for part in parts {
                    self.node(part)?;
                }
            }
            Node::Alt(options) => {
                let mut jumps = Vec::new();
                for (index, option) in options.iter().enumerate() {
                    if index + 1 == options.len() {
                        self.node(option)?;
                        break;
                    }
                    let split = self.push(Step::Split(0, 0))?;
                    self.node(option)?;
                    jumps.push(self.push(Step::Jump(0))?);
                    let next = self.steps.len();
                    self.patch(split, Step::Split(split + 1, next));
                }
                let end = self.steps.len();
                for jump in jumps {
                    self.patch(jump, Step::Jump(end));
                }
            }
            Node::Repeat { node, min, max } => {
                for _ in 0..*min {
                    self.node(node)?;
                }
                match max {
                    None => {
                        // node*: split into the node or past it, and back.
                        let split = self.push(Step::Split(0, 0))?;
                        self.node(node)?;
                        self.push(Step::Jump(split))?;
                        let end = self.steps.len();
                        self.patch(split, Step::Split(split + 1, end));
                    }
                    Some(max) => {
                        let mut splits = Vec::new();
                        for _ in *min..*max {
                            splits.push(self.push(Step::Split(0, 0))?);
                            self.node(node)?;
                        }
                        let end = self.steps.len();
                        for split in splits {
                            self.patch(split, Step::Split(split + 1, end));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// The places a run is at, each once, in the order they were reached.
struct Threads {
    /// The places waiting on a character.
    list: Vec<usize>,
    seen: Vec<bool>,
    /// Every place marked seen, to unmark.
    marked: Vec<usize>,
}

impl Threads {
    fn new(len: usize) -> Self {
        Self { list: Vec::with_capacity(len), seen: vec![false; len], marked: Vec::new() }
    }

    fn clear(&mut self) {
        self.list.clear();
        for at in self.marked.drain(..) {
            self.seen[at] = false;
        }
    }
}

impl Program {
    /// Whether the steps match somewhere in `text`.
    pub(super) fn is_match(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let mut now = Threads::new(self.steps.len());
        let mut next = Threads::new(self.steps.len());
        let mut stack = Vec::new();
        for at in 0..=chars.len() {
            // A match may start anywhere.
            if self.add(&mut now, &mut stack, 0, &chars, at) {
                return true;
            }
            let Some(&c) = chars.get(at) else { break };
            for &pc in &now.list {
                let passes = match &self.steps[pc] {
                    Step::Char(wanted) => *wanted == c,
                    Step::Any => c != '\n',
                    Step::Class(class) => self.classes[*class].holds(c),
                    _ => false,
                };
                if passes && self.add(&mut next, &mut stack, pc + 1, &chars, at + 1) {
                    return true;
                }
            }
            std::mem::swap(&mut now, &mut next);
            next.clear();
        }
        false
    }

    /// Adds the place `pc` at character `at`, following every split,
    /// jump and passing test; true when one reaches the match.
    fn add(
        &self,
        threads: &mut Threads,
        stack: &mut Vec<usize>,
        pc: usize,
        chars: &[char],
        at: usize,
    ) -> bool {
        stack.push(pc);
        while let Some(pc) = stack.pop() {
            if pc >= self.steps.len() || threads.seen[pc] {
                continue;
            }
            threads.seen[pc] = true;
            threads.marked.push(pc);
            match &self.steps[pc] {
                Step::Match => {
                    stack.clear();
                    return true;
                }
                Step::Jump(to) => stack.push(*to),
                Step::Split(first, second) => {
                    stack.push(*second);
                    stack.push(*first);
                }
                Step::Assert(test) => {
                    if holds(*test, chars, at) {
                        stack.push(pc + 1);
                    }
                }
                _ => threads.list.push(pc),
            }
        }
        false
    }
}

fn holds(test: Assert, chars: &[char], at: usize) -> bool {
    let before = at.checked_sub(1).and_then(|i| chars.get(i)).is_some_and(|c| super::is_word(*c));
    let after = chars.get(at).is_some_and(|c| super::is_word(*c));
    match test {
        Assert::Start => at == 0,
        Assert::End => at == chars.len(),
        Assert::Boundary => before != after,
        Assert::NotBoundary => before == after,
        Assert::NoWordBefore => !before,
        Assert::NoWordAfter => !after,
    }
}
