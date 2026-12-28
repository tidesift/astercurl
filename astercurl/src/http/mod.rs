//! Synchronous and asynchronous HTTP clients for AsterDEX V3 REST APIs (`fapi`, `sapi`, and
//! `chainapi`) built on [`tidecurl_transport`] and [`astercurl_proto`].

#[cfg(feature = "serde")]
use astercurl_proto::{
  AgentCredentials, AgentSigner, EndpointHost, HttpOperation, JsonCodec, SerdeJson,
  sign_agent_request,
};
use astercurl_proto::{
  AsterResponseHeaders, DecodeError, EncodeError, EncodedRequest, EndpointConfigError,
  EndpointOptions, Endpoints, Network, SigningError,
};
#[cfg(feature = "serde")]
use astercurl_types::{NonceUs, NonceWindow};
pub use tidecurl_transport::FailedResponse;
#[cfg(any(feature = "ureq", feature = "reqwest"))]
use tidecurl_transport::HttpClientOptions;
#[cfg(feature = "reqwest")]
use tidecurl_transport::ReqwestTransport;
#[cfg(feature = "ureq")]
use tidecurl_transport::UreqTransport;
#[cfg(feature = "serde")]
use tidecurl_transport::http_types::Response;
use tidecurl_transport::{
  AsyncHttpTransport, HttpOptionsError, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
  http_types::{HeaderMap, header::CONTENT_TYPE},
};
use vitrina::View;

