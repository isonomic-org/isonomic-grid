// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::rows::Slot;
use crate::{Value, fold};

/// A text column, dictionary-encoded: each distinct string is kept
/// once, and a row holds its code.
///
/// Sorting, grouping and filtering work on the dictionary and then on
/// codes, so their cost follows the number of distinct strings, not
/// the number of rows. The dictionary's sort order is computed once
/// and kept until a new string arrives.
#[derive(Clone, Debug, Default)]
pub struct TextColumn {
    codes: Vec<u32>,
    valid: Vec<bool>,
    dict: Vec<Arc<str>>,
    lookup: HashMap<Arc<str>, u32>,
    ranks: OnceLock<Arc<Vec<u32>>>,
    natural: OnceLock<Arc<Vec<u32>>>,
    compared: Arc<Mutex<Option<ComparedRanks>>>,
}

/// The dictionary's ranks under one comparator, by its key.
type ComparedRanks = (usize, Arc<Vec<Option<u64>>>);

impl TextColumn {
    /// The number of rows.
    pub fn len(&self) -> usize {
        self.codes.len()
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }

    /// Whether a row holds text rather than null; a row past the end
    /// does not.
    pub fn is_valid(&self, row: usize) -> bool {
        self.valid.get(row).copied().unwrap_or(false)
    }

    /// Each row's code. A null row's code is meaningless.
    pub fn codes(&self) -> &[u32] {
        &self.codes
    }

    /// Whether each row holds text rather than null.
    pub fn validity(&self) -> &[bool] {
        &self.valid
    }

    /// The distinct strings, by code. Some may no longer be in use.
    pub fn dictionary(&self) -> &[Arc<str>] {
        &self.dict
    }

    /// The code of a string, if any row has ever held it.
    pub fn code_of(&self, text: &str) -> Option<u32> {
        self.lookup.get(text).copied()
    }

    /// The row's string. Callers have checked the row is in range.
    pub fn get(&self, row: usize) -> &Arc<str> {
        &self.dict[self.codes[row] as usize]
    }

    /// Each code's place in the folded sort order: by folded form,
    /// then by bytes. Distinct strings never share a rank.
    pub fn ranks(&self) -> Arc<Vec<u32>> {
        self.ranks
            .get_or_init(|| {
                let mut order: Vec<(String, &str, u32)> = self
                    .dict
                    .iter()
                    .enumerate()
                    .map(|(code, text)| (fold(text), &**text, code as u32))
                    .collect();
                order.sort_unstable();
                let mut ranks = vec![0; order.len()];
                for (rank, (_, _, code)) in order.iter().enumerate() {
                    ranks[*code as usize] = rank as u32;
                }
                Arc::new(ranks)
            })
            .clone()
    }

    /// Each code's place in natural order ([`crate::natural_cmp`]):
    /// digit runs as numbers, the rest as in [`Self::ranks`]. Kept
    /// apart from the default ranks, each until a new string arrives.
    pub fn natural_ranks(&self) -> Arc<Vec<u32>> {
        self.natural
            .get_or_init(|| {
                // Each string is folded and keyed once, not at every
                // comparison.
                let mut order: Vec<(Vec<u8>, String, &str, u32)> = (self.dict.iter())
                    .enumerate()
                    .map(|(code, text)| {
                        let folded = fold(text);
                        (crate::natural::natural_key(&folded), folded, &**text, code as u32)
                    })
                    .collect();
                order.sort_unstable();
                let mut ranks = vec![0; order.len()];
                for (rank, (.., code)) in order.iter().enumerate() {
                    ranks[*code as usize] = rank as u32;
                }
                Arc::new(ranks)
            })
            .clone()
    }

    /// The ranks of the order a column sorts in: natural or default.
    pub fn ranks_in(&self, natural: bool) -> Arc<Vec<u32>> {
        if natural { self.natural_ranks() } else { self.ranks() }
    }

    /// The dictionary's ranks under a comparator, as `rank` works them
    /// out from the strings by code; `None` for a string the comparator
    /// does not place. They are kept for one comparator, by `key` (such
    /// as its address), until a new string arrives, so a later sort by
    /// the same comparator does not compare again.
    pub fn ranks_by(
        &self,
        key: usize,
        rank: impl FnOnce(&[Arc<str>]) -> Vec<Option<u64>>,
    ) -> Arc<Vec<Option<u64>>> {
        let mut kept = self.compared.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((held, ranks)) = kept.as_ref()
            && *held == key
            && ranks.len() == self.dict.len()
        {
            return ranks.clone();
        }
        let ranks = Arc::new(rank(&self.dict));
        *kept = Some((key, ranks.clone()));
        ranks
    }

    fn intern(&mut self, text: &Arc<str>) -> u32 {
        if let Some(code) = self.lookup.get(text) {
            return *code;
        }
        let code = self.dict.len() as u32;
        self.dict.push(text.clone());
        self.lookup.insert(text.clone(), code);
        self.ranks = OnceLock::new();
        self.natural = OnceLock::new();
        self.compared = Arc::default();
        code
    }

    /// Writes a row; `row == len` appends.
    pub(crate) fn put(&mut self, row: usize, text: &Arc<str>, present: bool) {
        let code = if present { self.intern(text) } else { 0 };
        if row >= self.codes.len() {
            self.codes.push(code);
            self.valid.push(present);
        } else {
            self.codes[row] = code;
            self.valid[row] = present;
        }
    }

    pub(crate) fn remove(&mut self, row: usize) {
        self.codes.remove(row);
        self.valid.remove(row);
    }

    /// The column with its rows in a new order. The dictionary is
    /// kept, so codes and ranks stay valid.
    pub(crate) fn gather(mut self, order: &[Slot], fresh: &[&Value]) -> Self {
        let codes = std::mem::take(&mut self.codes);
        let valid = std::mem::take(&mut self.valid);
        self.codes.reserve(order.len());
        self.valid.reserve(order.len());
        for slot in order {
            match *slot {
                Slot::Old(row) => {
                    self.codes.push(codes[row]);
                    self.valid.push(valid[row]);
                }
                Slot::New(at) => {
                    let row = self.codes.len();
                    match fresh[at] {
                        Value::Text(text) => self.put(row, text, true),
                        _ => self.put(row, &Arc::from(""), false),
                    }
                }
            }
        }
        self
    }
}
