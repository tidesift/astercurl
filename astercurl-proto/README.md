<div align="center">

<h1>astercurl-proto</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**Transport-blind Sans-I/O protocol core for AsterDEX.**

Typed REST operations, WebSocket state machines, and protocol/signing codecs — no sockets, no async runtime, no system clock.

</div>

---

## What it is

`astercurl-proto` is the transport-blind Sans-I/O protocol layer for AsterDEX. It owns no sockets,
threads, async runtime, or system clock, allowing callers to drive the exact same protocol and
signing logic across async/sync HTTP & WebSocket clients, WebAssembly, or deterministic offline
tests.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## Disclaimer

This project is an independent, unofficial open-source SDK developed by the TideSift Authors. It is not affiliated with, endorsed by, sponsored by, or officially connected to Aster or any of its affiliates. All product names, trademarks, and registered trademarks are the property of their respective owners.

This software is provided "as is" and "as available", without warranty of any kind, express or implied, including but not limited to warranties of merchantability, fitness for a particular purpose, accuracy, reliability, or uninterrupted operation.

Digital asset, perpetual futures, and derivatives trading involve substantial risk of loss and are not suitable for every user. You are solely responsible for your API credentials, private keys, trading strategies, order execution, risk management, and compliance with Aster's terms of service and applicable laws and regulations in your jurisdiction. Test thoroughly on testnet (where available) or with small amounts before using real funds.

Nothing in this repository constitutes financial, investment, legal, or tax advice. To the maximum extent permitted by applicable law, the authors and contributors shall not be liable for any direct, indirect, incidental, special, consequential, or punitive damages, including trading losses, missed executions, liquidations, or loss of funds or data, arising out of or in connection with the use of or inability to use this software, even if advised of the possibility of such damages.

## License

`astercurl-proto` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](../LICENSE-APACHE), [LICENSE-MIT](../LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[github-badge]: https://img.shields.io/badge/github-tidesift%2Fastercurl-78350F?style=flat-square&logo=github&logoColor=FBBF24&labelColor=1A140B
[crates-badge]: https://img.shields.io/crates/v/astercurl-proto?style=flat-square&logo=rust&logoColor=FBBF24&label=crates.io&labelColor=1A140B&color=D97706
[docs-badge]: https://img.shields.io/docsrs/astercurl-proto?style=flat-square&logo=docsdotrs&logoColor=FBBF24&label=docs.rs&labelColor=1A140B&color=B45309
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/astercurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=FBBF24&label=ci&labelColor=1A140B
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/astercurl?style=flat-square&logo=codecov&logoColor=F59E0B&label=coverage&labelColor=1A140B
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-3D2E16?style=flat-square&labelColor=1A140B

[github-url]: https://github.com/tidesift/astercurl
[crates-url]: https://crates.io/crates/astercurl-proto
[docs-url]: https://docs.rs/astercurl-proto
[ci-url]: https://github.com/tidesift/astercurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/astercurl
