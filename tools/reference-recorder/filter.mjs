// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

import { save } from './record.mjs';

const rows = ['Café', null, 'CAFÉ', 'caFe\u0301', '☕ café', 'ß', '😀ab', 'a.b', '', 'א', 'α', 'Ι'];
const fold = s => s.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '');
const cases = [];
for (const [id, needle, tag] of [
  ['accent', 'cafe', 'normalisation'], ['astral', '😀', 'index'],
  ['bidi', 'א', 'case'], ['empty-result', 'absent', 'errors'],
  ['greek', 'Α', 'case'], ['literal', '.', 'regex'],
  ['sharp-s', 'ß', 'case'], ['iota', 'ι', 'case']
]) {
  for (const fn of ['matches', 'search']) {
    const input = { rows, needle: fn === 'search' ? '\u2028' + needle + ' ' : needle };
    const ok = rows.flatMap((s, i) => s !== null && fold(s).includes(fold(needle)) ? [i + 1] : []);
    const tags = ['trap:' + tag];
    if (fn === 'search') tags.push('trap:whitespace');
    cases.push({ id: id + '-' + fn, fn, input, ok, tags });
  }
}
save('filter', cases, 0);
