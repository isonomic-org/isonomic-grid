// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

import { save } from './record.mjs';

const cases = [];
function record(id, fn, input, ok) {
  cases.push({ id: id + '-' + fn, fn, input, ok, tags: ['trap:date'] });
}
for (const text of ['0000-01-01', '0099-12-31', '1582-10-04', '1900-03-01',
  '1969-12-31', '1970-01-01', '2000-02-29', '2024-02-29', '9999-12-31']) {
  const date = new Date(text + 'T00:00:00Z');
  const days = date.getTime() / 86400000;
  const parts = [date.getUTCFullYear(), date.getUTCMonth() + 1, date.getUTCDate()];
  record(text, 'from_days', days, parts);
  record(text, 'to_days', parts, days);
  record(text, 'format', days, date.toISOString().slice(0, 10));
  record(text, 'parse', text, days);
}
for (const text of ['1969-12-31T23:59:59.999Z', '1970-01-01T00:00:00Z',
  '2024-03-10T01:59:59-05:00', '2024-03-10T03:00:00-04:00',
  '2024-11-03T01:30:00-04:00', '2024-11-03T01:30:00-05:00']) {
  record(text, 'micros', text, Date.parse(text) * 1000);
}
// Serializing an invalid instant raises a named error, unlike Date.parse.
for (const [fn, input] of [
  ['parse', '2024-00-01'], ['parse', '2024-13-01'], ['parse', '2024-01-32'],
  ['micros', '2024-01-01T25:00:00Z'], ['micros', '2024-01-01T00:60:00Z'],
  ['micros', '2024-01-01T00:00:00+24:00']
]) {
  try {
    new Date(input).toISOString();
  } catch (error) {
    if (!(error instanceof RangeError)) throw error;
    cases.push({ id: 'invalid-' + input, fn, input, throws: error.name, tags: ['trap:errors'] });
    continue;
  }
  throw new Error('Expected an invalid instant: ' + input);
}
save('format-date', cases, 0);
