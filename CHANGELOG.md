# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Added

- Initialize the three-crate `astercurl` workspace (`astercurl-types`, `astercurl-proto`, `astercurl`) and CI workflows.
- Implement Layer 0 `astercurl-types` wire models and `serde` / `strict-serde` codecs for AsterDEX V3 (`Decimal` seam, native `packvec` `ThinVec<T>` and `Utf8Bytes` with `vitrina` support, strongly-typed IDs and EVM/Solana wallet primitives, closed and open enums, negative integer `ErrorCode` and `ApiError`, Futures V3 REST models including 12-tuple `Kline`, Chase/Strategy/Guarded Cancel/MMP, Aster Code builder authorization and reporting models, Spot V3 models, Aster Chain privacy/transfer/staking models, and WebSocket control/market/user stream events with out-of-order JSON key support).
