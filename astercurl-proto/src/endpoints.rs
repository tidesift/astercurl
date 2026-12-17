//! Validated AsterDEX V3 multi-host REST and WebSocket endpoint configuration built on
//! `tidecurl_utils::ValidatedEndpoint`.

use std::string::String;

use astercurl_types::{ListenKey, Utf8Bytes, ws::WsStreamName};
use tidecurl_utils::{ValidatedEndpoint, utf8_from_string};
use vitrina::View;

use crate::{
  error::{EndpointConfigError, EndpointUrlField},
  network::{EndpointHost, Network},
};

fn validate_rest(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_http_base(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

fn validate_ws(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  let ep =
    ValidatedEndpoint::parse_ws(raw).map_err(|reason| EndpointConfigError::new(field, reason))?;
  // Strip trailing slashes for consistent `/ws/<stream>` and `/stream?streams=...` assembly.
  let normalized = ep.as_str().trim_end_matches('/');
  ValidatedEndpoint::parse_ws(normalized).map_err(|reason| EndpointConfigError::new(field, reason))
}

/// Optional per-host URL overrides used to construct [`Endpoints`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(get(attrs(inline)))]
pub struct EndpointOptions {
  /// Target AsterDEX network supplying default URLs.
  #[view(get(const), with(attrs(inline)))]
  network: Network,
  /// Optional override for the Futures V3 REST base URL (`fapi`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  futures_rest_url: Option<String>,
  /// Optional override for the Spot V3 REST base URL (`sapi`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  spot_rest_url: Option<String>,
  /// Optional override for the Aster Chain V3 REST base URL (`chainapi`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  chain_rest_url: Option<String>,
  /// Optional override for the Futures WebSocket base URL (`fstream`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  futures_ws_url: Option<String>,
  /// Optional override for the Spot WebSocket base URL (`sstream`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  spot_ws_url: Option<String>,
}

impl EndpointOptions {
  /// Creates options targeting canonical AsterDEX URLs for `network`.
  #[inline]
  pub const fn official(network: Network) -> Self {
    Self {
      network,
      futures_rest_url: None,
      spot_rest_url: None,
      chain_rest_url: None,
      futures_ws_url: None,
      spot_ws_url: None,
    }
  }

  /// Validates all overrides and constructs resolved [`Endpoints`].
  #[inline]
  pub fn resolve(&self) -> Result<Endpoints, EndpointConfigError> {
    Endpoints::from_options(self)
  }
}

/// Validated multi-host base URLs for AsterDEX V3 REST and WebSocket endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Endpoints {
  network: Network,
  futures_rest: ValidatedEndpoint,
  spot_rest: ValidatedEndpoint,
  chain_rest: ValidatedEndpoint,
  futures_ws: ValidatedEndpoint,
  spot_ws: ValidatedEndpoint,
}

impl Endpoints {
  /// Returns canonical AsterDEX Mainnet endpoints.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_network(Network::Mainnet)
  }

  /// Returns canonical AsterDEX Testnet endpoints.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_network(Network::Testnet)
  }

  /// Returns canonical AsterDEX endpoints for `network`.
  pub fn for_network(network: Network) -> Self {
    Self {
      network,
      futures_rest: ValidatedEndpoint::parse_http_base(network.base_url(EndpointHost::FuturesRest))
        .expect("canonical futures REST URL is valid"),
      spot_rest: ValidatedEndpoint::parse_http_base(network.base_url(EndpointHost::SpotRest))
        .expect("canonical spot REST URL is valid"),
      chain_rest: ValidatedEndpoint::parse_http_base(network.base_url(EndpointHost::ChainRest))
        .expect("canonical chain REST URL is valid"),
      futures_ws: ValidatedEndpoint::parse_ws(network.base_url(EndpointHost::FuturesWs))
        .expect("canonical futures WS URL is valid"),
      spot_ws: ValidatedEndpoint::parse_ws(network.base_url(EndpointHost::SpotWs))
        .expect("canonical spot WS URL is valid"),
    }
  }

  /// Validates and constructs [`Endpoints`] from [`EndpointOptions`].
  pub fn from_options(options: &EndpointOptions) -> Result<Self, EndpointConfigError> {
    let network = options.network();
    let futures_rest = match options.futures_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::FuturesRest, url)?,
      None => validate_rest(
        EndpointUrlField::FuturesRest,
        network.base_url(EndpointHost::FuturesRest),
      )?,
    };
    let spot_rest = match options.spot_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::SpotRest, url)?,
      None => validate_rest(
        EndpointUrlField::SpotRest,
        network.base_url(EndpointHost::SpotRest),
      )?,
    };
    let chain_rest = match options.chain_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::ChainRest, url)?,
      None => validate_rest(
        EndpointUrlField::ChainRest,
        network.base_url(EndpointHost::ChainRest),
      )?,
    };
    let futures_ws = match options.futures_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::FuturesWs, url)?,
      None => validate_ws(
        EndpointUrlField::FuturesWs,
        network.base_url(EndpointHost::FuturesWs),
      )?,
    };
    let spot_ws = match options.spot_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::SpotWs, url)?,
      None => validate_ws(
        EndpointUrlField::SpotWs,
        network.base_url(EndpointHost::SpotWs),
      )?,
    };
    Ok(Self {
      network,
      futures_rest,
      spot_rest,
      chain_rest,
      futures_ws,
      spot_ws,
    })
  }

  /// Returns the target AsterDEX [`Network`].
  #[inline]
  pub const fn network(&self) -> Network {
    self.network
  }

  /// Returns the validated endpoint for `host`.
  #[inline]
  pub const fn endpoint_for(&self, host: EndpointHost) -> &ValidatedEndpoint {
    match host {
      EndpointHost::FuturesRest => &self.futures_rest,
      EndpointHost::SpotRest => &self.spot_rest,
      EndpointHost::ChainRest => &self.chain_rest,
      EndpointHost::FuturesWs => &self.futures_ws,
      EndpointHost::SpotWs => &self.spot_ws,
    }
  }

  /// Returns the normalized base URL string for `host`.
  #[inline]
  pub fn base_url_for(&self, host: EndpointHost) -> &str {
    self.endpoint_for(host).as_str()
  }

  /// Joins the validated base URL for `host` with a relative `path_and_query`.
  #[inline]
  pub fn resolve_url(&self, host: EndpointHost, path_and_query: &str) -> Utf8Bytes {
    self.endpoint_for(host).join_path_and_query(path_and_query)
  }

  /// Builds a raw single-stream WebSocket URL (`<ws_base>/ws/<stream>`).
  pub fn ws_raw_stream_url(&self, host: EndpointHost, stream: &WsStreamName) -> Utf8Bytes {
    let base = self.base_url_for(host);
    let mut out = String::with_capacity(base.len() + 4 + stream.len());
    out.push_str(base);
    out.push_str("/ws/");
    out.push_str(stream.as_str());
    utf8_from_string(out)
  }

  /// Builds a combined WebSocket stream URL (`<ws_base>/stream?streams=<s1>/<s2>`).
  ///
  /// When `streams` is empty, returns `<ws_base>/stream` for dynamic `SUBSCRIBE` RPC framing.
  pub fn ws_combined_stream_url(&self, host: EndpointHost, streams: &[WsStreamName]) -> Utf8Bytes {
    let base = self.base_url_for(host);
    if streams.is_empty() {
      let mut out = String::with_capacity(base.len() + 7);
      out.push_str(base);
      out.push_str("/stream");
      return utf8_from_string(out);
    }
    let extra: usize = streams.iter().map(|s| s.len() + 1).sum();
    let mut out = String::with_capacity(base.len() + 16 + extra);
    out.push_str(base);
    out.push_str("/stream?streams=");
    for (idx, stream) in streams.iter().enumerate() {
      if idx > 0 {
        out.push('/');
      }
      out.push_str(stream.as_str());
    }
    utf8_from_string(out)
  }

  /// Builds a private user-data stream WebSocket URL (`<ws_base>/ws/<listen_key>`).
  pub fn ws_user_stream_url(&self, host: EndpointHost, listen_key: &ListenKey) -> Utf8Bytes {
    let base = self.base_url_for(host);
    let mut out = String::with_capacity(base.len() + 4 + listen_key.len());
    out.push_str(base);
    out.push_str("/ws/");
    out.push_str(listen_key.as_str());
    utf8_from_string(out)
  }
}

impl Default for Endpoints {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}
