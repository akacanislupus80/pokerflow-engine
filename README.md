# pokerflow-engine

The solver engine behind [PokerFlow](https://github.com/akacanislupus80/pokerflow-engine), published under **AGPL-3.0-or-later**.

This is a fork of [b-inary/postflop-solver](https://github.com/b-inary/postflop-solver) by Wataru
Inariba, taken at the last upstream commit before development was suspended. See
[NOTICE.md](./NOTICE.md) for provenance and for why this lives in its own repository.

## Why it is public

Every serious poker solver on the market is a black box. When a study tool tells you to check-raise
32% of the time, you have no way to check the number, and when an AI explains that number in fluent
prose the opacity only compounds. Publishing the engine means the arithmetic under our product is
inspectable, and `BENCHMARKS.md` reports how it compares against PioSOLVER and GTO+ on the same
spots.

## Layout

```
crates/postflop-solver/   the fork itself — discrete-CFR solver, suit isomorphism, 16-bit mode
crates/engine-proto/      the JSON wire format and the solve driver; the entire public surface
wasm/                     WebAssembly bindings, published as @pokerflow/engine-wasm
```

Both the browser build and the server build call the same `run_solve`, so a spot solved on a
phone, on a laptop or in the precompute farm yields the same artifact.

## Building

```bash
cargo test --release                                        # native, single-threaded, reproducible
cargo build --release -p pokerflow-engine-wasm \
  --target wasm32-unknown-unknown                           # browser module
```

Enable the `threads` feature for multi-threaded solving. It requires a cross-origin isolated
document in the browser (`COOP: same-origin` plus a COEP header) so `SharedArrayBuffer` is
available.

## Reproducibility

Tests and the library pipeline run single-threaded on purpose. Multi-threaded accumulation
reorders floating-point additions, so it is not bit-reproducible — and a cached solve artifact is
only safe to reuse if the same request always produces the same bytes.

`crates/engine-proto/tests/golden.rs` pins reference spots whose expected results follow from the
rules of poker rather than from this solver's own output. If a change moves those numbers, that is
a finding to investigate, not a snapshot to re-record.

## Fork changes

- `action_tree.rs`: child lookups take an explicit reference before indexing. Indexing through a
  raw pointer relied on an implicit autoref, which current compilers reject under
  `dangerous_implicit_autorefs`. Behaviour is unchanged.
- `bincode` is no longer enabled. It is only used by the engine's save/load path, and upstream
  pins a release candidate whose traits changed incompatibly in the 2.0 release. Solve artifacts
  use our own portable format.
