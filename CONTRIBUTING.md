# Contributing

The specification is in [`docs/spec.md`](docs/spec.md). When the code and the specification disagree, fix one of them in the same pull request.

## Build and check

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test              # headless crates; no GPU needed
cargo test --workspace  # adds the view crate, in a headless window
cargo xtask deps        # headless crates stay headless
cargo xtask sizes       # every file under 20 KB
```

The headless tests replay all five [reference sets](tools/reference-recorder/README.md#test-plan) from committed files. See the [update policy](docs/spec.md#updating-the-offline-comparison-cases) before changing a case or a runtime pin.

The view crates need the component library's system dependencies; on Linux those are the usual windowing, font and Vulkan development packages.

## Changes

- A change in behavior comes with a test.
- A change to the query pipeline comes with numbers from `cargo run --release -p grid-query --example bench`.
- Tests are hermetic: no network, no real timers, no randomness without a fixed seed.

The design rules the code follows are in [`docs/spec/foundations.md`](docs/spec/foundations.md) and [`docs/spec/semantics.md`](docs/spec/semantics.md).
