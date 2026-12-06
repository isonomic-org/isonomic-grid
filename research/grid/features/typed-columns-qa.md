# Typed columns: QA plan

Feature: [typed-columns.md](typed-columns.md). Layers: `H` headless test, `V` headless window test, `M` by hand. "Covers" names the requirement.

## Fixtures

- **T-ALL**: one column of each of the fourteen storage types, ten rows; row 3 is null in every column.
- **T-NUM**: integer, float and decimal columns holding: minimum and maximum 64-bit integers, `0`, `-0.0`, not-a-number, both infinities, `0.1 + 0.2`, decimals `1.10` and `1.1`, null.
- **T-CHOICE**: a choice column with options `Low, Medium, High` in that order, and a multiple-choice column over the same options.
- **T-TIME**: dates `0001-01-01`, `1970-01-01`, `2024-02-29`, `9999-12-31`; date-times at the epoch, one microsecond before it, and with fractions.
- **F-CSV**: delimited files named in the cases; each is a literal in the test.

## 1. Storage and null

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| TYPE-Q1 | H | B1 | For each type in T-ALL, push a value of every other type | Each is refused with `WrongType` naming the column; the table is unchanged |
| TYPE-Q2 | H | B1, E15 | Push an integer into a float column; a float into an integer column | First accepted and read back as float; second refused |
| TYPE-Q3 | H | B2 | Read row 3 of T-ALL in every column | `Null` in each; `is_null` true; no column reports zero, false or empty text |
| TYPE-Q4 | H | B2 | Set a non-null cell to null in each type, then read | Null; the validity of neighbours is unchanged |
| TYPE-Q5 | H | B1 | Set a cell, then read through `Table::get` and through a page from the source | Same value both ways |
| TYPE-Q6 | H | B1 | Read row and column indices past the end | Null or `None`; no panic |
| TYPE-Q7 | H | E14 | Push text one byte over the cell limit, and exactly at it | First refused with `Limit`; second stored |
| TYPE-Q8 | H | B3 | Build a table with zero columns, and with the column limit plus one | First is valid and empty; second refused with `Limit` |

## 2. Format

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| TYPE-Q9 | H | B4 | Format null in every type | Empty text |
| TYPE-Q10 | H | B4 | Format `true`, `false` | `true`, `false` |
| TYPE-Q11 | H | B4 | Format the integers in T-NUM | Exact digits, including both 64-bit bounds |
| TYPE-Q12 | H | B4, E7 | Format not-a-number, infinities, `-0.0` | Stable text for each, the same on every platform |
| TYPE-Q13 | H | B4, E8 | Format decimals `1.10`, `1.1`, `-0.05`, mantissa 5 scale 3, scale 0 | `1.10`, `1.1`, `-0.05`, `0.005`, no point |
| TYPE-Q14 | H | B4 | Format a decimal with the largest scale and a negative mantissa of one digit | Leading zeros filled, sign once, no panic |
| TYPE-Q15 | H | B4 | Format each date in T-TIME | `YYYY-MM-DD`, four-digit year, zero-padded |
| TYPE-Q16 | H | B4, B15 | Format each date-time in T-TIME | ISO form ending in `Z`; a fraction only when non-zero; the instant before the epoch is `1969-12-31T23:59:59.999999Z` |
| TYPE-Q17 | H | B4 | Format a choice by index, and multiple choices | The label; labels joined by `;` |
| TYPE-Q18 | H | E13 | Format a choice index with no option | The index as digits; no panic |
| TYPE-Q19 | H | B4 | Format bytes `[0, 255, 16]` and empty bytes | `00ff10`; empty text |
| TYPE-Q20 | H | B4 | Format a duration of 1.5 seconds and of zero | `1.5`, `0` |

