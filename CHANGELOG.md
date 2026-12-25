# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Changed

- **Breaking:** `SyncHttpClient` and `AsyncHttpClient` `execute`, `execute_with_codec`, `execute_signed`, and `execute_signed_with_codec` now decode through `RawHttpResponse::decode_with` and return `http::Response<Op::Response>` (call `.into_body()` for the decoded value), preserving HTTP status, version, and headers on success.
- **Breaking:** `HttpClientError::Decode` now holds `FailedResponse<DecodeError>` (re-exported at `astercurl::FailedResponse`, `astercurl::http::FailedResponse`, and `astercurl::transport::FailedResponse`) instead of a bare `DecodeError`, preserving the full `RawHttpResponse` on decode failure.
- **Breaking:** `astercurl::http::parse_response_headers` now accepts `&http::HeaderMap` instead of `&RawHttpResponse`, allowing callers to parse `X-MBX-*` and `Retry-After` headers from both successful `http::Response` and failed `FailedResponse` responses.

### Added

- Initialize the three-crate `astercurl` workspace (`astercurl-types`, `astercurl-proto`, `astercurl`) and CI workflows.
- Implement Layer 0 `astercurl-types` wire models and `serde` / `strict-serde` codecs for AsterDEX V3 (`Decimal` seam, native `packvec` `ThinVec<T>` and `Utf8Bytes` with `vitrina` support, strongly-typed IDs and EVM/Solana wallet primitives, closed and open enums, negative integer `ErrorCode` and `ApiError`, Futures V3 REST models including 12-tuple `Kline`, Chase/Strategy/Guarded Cancel/MMP, Aster Code builder authorization and reporting models, Spot V3 models, Aster Chain privacy/transfer/staking models, and WebSocket control/market/user stream events with out-of-order JSON key support).
- Implement Layer 1A transport-blind `astercurl-proto` core on `tidecurl-utils`: Mainnet/Testnet multi-host endpoint configuration (`fapi`/`sapi`/`chainapi`/`fstream`/`sstream`), zero-crypto two-phase V3 EIP-712 `AsterSignTransaction` agent signing and main-wallet approval seams with microsecond `NonceTracker`, `X-MBX-*` response header parsing and sliding-window rate-limit budgets, Futures V3 / Builder / Spot V3 / Aster Chain REST operations, WebSocket `WsSession` state machine with listenKey keepalive scheduling, and strict `pu == prev.u` `L2BookState`.
- Implement Layer 2 `astercurl` HTTP and WebSocket clients on `tidecurl-transport = "0.0.1"`: generic `SyncHttpClient` / `AsyncHttpClient` with `UreqHttpClient` (`ureq`) and `ReqwestHttpClient` (`reqwest`) drivers, multi-host routing (`fapi` / `sapi` / `chainapi`), `execute_signed` two-phase V3 agent signing, `X-MBX-*` response header parsing, and generic `SyncWsClient` / `AsyncWsClient` with `TungsteniteWsClient` (`tungstenite`) and `TokioTungsteniteWsClient` (`tokio-tungstenite`) drivers covering combined, raw, and `listenKey` user streams.
