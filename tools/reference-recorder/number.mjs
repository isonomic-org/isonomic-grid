// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

import { save } from './record.mjs';

// Decimal strings avoid rounding in the JSON reader. Parse results are
// big-endian IEEE 754 bits, including the sign bit of zero.
const cases = [];
function add(id, input, tag = 'number') {
  const n = Number(input);
  const bits = Buffer.alloc(8);
  bits.writeDoubleBE(n);
  const tags = ['trap:' + tag];
  cases.push({ id: 'parse-' + id, fn: 'parse', input, ok: bits.toString('hex'), tags });
  cases.push({ id: 'format-' + id, fn: 'format', input, ok: String(n), tags });
}
add('negative-zero', '-0');
add('zero', '0');
add('half', '2.5');
add('negative', '-123.125');
add('large', '9007199254740993', 'integer');
add('tiny', '0.000001');
add('threshold', '0.0000001');
add('exponent', '1.125e3');
add('rounded', '0.30000000000000004');
add('spaces', '\u00a0-7.5\u2028', 'whitespace');
add('positive-sign', '+33');
add('fraction', '.625');
add('nan', 'NaN');
add('whole', '123456789');
add('trailing', '1.00');
add('leading', '00023');
save('format-number', cases, 0);
