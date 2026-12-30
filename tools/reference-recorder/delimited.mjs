// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { save } from './record.mjs';

const path = fileURLToPath(new URL('delimited.py', import.meta.url));
const output = execFileSync('/usr/bin/python3', ['-I', '-B', path], { encoding: 'utf8' });
const { cases, pins } = JSON.parse(output, (key, value) => {
  if (Number.isInteger(value) && !Number.isSafeInteger(value)) {
    throw new RangeError('Untagged integer outside the safe range at ' + key);
  }
  return value;
});
save('delimited', cases, 0, Object.entries(pins).map(([k, v]) => k + ' = "' + v + '"'));
