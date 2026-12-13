// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text to a syntax tree.

use grid_core::fold;

use super::PatternError;

/// The most a counted repetition, `{n,m}`, may name.
const MAX_REPEAT: u32 = 1_000;

/// How far groups may nest.
const MAX_NESTING: usize = 64;

/// A zero-width test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Assert {
    Start,
    End,
    Boundary,
    NotBoundary,
    /// No word character just before.
    NoWordBefore,
    /// No word character just after.
    NoWordAfter,
}

/// A set of characters: ranges, and named sets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Class {
    pub negated: bool,
    pub ranges: Vec<(char, char)>,
    /// Named sets (`\d`, `\w`, `\s`), each with whether it is negated.
    pub named: Vec<(char, bool)>,
}

impl Class {
    pub fn holds(&self, c: char) -> bool {
        let inside = self.ranges.iter().any(|(lo, hi)| (*lo..=*hi).contains(&c))
            || self.named.iter().any(|(name, negated)| named(*name, c) != *negated);
        inside != self.negated
    }
}

fn named(name: char, c: char) -> bool {
    match name {
        'd' => c.is_ascii_digit(),
        'w' => super::is_word(c),
        _ => c.is_whitespace(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Node {
    Empty,
    Char(char),
    Any,
    Class(Class),
    Assert(Assert),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat { node: Box<Node>, min: u32, max: Option<u32> },
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    fold: bool,
    depth: usize,
}

pub(super) fn parse(source: &str, fold: bool) -> Result<Node, PatternError> {
    let mut parser = Parser { chars: source.chars().collect(), at: 0, fold, depth: 0 };
    let node = parser.alternation()?;
    match parser.peek() {
        None => Ok(node),
        Some(_) => Err(parser.error("Unmatched )")),
    }
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        self.at += usize::from(c.is_some());
        c
    }

    fn error(&self, problem: &'static str) -> PatternError {
        PatternError::Syntax { at: self.at.min(self.chars.len()), problem }
    }

    fn alternation(&mut self) -> Result<Node, PatternError> {
        let mut options = vec![self.sequence()?];
        while self.peek() == Some('|') {
            self.at += 1;
            options.push(self.sequence()?);
        }
        Ok(if options.len() == 1 { options.remove(0) } else { Node::Alt(options) })
    }

    fn sequence(&mut self) -> Result<Node, PatternError> {
        let mut parts = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            parts.push(self.repeat(atom)?);
        }
        Ok(match parts.len() {
            0 => Node::Empty,
            1 => parts.remove(0),
            _ => Node::Concat(parts),
        })
    }

    fn literal(&self, c: char) -> Node {
        if !self.fold {
            return Node::Char(c);
        }
        let mut chars: Vec<Node> = fold(&c.to_string()).chars().map(Node::Char).collect();
        if chars.len() == 1 { chars.remove(0) } else { Node::Concat(chars) }
    }

    fn atom(&mut self) -> Result<Node, PatternError> {
        let Some(c) = self.next() else { return Err(self.error("Missing expression")) };
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Assert(Assert::Start),
            '$' => Node::Assert(Assert::End),
            '[' => Node::Class(self.class()?),
            '(' => self.group()?,
            '*' | '+' | '?' | '{' => {
                self.at -= 1;
                return Err(self.error("Nothing to repeat"));
            }
            '\\' => self.escape()?,
            other => self.literal(other),
        })
    }

    fn group(&mut self) -> Result<Node, PatternError> {
        if self.depth >= MAX_NESTING {
            return Err(self.error("Groups nested too deep"));
        }
        if self.peek() == Some('?') {
            self.at += 1;
            if self.next() != Some(':') {
                self.at -= 1;
                return Err(self.error("Unsupported group"));
            }
        }
        self.depth += 1;
        let inner = self.alternation()?;
        self.depth -= 1;
        if self.next() != Some(')') {
            return Err(self.error("Missing )"));
        }
        Ok(inner)
    }

    fn escape(&mut self) -> Result<Node, PatternError> {
        let Some(c) = self.next() else { return Err(self.error("Trailing \\")) };
        Ok(match c {
            'b' => Node::Assert(Assert::Boundary),
            'B' => Node::Assert(Assert::NotBoundary),
            'd' | 'w' | 's' | 'D' | 'W' | 'S' => {
                let class = Class {
                    named: vec![(c.to_ascii_lowercase(), c.is_ascii_uppercase())],
                    ..Class::default()
                };
                Node::Class(class)
            }
            other => {
                let c = self.escaped(other)?;
                self.literal(c)
            }
        })
    }

    /// The character an escape outside a named set stands for.
    fn escaped(&mut self, c: char) -> Result<char, PatternError> {
        match c {
            'n' => Ok('\n'),
            't' => Ok('\t'),
            'r' => Ok('\r'),
            c if c.is_ascii_alphanumeric() => {
                self.at -= 1;
                Err(self.error("Unsupported escape"))
            }
            other => Ok(other),
        }
    }

    fn class(&mut self) -> Result<Class, PatternError> {
        let mut class = Class::default();
        if self.peek() == Some('^') {
            self.at += 1;
            class.negated = true;
        }
        let mut first = true;
        loop {
            let Some(c) = self.next() else { return Err(self.error("Missing ]")) };
            if c == ']' && !first {
                break;
            }
            first = false;
            let lo = match c {
                '\\' => {
                    let Some(e) = self.next() else { return Err(self.error("Missing ]")) };
                    if matches!(e, 'd' | 'w' | 's' | 'D' | 'W' | 'S') {
                        class.named.push((e.to_ascii_lowercase(), e.is_ascii_uppercase()));
                        continue;
                    }
                    self.escaped(e)?
                }
                other => other,
            };
            let mut hi = lo;
            if self.peek() == Some('-') && self.chars.get(self.at + 1).is_some_and(|c| *c != ']') {
                self.at += 1;
                hi = match self.next() {
                    Some('\\') => {
                        let e = self.next().ok_or_else(|| self.error("Missing ]"))?;
                        self.escaped(e)?
                    }
                    Some(c) => c,
                    None => return Err(self.error("Missing ]")),
                };
                if hi < lo {
                    return Err(self.error("Range out of order"));
                }
            }
            self.push_range(&mut class, lo, hi);
        }
        Ok(class)
    }

    /// Adds a range; ignoring case, also what its characters fold to.
    fn push_range(&self, class: &mut Class, lo: char, hi: char) {
        class.ranges.push((lo, hi));
        if !self.fold {
            return;
        }
        let span = u32::from(hi) - u32::from(lo);
        if span <= 512 {
            for c in lo..=hi {
                let folded = fold(c.encode_utf8(&mut [0; 4]));
                if folded.chars().ne(std::iter::once(c)) {
                    class.ranges.extend(folded.chars().map(|f| (f, f)));
                }
            }
        }
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        let digits: String = self.chars[start..self.at].iter().collect();
        digits.parse().ok()
    }

    fn repeat(&mut self, atom: Node) -> Result<Node, PatternError> {
        let mut node = atom;
        loop {
            let (min, max) = match self.peek() {
                Some('*') => (0, None),
                Some('+') => (1, None),
                Some('?') => (0, Some(1)),
                Some('{') => {
                    self.at += 1;
                    let min = self.number().ok_or_else(|| self.error("Missing count"))?;
                    let max = if self.peek() == Some(',') {
                        self.at += 1;
                        if self.peek() == Some('}') { None } else { self.number() }
                    } else {
                        Some(min)
                    };
                    if self.peek() != Some('}') {
                        return Err(self.error("Missing }"));
                    }
                    if min > MAX_REPEAT || max.is_some_and(|max| max > MAX_REPEAT || max < min) {
                        return Err(self.error("Count out of range"));
                    }
                    (min, max)
                }
                _ => return Ok(node),
            };
            self.at += 1;
            // A lazy repetition matches the same texts.
            if self.peek() == Some('?') {
                self.at += 1;
            }
            if matches!(node, Node::Assert(_) | Node::Empty) {
                return Err(self.error("Nothing to repeat"));
            }
            node = Node::Repeat { node: Box::new(node), min, max };
        }
    }
}