/// Error returned by [`SyncHttpClient`] and [`AsyncHttpClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum HttpClientError<E> {
  /// AsterDEX endpoint configuration validation failed.
  #[error("invalid AsterDEX endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// HTTP transport option or header validation failed.
  #[error("invalid HTTP client options or header: {0}")]
  Options(#[from] HttpOptionsError),

  /// Encoding the AsterDEX HTTP operation failed before any network I/O.
  #[error("failed to encode AsterDEX HTTP request: {0}")]
  Encode(#[from] EncodeError),

  /// Signing an authenticated AsterDEX V3 request failed before any network I/O.
  #[error("failed to sign AsterDEX V3 request: {0}")]
  Signing(#[from] SigningError),

  /// An agent-signed operation was dispatched without delegated V3 agent credentials and signer.
  #[error("operation requires delegated V3 agent signing; use execute_signed")]
  MissingAgentSigner,

  /// The backing HTTP transport failed (DNS, TCP, TLS, timeout, or I/O error).
  #[error("HTTP transport failed: {0}")]
  Transport(#[source] E),

  /// Decoding the HTTP response status or body failed, retaining the full [`RawHttpResponse`].
  #[error("failed to decode AsterDEX HTTP response: {0}")]
  Decode(#[from] FailedResponse<DecodeError>),
}

/// What is known about the execution of a failed HTTP operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExecutionDisposition {
  /// The operation was refused locally before it was handed to the transport.
  NotSent,
  /// The operation may have executed; reconcile its outcome before trying again.
  Unknown,
  /// The venue returned a definite rejection in a structured API error.
  Answer,
}

impl<E> HttpClientError<E> {
  /// Classifies the execution outcome without discarding the error or any raw response.
  ///
  /// After transport handoff, missing or undecodable answers are uncertain. HTTP 408, statuses of
  /// 500 or higher, and the Aster execution-unknown codes remain uncertain even when the error body
  /// is structured.
  pub fn disposition(&self) -> ExecutionDisposition {
    match self {
      Self::EndpointConfig(_)
      | Self::Options(_)
      | Self::Encode(_)
      | Self::Signing(_)
      | Self::MissingAgentSigner => ExecutionDisposition::NotSent,
      Self::Transport(_) => ExecutionDisposition::Unknown,
      Self::Decode(failure) => match failure.error() {
        DecodeError::Api(error)
          if failure.response().status_code() == error.status()
            && !error.is_execution_unknown() =>
        {
          ExecutionDisposition::Answer
        }
        _ => ExecutionDisposition::Unknown,
      },
    }
  }
}

#[cfg(all(test, feature = "serde"))]
mod tests;

#[cfg(feature = "serde")]
fn prepare_agent_request(
  request: EncodedRequest,
  creds: &AgentCredentials,
  network: Network,
  nonce: NonceUs,
  nonce_window: Option<NonceWindow>,
  signer: &impl AgentSigner,
) -> Result<EncodedRequest, SigningError> {
  if request.requires_agent_signature() {
    sign_agent_request(request, creds, network, nonce, nonce_window, signer)
  } else if request.host() == EndpointHost::ChainRest && request.requires_main_wallet_signature() {
    // Chain transfer authorization already binds the source wallet and nonce.
    Err(SigningError::MainWalletRequired)
  } else {
    Ok(request)
  }
}

/// Converts a protocol-layer [`EncodedRequest`] into a wire-ready [`RawHttpRequest`] targeting
/// `endpoints`.
///
/// Routes the request to the host selected by [`EncodedRequest::host`] (`fapi`, `sapi`, or
/// `chainapi`) and attaches `Content-Type` whenever the encoded body carries one.
pub fn build_raw_request(
  endpoints: &Endpoints,
  request: EncodedRequest,
) -> Result<RawHttpRequest, HttpOptionsError> {
  let method = request.method();
  let url = endpoints.resolve_url(request.host(), request.path_and_query());
  let body = request.body().clone();
  let content_type = body.content_type();

  let mut raw = RawHttpRequest::new(method, url.as_str()).with_body(body);
  if let Some(ct) = content_type {
    raw = raw.try_with_header(CONTENT_TYPE.as_str(), ct)?;
  }
  Ok(raw)
}

/// Parses AsterDEX `X-MBX-*` weight/order-count and `Retry-After` headers from an
/// [`http::HeaderMap`](HeaderMap).
///
/// Works on headers from both successful
/// [`http::Response`](tidecurl_transport::http_types::Response) values and failed
/// [`RawHttpResponse`] values inside [`FailedResponse`].
pub fn parse_response_headers(headers: &HeaderMap) -> AsterResponseHeaders {
  AsterResponseHeaders::parse(
    headers
      .iter()
      .filter_map(|(name, value)| Some((name.as_str(), value.to_str().ok()?))),
  )
}

/// Synchronous AsterDEX V3 HTTP client backed by any [`SyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct SyncHttpClient<T> {
  endpoints: Endpoints,
  transport: T,
}

impl<T> SyncHttpClient<T> {
  /// Constructs a client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      transport,
    }
  }

  /// Constructs a client targeting the official URLs of `network` using `transport`.
  #[inline]
  pub fn official(network: Network, transport: T) -> Self {
    Self::new(Endpoints::for_network(network), transport)
  }

  /// Validates `options` and constructs a client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Returns the validated AsterDEX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: SyncHttpTransport> SyncHttpClient<T> {
  /// Dispatches an already-encoded (and, if authenticated, already-signed) [`EncodedRequest`]
  /// synchronously and returns the raw HTTP response.
  pub fn send_encoded(
    &self,
    request: EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request)?;
    self.transport.send(raw).map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits, and decodes a public or main-wallet-signed [`HttpOperation`] using the
  /// default JSON codec, returning an [`http::Response`](Response) whose body is `Op::Response`
  /// (call `.into_body()` for the value) alongside the response status, version, and headers.
  ///
  /// Returns [`HttpClientError::MissingAgentSigner`] if the operation requires delegated V3 agent
  /// signing; call [`execute_signed`](Self::execute_signed) for agent-signed endpoints.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  #[inline]
  pub fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_with_codec(operation, &SerdeJson)
  }

  /// Encodes, transmits, and decodes a public or main-wallet-signed [`HttpOperation`] using a
  /// custom [`JsonCodec`], returning an [`http::Response`](Response) whose body is `Op::Response`
  /// alongside the response status, version, and headers.
  ///
  /// Returns [`HttpClientError::MissingAgentSigner`] if the operation requires delegated V3 agent
  /// signing.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    if encoded.requires_agent_signature() {
      return Err(HttpClientError::MissingAgentSigner);
    }
    let response = self.send_encoded(encoded)?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }

  /// Encodes, signs (when required by the operation), transmits, and decodes a typed
  /// [`HttpOperation`] using the default JSON codec and delegated V3 [`AgentSigner`], returning
  /// an [`http::Response`](Response) whose body is `Op::Response` alongside the response status,
  /// version, and headers.
  /// Submit Chain transfers with [`execute`](Self::execute) and source-wallet authorization.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  #[inline]
  pub fn execute_signed<Op: HttpOperation, S: AgentSigner>(
    &self,
    operation: &Op,
    creds: &AgentCredentials,
    nonce: NonceUs,
    nonce_window: Option<NonceWindow>,
    signer: &S,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_signed_with_codec(operation, creds, nonce, nonce_window, signer, &SerdeJson)
  }

  /// Encodes, signs (when required by the operation), transmits, and decodes a typed
  /// [`HttpOperation`] using a custom [`JsonCodec`] and delegated V3 [`AgentSigner`], returning
  /// an [`http::Response`](Response) whose body is `Op::Response` alongside the response status,
  /// version, and headers.
  /// Submit Chain transfers with [`execute_with_codec`](Self::execute_with_codec) and source-wallet authorization.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_signed_with_codec<Op: HttpOperation, C: JsonCodec, S: AgentSigner>(
    &self,
    operation: &Op,
    creds: &AgentCredentials,
    nonce: NonceUs,
    nonce_window: Option<NonceWindow>,
    signer: &S,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let request = prepare_agent_request(
      operation.encode(codec)?,
      creds,
      self.endpoints.network(),
      nonce,
      nonce_window,
      signer,
    )?;
    let response = self.send_encoded(request)?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }
}

/// Asynchronous AsterDEX V3 HTTP client backed by any [`AsyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct AsyncHttpClient<T> {
  endpoints: Endpoints,
  transport: T,
}