## 3. Parse

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| TYPE-Q21 | H | B5 | For every value in T-ALL, T-NUM, T-CHOICE and T-TIME: format, then parse with the same column | The same value (not-a-number compares as the same class) |
| TYPE-Q22 | H | E2 | Parse empty text and `"   "` in each non-text type | Null |
| TYPE-Q23 | H | E1 | Parse empty text and `"  "` in a text column | Null for empty; the two spaces kept as text. Change the expectation if open question 1 is decided the other way |
| TYPE-Q24 | H | B5 | Parse `" 42 "` as integer; `" a "` as text | 42; text keeps its spaces |
| TYPE-Q25 | H | B5 | Parse `yes, YES, True, 1, no, 0, FALSE` as yes-or-no; then `maybe`, `2`, `y` | The first seven parse; the rest are refused naming the type |
| TYPE-Q26 | H | B5 | Parse `+5`, `-0`, `1_000`, `1,000`, `1.0`, `0x10`, `١٢` as integer | `5` and `0` parse; the rest are refused |
| TYPE-Q27 | H | E6 | Parse `9223372036854775808` as integer | Refused; no wrap-around |
| TYPE-Q28 | H | E4 | Parse `nan`, `NaN`, `inf`, `-infinity`, `1e400`, `1e-400`, `.5`, `5.` as float | Record what each gives; pin it. `1e400` must not panic |
| TYPE-Q29 | H | E8 | Parse `1.10`, `-.5`, `1e2`, `1.2.3`, sixty digits, as decimal | First parses with scale 2; exponent form, two points and overflow are refused |
| TYPE-Q30 | H | E9 | Parse `2026-02-30`, `2026-13-01`, `2026-00-10`, `0000-01-01`, `-0001-01-01`, `2026-1-5`, `20260105`, `2024-02-29`, `2023-02-29` as date | Only `2024-02-29` parses, unless short forms are accepted on purpose: then pin which |
| TYPE-Q31 | H | E10 | Parse `2026-03-01T10:00:00Z`, the same with `+02:00`, with no zone, with a space instead of `T`, with `.5` and with seven fraction digits | UTC instants; the offset form is two hours earlier; pin what the last three give |
| TYPE-Q32 | H | E10 | Parse `2026-03-01T24:00:00Z`, `T23:59:60Z`, `T10:61:00Z` | Refused |
| TYPE-Q33 | H | E11 | Parse `medium`, `MÉDIUM`, ` High ` and `Urgent` in T-CHOICE | The first three give indices 1, 1, 2; the last is refused |
| TYPE-Q34 | H | E12 | Parse `Low;High`, `Low; High`, `Low;;High`, `Low;Low`, `;` as multiple choice | First two give `[0, 2]`; pin the rest and never panic |
| TYPE-Q35 | H | E16 | Parse `00ff`, `0`, `zz`, `00 ff`, upper-case `FF` as bytes | First parses; odd length and non-hex are refused; pin the others |
| TYPE-Q36 | H | B5 | Parse `abc` as a reference; `18446744073709551616` | Both refused |
| TYPE-Q37 | H | B5 | Read a refusal's message for each type | Names the expected type and quotes the text; no internal names |
| TYPE-Q38 | H | rule 1 | Parse 10,000 seeded random byte strings (as lossy text) in every type | No panic; each result is a value the column accepts, or a refusal |
| TYPE-Q39 | H | rule 1 | Parse text holding a NUL, a lone surrogate replacement, right-to-left marks and a megabyte of digits | No panic |

## 4. Compare and operators

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| TYPE-Q40 | H | B6 | Compare every pair of values in T-NUM within its column | A total order; `-0.0` equals `0.0`; not-a-number above every number; null above all |
| TYPE-Q41 | H | B6, E8 | Compare decimals `1.10` and `1.1`; `0.3` and the float `0.1 + 0.2` in their own columns | Equal; the float is not equal to `0.3` |
| TYPE-Q42 | H | B6 | Sort T-CHOICE by the choice column, options order `Low, Medium, High` | Low, Medium, High; not alphabetical |
| TYPE-Q43 | H | B6 | Reorder the options to `High, Low, Medium` and sort again | The new order, with no change to stored indices' meaning beyond the declared reorder |
| TYPE-Q44 | H | B6 | Compare dates and date-times across the epoch | Earlier is less; negative day counts order correctly |
| TYPE-Q45 | H | B7 | Filter a number column with "contains" | Refused with `Unsupported`, or an empty match stated in the specification; never a panic |
| TYPE-Q46 | H | B7 | Sum a date column; average a text column | Refused or null, as the type's list says |
| TYPE-Q47 | H | B7 | Ask each built-in type for its operators and aggregates | Matches the table in the specification; text has no sum; numbers have no "contains" |

