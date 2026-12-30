# Text order reference

Run `node tools/reference-recorder/sort.mjs --check` from the repository root to compare the generated output with the committed files. Recording is offline and uses only built-in modules. The runtime lock identifies Ubuntu 24.04 arm64 packages nodejs and libnode109 18.19.1+dfsg-6ubuntu5 and libicu74 74.2-1ubuntu3.3 by binary digest. A different runtime is refused. Use an isolated environment when reproducing these historical versions.

For a pin change, update the lock separately, run with `--write`, then inspect every changed answer before committing. Never edit the case file by hand. The normal Rust test `cargo test -p grid-query --test sort_reference` reads only the checked-in cases and needs no Node installation.

The reference is English collation with uppercase first and numeric comparison off. A comparison records its sign. A stable sort records the original one-based row IDs, including ties. No offsets or clock values enter these cases. The seed controls the mixed-script sample. Every case must match. Grid sorts by folded text then bytes as described in [the comparison rules](../../docs/spec/semantics.md). These examples cover the intersection of those orders and do not establish general locale equivalence.

## Plain numbers

Run `node tools/reference-recorder/number.mjs --check` to reproduce the ECMAScript Number and String outputs. Float parsing compares all 64 bits in big-endian hex. Formatting compares exact strings. Grid preserves negative zero and uses plain decimal notation even below 0.000001 so editable values can be copied without an exponent. The two intentional departures are pinned in the number fixture policy. Each exception records the exact Grid output as JSON in a TOML string. A newly matching answer or any other output fails the test.

Run `cargo test -p grid-formats --test number_reference` for the number replay. Both suites verify the case digest, runtime lock digest, count, binding names, ordering and exception IDs in Rust. Only development dependencies use the replay crate.

## Checking every set

From the repository root, run the following with the pinned builds available locally.

```sh
for set in sort number date filter delimited; do
  node "tools/reference-recorder/$set.mjs" --check || exit 1
done
```

Use `--write` only for the set being deliberately updated. The delimited recorder also checks the interpreter and CSV module digests listed in its manifest. The [update policy](../../docs/spec.md#updating-the-offline-comparison-cases) covers changes to inputs, pins and expected answers.
