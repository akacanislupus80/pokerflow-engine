# Origin and licence

This repository is a fork of [b-inary/postflop-solver](https://github.com/b-inary/postflop-solver)
by Wataru Inariba, taken at commit `9d1509fe5077d019825f833eed04b16d342dfda1` (2023-10-01), the
last upstream commit before development was suspended. Upstream permits forking and the work is
licensed **AGPL-3.0-or-later**; this fork keeps that licence.

## Why this is a separate repository

The AGPL's network clause reaches any modified version made available to users over a network.
Keeping the engine here — with its own licence, its own history and its own release artifacts —
and consuming it from the application only as **published artifacts** (the npm package
`@pokerflow/engine-wasm` and the container image `solver-service`) keeps the application a
separate program communicating over a documented interface.

Practical rules that follow, enforced in the application's CI:

- No source from this repository is ever vendored into the application repository.
- The application imports the engine through exactly one module, `@pokerflow/solver-client`.
- The wire types are **re-declared** application-side rather than imported from here, so the
  interface itself carries no code from this repository.

Any modification made here is published here. That includes work not present upstream, such as
ICM-aware terminal-node utilities.

This note records engineering intent and is not legal advice; the arrangement is reviewed by
counsel before launch.