impl<T> AsyncHttpClient<T> {
  /// Constructs an async client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      transport,
    }
  }

  /// Constructs an async client targeting the official URLs of `network` using `transport`.
  #[inline]
  pub fn official(network: Network, transport: T) -> Self {
    Self::new(Endpoints::for_network(network), transport)
  }

  /// Validates `options` and constructs an async client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Returns the validated AsterDEX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: AsyncHttpTransport> AsyncHttpClient<T> {
  /// Dispatches an already-encoded (and, if authenticated, already-signed) [`EncodedRequest`]
  /// asynchronously and returns the raw HTTP response.
  pub async fn send_encoded(
    &self,
    request: EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request)?;
    self
      .transport
      .send(raw)
      .await
      .map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits asynchronously, and decodes a public or main-wallet-signed
  /// [`HttpOperation`] using the default JSON codec, returning an [`http::Response`](Response)
  /// whose body is `Op::Response` (call `.into_body()` for the value) alongside the response
  /// status, version, and headers.
  ///
  /// Returns [`HttpClientError::MissingAgentSigner`] if the operation requires delegated V3 agent
  /// signing; call [`execute_signed`](Self::execute_signed) for agent-signed endpoints.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  #[inline]
  pub async fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_with_codec(operation, &SerdeJson).await
  }

  /// Encodes, transmits asynchronously, and decodes a public or main-wallet-signed
  /// [`HttpOperation`] using a custom [`JsonCodec`], returning an [`http::Response`](Response)
  /// whose body is `Op::Response` alongside the response status, version, and headers.
  ///
  /// Returns [`HttpClientError::MissingAgentSigner`] if the operation requires delegated V3 agent
  /// signing.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    if encoded.requires_agent_signature() {
      return Err(HttpClientError::MissingAgentSigner);
    }
    let response = self.send_encoded(encoded).await?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }

  /// Encodes, signs (when required by the operation), transmits asynchronously, and decodes a
  /// typed [`HttpOperation`] using the default JSON codec and delegated V3 [`AgentSigner`],
  /// returning an [`http::Response`](Response) whose body is `Op::Response` alongside the response
  /// status, version, and headers.
  /// Submit Chain transfers with [`execute`](Self::execute) and source-wallet authorization.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  #[inline]
  pub async fn execute_signed<Op: HttpOperation, S: AgentSigner>(
    &self,
    operation: &Op,
    creds: &AgentCredentials,
    nonce: NonceUs,
    nonce_window: Option<NonceWindow>,
    signer: &S,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self
      .execute_signed_with_codec(operation, creds, nonce, nonce_window, signer, &SerdeJson)
      .await
  }

  /// Encodes, signs (when required by the operation), transmits asynchronously, and decodes a
  /// typed [`HttpOperation`] using a custom [`JsonCodec`] and delegated V3 [`AgentSigner`],
  /// returning an [`http::Response`](Response) whose body is `Op::Response` alongside the response
  /// status, version, and headers.
  /// Submit Chain transfers with [`execute_with_codec`](Self::execute_with_codec) and source-wallet authorization.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_signed_with_codec<Op: HttpOperation, C: JsonCodec, S: AgentSigner>(
    &self,
    operation: &Op,
    creds: &AgentCredentials,
    nonce: NonceUs,
    nonce_window: Option<NonceWindow>,
    signer: &S,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let request = prepare_agent_request(
      operation.encode(codec)?,
      creds,
      self.endpoints.network(),
      nonce,
      nonce_window,
      signer,
    )?;
    let response = self.send_encoded(request).await?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }
}

/// Blocking AsterDEX V3 HTTP client backed by [`tidecurl_transport::UreqTransport`].
#[cfg(feature = "ureq")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "ureq"))))]
pub type UreqHttpClient = SyncHttpClient<UreqTransport>;

#[cfg(feature = "ureq")]
impl UreqHttpClient {
  /// Creates a blocking `ureq` client targeting AsterDEX Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_network(Network::Mainnet)
  }

  /// Creates a blocking `ureq` client targeting AsterDEX Testnet with default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_network(Network::Testnet)
  }

  /// Creates a blocking `ureq` client targeting `network` with default transport settings.
  #[inline]
  pub fn for_network(network: Network) -> Self {
    Self::official(network, UreqTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `ureq` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = UreqTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}

/// Asynchronous AsterDEX V3 HTTP client backed by [`tidecurl_transport::ReqwestTransport`].
#[cfg(feature = "reqwest")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "reqwest"))))]
pub type ReqwestHttpClient = AsyncHttpClient<ReqwestTransport>;

#[cfg(feature = "reqwest")]
impl ReqwestHttpClient {
  /// Creates an async `reqwest` client targeting AsterDEX Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_network(Network::Mainnet)
  }

  /// Creates an async `reqwest` client targeting AsterDEX Testnet with default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_network(Network::Testnet)
  }

  /// Creates an async `reqwest` client targeting `network` with default transport settings.
  #[inline]
  pub fn for_network(network: Network) -> Self {
    Self::official(network, ReqwestTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `reqwest` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = ReqwestTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}
