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
export function save(area, cases, seed, options = []) {
  cases.sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
  const lines = cases.map(row => JSON.stringify(row) + '\n').join('');
  const manifest = [
    'schema = 1', 'area = "' + area + '"', 'locale = "en-US"', ...options,
    'time_zone = "UTC"', 'offsets = "none"', 'seed = ' + seed,
    ...Object.entries(pins).map(([key, value]) => key + ' = "' + value + '"'),
    'licences = ["MIT", "Unicode-DFS-2016"]', 'runtime_lock_sha256 = "' + sha(lock) + '"',
    '[files."cases.jsonl"]', 'count = ' + cases.length, 'sha256 = "' + sha(lines) + '"', ''
  ].join('\n');
  for (const [name, data] of [['cases.jsonl', lines], ['manifest.toml', manifest]]) {
    const url = new URL('../../corpus/reference/' + area + '/' + name, import.meta.url);
    if (args[0] === '--check') assert.equal(readFileSync(url, 'utf8'), data, name);
    else writeFileSync(url, data);
    console.log(args[0], name, sha(data));
  }
}