## 5. Inference and import

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| TYPE-Q48 | H | B11 | Import columns holding only: integers; floats; `true/false`; ISO dates; ISO date-times; words | Integer, float, yes-or-no, date, date-time, text |
| TYPE-Q49 | H | B11 | A column of integers with one empty field | Integer, with a null |
| TYPE-Q50 | H | B11 | A column of only empty fields; a file with a header and no rows | Text; an empty table with text columns |
| TYPE-Q51 | H | E5 | A column of `1` and `0` | Integer |
| TYPE-Q52 | H | E3 | A column of `007`, `010`, `123` | Text once the guard lands; until then the test pins integer and names open question 2 |
| TYPE-Q53 | H | E4 | A column of `inf`, `nan`, `Infinity` | Text once the guard lands |
| TYPE-Q54 | H | E6 | A column with `9223372036854775808` and small integers | Not integer; decimal if it is tried, else float; pin it |
| TYPE-Q55 | H | B11 | A column of integers with one `1.5` | Float; the integers widen |
| TYPE-Q56 | H | B11 | A column of dates with one date-time | Text today (neither type fits all); pin it |
| TYPE-Q57 | H | B11 | 100,000 integers then one word in the last row | Text; no value lost |
| TYPE-Q58 | H | B11 | Short rows, long rows, a duplicate header, an empty header | Padded with nulls; cut; headers made unique or refused, never a panic |
| TYPE-Q59 | H | B11 | A byte-order mark, CRLF line ends, quoted fields with delimiters and new lines | Read correctly; the mark is not part of the first header |

## 6. Registry and definitions

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| TYPE-Q60 | H | B12 | Look up each built-in `TypeId` | Found; storage type as documented |
| TYPE-Q61 | H | B12 | Register a type under a name already used | Refused; the first stays |
| TYPE-Q62 | H | B12 | Serialize the registry and a `ColumnSpec`, then read them back | Equal; no function pointers in the output |
| TYPE-Q63 | H | B13 | Declare a type as data over decimal with a currency pattern | Formats with the symbol; sorts and sums as decimal |
| TYPE-Q64 | H | B13 | Declare a type whose base is unknown, or whose options are malformed | An error value; nothing registered |
| TYPE-Q65 | H | B12 | Open a table whose column names a type that is not registered | The column falls back to its storage type's built-in and reports it |
| TYPE-Q66 | H | B14 | Dry-run text to integer over `1, 2, x, null` | Converts 2, loses 1, null stays null; nothing is changed |
| TYPE-Q67 | H | B14 | Retype, then undo | Every original value is back, including the one that did not convert |

## 7. Paint, edit and defaults in the view

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| TYPE-Q68 | V | B4, B10 | Open T-ALL; read each column's alignment | Numbers at the end; text and dates at the start; yes-or-no centred once it has a painter |
| TYPE-Q69 | V | B8 | Draw a text cell narrower than its text | Truncated with an ellipsis; no glyph outside the cell |
| TYPE-Q70 | V | B8 | Draw a yes-or-no column | A checkbox per non-null cell; a null cell is empty, not unchecked |
| TYPE-Q71 | V | B8 | Draw T-CHOICE | One pill per choice; multiple choices truncate with a count when they do not fit |
| TYPE-Q72 | V | B9 | Press Enter on a cell of each type | The editor for the type opens exactly over the cell |
| TYPE-Q73 | V | B9, B5 | Type `abc` into an integer cell and press Enter | The cell stays open and marked; the value is unchanged; the refusal names the type |
| TYPE-Q74 | V | B5 | Paste `1\tabc` across an integer and a text column, then across two integer columns | First applies; second changes nothing and reports the reject |
| TYPE-Q75 | V | B10 | Open a table with no saved widths | Each column starts at its type's default width |
| TYPE-Q76 | V | perf | Scroll T-ALL at one million rows and count formats per frame | No cell is formatted twice for one data version |
| TYPE-Q77 | M | B8 | Look at every painter in the light and the dark theme at each density | Legible; pills and checkboxes use theme colours; nothing clipped |
| TYPE-Q78 | M | a11y | Read T-ALL with a screen reader once the semantic shadow exists | Each cell reads its formatted text; null reads "empty"; a refusal is announced |

## Exit criteria

- Every `H` and `V` case is a passing test, named by its ID.
- Cases marked "pin" have their observed result written into the test and into the feature file.
- `cargo run --release -p grid-query --example bench` shows no change in sort or filter time after the registry lands.
