// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename } from 'node:path';

process.env.TZ = 'UTC';
const sha = data => createHash('sha256').update(data).digest('hex');
const lock = readFileSync(new URL('runtime.lock.json', import.meta.url));
const { sha256, ...pins } = JSON.parse(lock);
const binaries = [process.execPath, ...process.report.getReport().sharedObjects];
for (const [key, version] of Object.entries(pins)) assert.equal(process.versions[key], version);
for (const [name, hash] of Object.entries(sha256)) {
  const path = binaries.find(file => basename(file) === name);
  assert.ok(path, name);
  assert.equal(sha(readFileSync(path)), hash, name);
}

const args = process.argv.slice(2);
assert.ok(args.length === 1 && ['--check', '--write'].includes(args[0]));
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
const sample = Array.from({ length: 32 }, () => {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return words[state % words.length];
});
record('mixed', 'sort', sample, 'trap:sort', 'trap:collation');
cases.sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
const lines = cases.map(row => JSON.stringify(row) + '\n').join('');
const manifest = [
  'schema = 1', 'area = "sort-collation"', 'locale = "en-US"', 'case_first = "upper"',
  'numeric = false', 'time_zone = "UTC"', 'offsets = "none"', 'seed = ' + seed,
  ...Object.entries(pins).map(([key, value]) => key + ' = "' + value + '"'),
  'licences = ["MIT", "Unicode-DFS-2016"]', 'runtime_lock_sha256 = "' + sha(lock) + '"',
  '[files."cases.jsonl"]', 'count = ' + cases.length, 'sha256 = "' + sha(lines) + '"', ''
].join('\n');
for (const [name, data] of [['cases.jsonl', lines], ['manifest.toml', manifest]]) {
  const url = new URL('../../corpus/reference/sort-collation/' + name, import.meta.url);
  if (args[0] === '--check') assert.equal(readFileSync(url, 'utf8'), data, name);
  else writeFileSync(url, data);
  console.log(args[0], name, sha(data));
}
