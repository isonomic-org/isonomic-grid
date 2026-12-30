// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

import { save } from './record.mjs';

const collator = new Intl.Collator('en-US', { caseFirst: 'upper', numeric: false });
const cases = [];
function record(id, fn, input, ...tags) {
  const ok = fn === 'compare' ? Math.sign(collator.compare(...input)) :
    input.map((_, i) => i + 1).sort((a, b) => collator.compare(input[a - 1], input[b - 1]));
  cases.push({ id, fn, input, ok, tags });
}

record('accent', 'compare', ['é', 'f'], 'trap:collation');
record('case', 'compare', ['A', 'a'], 'trap:case');
record('combining', 'compare', ['e\u0301', 'f'], 'trap:normalisation');
record('digit-runs', 'compare', ['item 2', 'item 10'], 'trap:collation');
record('empty', 'compare', ['', 'a'], 'trap:sort');
record('equal', 'compare', ['字', '字'], 'trap:sort');
record('greek', 'compare', ['β', 'α'], 'trap:collation');
record('hebrew', 'compare', ['א', 'ב'], 'trap:collation');
record('punctuation', 'compare', ['a-b', 'ab'], 'trap:collation');
record('stable', 'sort', ['bob', 'Alice', 'alice', 'bob', 'Élodie', 'eve'], 'trap:sort');
record('supplementary', 'compare', ['😀', '😁'], 'trap:index');
const seed = 6801;
let state = seed;
const words = ['z', 'Äpfel', 'Ω', 'b', 'Étage', 'a', '中', 'item 10', 'item 2'];
function next(limit) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return state % limit;
}
const sample = Array.from({ length: 32 }, () => words[next(words.length)]);
record('mixed', 'sort', sample, 'trap:sort', 'trap:collation');
// Shuffle a complete sample so every run includes every sequence and a tie.
function shuffled(id, values, tag) {
  const input = [...values, values[0]];
  for (let i = input.length - 1; i > 0; i--) {
    const j = next(i + 1);
    [input[i], input[j]] = [input[j], input[i]];
  }
  record(id, 'sort', input, 'trap:sort', tag);
}

shuffled('combining-marks', ['a\u0308', 'e\u0301', 'n\u0303', 'o\u0302'], 'trap:normalisation');
shuffled('emoji-sequences', ['👨‍💻', '👩‍💻', '👩‍🔬', '👩‍🚀'], 'trap:index');
shuffled('bidi', ['אב 1', 'אב 2', 'גד 1', 'גד 2'], 'trap:collation');
shuffled('controls', ['a\0b', 'a\0c', 'b\tc', 'b\td'], 'trap:collation');
// English sorts these vowels before z, while Swedish places them after z.
shuffled('english-vowels', ['ä', 'ö', 'z'], 'trap:locale');
save('sort-collation', cases, seed, ['case_first = "upper"', 'numeric = false']);
