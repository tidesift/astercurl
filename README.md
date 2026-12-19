<div align="center">

<h1>astercurl</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**A Sans-I/O AsterDEX API client family for Rust.**

Pure `no_std` wire data models, transport-blind V3 Futures/Spot REST & WebSocket protocol and Aster Chain EIP-712 signing cores, pluggable HTTP & WebSocket drivers, and an optional CLI.

</div>

---

## Introduction

`astercurl` splits AsterDEX's wire models and protocol logic from I/O using a flat three-crate Sans-I/O
workspace architecture covering Futures V3, Spot V3, Chase and strategy orders, Aster Code builder attribution, and Aster Chain EIP-712 signing:

| Crate | Role |
|-------|------|
| [`astercurl`] | Umbrella facade re-exporting `astercurl-types`, `astercurl-proto`, and optional `tidecurl-transport` sync/async HTTP (`ureq` / `reqwest`) and WebSocket (`tungstenite` / `tokio-tungstenite`) clients |
| [`astercurl-proto`] | Transport-blind Sans-I/O protocol core (endpoint resolution, typed V3 Futures/Spot REST codecs, weight/rate-limit tracking, WS state machines, and Aster Chain EIP-712 signing) |
| [`astercurl-types`] | Pure `no_std` wire data models and `serde` / `strict-serde` codecs for AsterDEX's REST and WebSocket APIs |

## Status

**Pre-release (`0.0.1`).** Under active development; the public API may change before `1.0`.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## Disclaimer

This project is an independent, unofficial open-source SDK developed by the TideSift Authors. It is not affiliated with, endorsed by, sponsored by, or officially connected to Aster or any of its affiliates. All product names, trademarks, and registered trademarks are the property of their respective owners.

This software is provided "as is" and "as available", without warranty of any kind, express or implied, including but not limited to warranties of merchantability, fitness for a particular purpose, accuracy, reliability, or uninterrupted operation.

Digital asset, perpetual futures, and derivatives trading involve substantial risk of loss and are not suitable for every user. You are solely responsible for your API credentials, private keys, trading strategies, order execution, risk management, and compliance with Aster's terms of service and applicable laws and regulations in your jurisdiction. Test thoroughly on testnet (where available) or with small amounts before using real funds.

Nothing in this repository constitutes financial, investment, legal, or tax advice. To the maximum extent permitted by applicable law, the authors and contributors shall not be liable for any direct, indirect, incidental, special, consequential, or punitive damages, including trading losses, missed executions, liquidations, or loss of funds or data, arising out of or in connection with the use of or inability to use this software, even if advised of the possibility of such damages.

## License

`astercurl` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[`astercurl`]: https://crates.io/crates/astercurl
[`astercurl-proto`]: https://crates.io/crates/astercurl-proto
[`astercurl-types`]: https://crates.io/crates/astercurl-types
[github-badge]: https://img.shields.io/badge/github-tidesift%2Fastercurl-78350F?style=flat-square&logo=github&logoColor=FBBF24&labelColor=1A140B
[crates-badge]: https://img.shields.io/crates/v/astercurl?style=flat-square&logo=rust&logoColor=FBBF24&label=crates.io&labelColor=1A140B&color=D97706
[docs-badge]: https://img.shields.io/docsrs/astercurl?style=flat-square&logo=docsdotrs&logoColor=FBBF24&label=docs.rs&labelColor=1A140B&color=B45309
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/astercurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=FBBF24&label=ci&labelColor=1A140B
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/astercurl?style=flat-square&logo=codecov&logoColor=F59E0B&label=coverage&labelColor=1A140B
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-3D2E16?style=flat-square&labelColor=1A140B

[github-url]: https://github.com/tidesift/astercurl
[crates-url]: https://crates.io/crates/astercurl
[docs-url]: https://docs.rs/astercurl
[ci-url]: https://github.com/tidesift/astercurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/astercurl
