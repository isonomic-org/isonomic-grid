# Text order reference

Run `node tools/reference-recorder/sort.mjs --check` from the repository root to compare the generated output with the committed files. Recording is offline and uses only built-in modules. The runtime lock identifies Ubuntu 24.04 arm64 packages nodejs and libnode109 18.19.1+dfsg-6ubuntu5 and libicu74 74.2-1ubuntu3.3 by binary digest. A different runtime is refused. Use an isolated environment when reproducing these historical versions.

For a pin change, update the lock separately, run with `--write`, then inspect every changed answer before committing. Never edit the case file by hand. The normal Rust test `cargo test -p grid-query --test sort_reference` reads only the checked-in cases and needs no Node installation.

The reference is English collation with uppercase first and numeric comparison off. A comparison records its sign. A stable sort records the original one-based row IDs, including ties. No offsets or clock values enter these cases. The seed controls the mixed-script sample. Every case must match. Grid sorts by folded text then bytes as described in [the comparison rules](../../docs/spec/semantics.md). These examples cover the intersection of those orders and do not establish general locale equivalence.
