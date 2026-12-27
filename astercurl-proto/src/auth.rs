//! Zero-crypto two-phase EIP-712 (`AsterSignTransaction`) signing seams and microsecond nonce
//! tracking for AsterDEX V3.
//!
//! `astercurl-proto` intentionally carries no secp256k1, Keccak-256, or Ed25519 dependencies.
//! Callers construct canonical EIP-712 signing payloads with `V3SignPayload` and plug in their
//! preferred cryptographic backend via `AgentSigner` or `MainWalletSigner`.

#[cfg(any(feature = "std", feature = "alloc"))]
use core::fmt;
#[cfg(any(feature = "std", feature = "alloc"))]
use std::{
  collections::{BTreeMap, VecDeque},
  string::{String, ToString},
  vec::Vec,
};

#[cfg(any(feature = "std", feature = "alloc"))]
use astercurl_types::{ChainId, EvmAddress, NonceUs, NonceWindow, Utf8Bytes, WalletAddress};
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{
  EncodedBody, HttpMethod, hex, http::percent_encode_unreserved, utf8_from_string,
};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{
  error::SigningError,
  http::EncodedRequest,
  network::{
    EIP712_DOMAIN_NAME, EIP712_DOMAIN_VERSION, MAX_TRACKED_NONCES, NONCE_DRIFT_WINDOW_MS, Network,
  },
};

/// EIP-712 signing domain metadata for AsterDEX V3 (`AsterSignTransaction` v1).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct Eip712Domain {
  /// EIP-712 domain name (`"AsterSignTransaction"`).
  #[view(get(const = false))]
  name: Utf8Bytes,
  /// EIP-712 domain version (`"1"`).
  #[view(get(const = false))]
  version: Utf8Bytes,
  /// Target EVM chain ID (`1666` mainnet, `714` testnet).
  chain_id: ChainId,
  /// Verifying contract address (`0x0000000000000000000000000000000000000000`).
  verifying_contract: EvmAddress,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Eip712Domain {
  /// Returns the canonical AsterDEX V3 EIP-712 domain for `network`.
  #[inline]
  pub const fn aster_v3(network: Network) -> Self {
    Self {
      name: Utf8Bytes::from_static(EIP712_DOMAIN_NAME),
      version: Utf8Bytes::from_static(EIP712_DOMAIN_VERSION),
      chain_id: network.chain_id(),
      verifying_contract: EvmAddress::zero(),
    }
  }
}

/// Validated `0x`-prefixed 65-byte ECDSA signature hex string (`132` characters total).
///
/// Redacts the signature bytes in [`core::fmt::Debug`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SignatureHex(Utf8Bytes);

#[cfg(any(feature = "std", feature = "alloc"))]
impl SignatureHex {
  /// Validates and constructs a 65-byte `0x`-prefixed ECDSA signature hex string (`132` bytes).
  pub fn parse(raw: &str) -> Result<Self, SigningError> {
    let Some(body) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) else {
      return Err(SigningError::InvalidSignature);
    };
    if body.len() != 130 || !hex::check_raw(body) {
      return Err(SigningError::InvalidSignature);
    }
    Ok(Self(Utf8Bytes::copy_from_str(raw)))
  }

  /// Returns the `0x`-prefixed hex signature string slice.
  #[inline]
  pub fn as_str(&self) -> &str {
    self.0.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Debug for SignatureHex {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("SignatureHex([REDACTED])")
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Display for SignatureHex {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0.as_str())
  }
}

/// Delegated AsterDEX V3 API-wallet identity (`user` main wallet + `signer` EVM agent address).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct AgentCredentials {
  /// Main user wallet address (EVM `0x` or Solana Base58).
  user: WalletAddress,
  /// Authorized EVM agent signer address.
  signer: EvmAddress,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AgentCredentials {
  /// Validates and constructs [`AgentCredentials`].
  pub fn try_new(
    user: impl Into<WalletAddress>,
    signer: impl Into<EvmAddress>,
  ) -> Result<Self, SigningError> {
    let user = WalletAddress::try_new(user)?;
    let signer = EvmAddress::try_new(signer)?;
    Ok(Self { user, signer })
  }
}

/// Deterministic, monotonic microsecond nonce tracker mirroring AsterDEX V3's ±60 s drift window
/// and 100-entry per-agent anti-replay cache.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NonceTracker {
  last_nonce: Option<u64>,
  recent: VecDeque<u64>,
}

/// No larger microsecond nonce can be represented.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, thiserror::Error)]
#[error("microsecond nonce space exhausted")]
pub struct NonceExhausted;

#[cfg(all(test, any(feature = "std", feature = "alloc")))]
mod nonce_tests;
#[cfg(all(test, any(feature = "std", feature = "alloc")))]
mod signing_tests;

#[cfg(any(feature = "std", feature = "alloc"))]
impl NonceTracker {
  /// Creates an empty [`NonceTracker`].
  #[inline]
  pub const fn new() -> Self {
    Self {
      last_nonce: None,
      recent: VecDeque::new(),
    }
  }

  /// Generates the next strictly monotonic microsecond nonce from a caller-supplied wall-clock
  /// timestamp in microseconds (`now_us`), recording it in the 100-entry replay ring.
  /// Returns [`NonceExhausted`] without changing the tracker when no larger nonce exists.
  pub fn next_nonce(&mut self, now_us: u64) -> Result<NonceUs, NonceExhausted> {
    let candidate = match self.last_nonce {
      Some(prev) if now_us <= prev => prev.checked_add(1).ok_or(NonceExhausted)?,
      _ => now_us,
    };
    self.last_nonce = Some(candidate);
    self.recent.push_back(candidate);
    if self.recent.len() > MAX_TRACKED_NONCES {
      self.recent.pop_front();
    }
    Ok(NonceUs::new(candidate))
  }

  /// Returns `true` if `nonce` was already issued within the tracked 100-nonce replay window.
  #[inline]
  pub fn has_seen(&self, nonce: NonceUs) -> bool {
    self.recent.contains(&nonce.get())
  }

  /// Returns the most recently generated nonce, if any.
  #[inline]
  pub const fn last(&self) -> Option<NonceUs> {
    match self.last_nonce {
      Some(v) => Some(NonceUs::new(v)),
      None => None,
    }
  }

  /// Returns `true` if `nonce` (microseconds) lies within ±60 seconds of `server_time_ms`.
  #[inline]
  pub const fn is_within_drift_window(nonce: NonceUs, server_time_ms: i64) -> bool {
    let nonce_us = nonce.get() as i128;
    let srv_us = server_time_ms as i128 * 1_000;
    let drift_us = NONCE_DRIFT_WINDOW_MS as i128 * 1_000;
    nonce_us >= srv_us - drift_us && nonce_us <= srv_us + drift_us
  }
}

/// Canonical EIP-712 `Message { msg: string }` payload ready for external agent signing.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct V3SignPayload {
  /// EIP-712 domain (`AsterSignTransaction`, version `1`, chainId `1666`/`714`, verifyingContract `0x0`).
  #[view(get(const = false))]
  domain: Eip712Domain,
  /// Canonical lexicographically sorted `k=v&...` parameter string bound into `Message.msg`.
  #[view(get(const = false))]
  canonical_msg: Utf8Bytes,
  /// Main user wallet address embedded in `canonical_msg`.
  user: WalletAddress,
  /// Authorized agent EVM address embedded in `canonical_msg`.
  signer: EvmAddress,
  /// Microsecond anti-replay nonce embedded in `canonical_msg`.
  nonce: NonceUs,
  /// Optional `nonceWindow` validity duration in milliseconds.
  nonce_window: Option<NonceWindow>,
}

/// Pure zero-crypto trait implemented by callers' EIP-712 secp256k1 agent wallet signer.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub trait AgentSigner {
  /// Signs `payload` under EIP-712 (`AsterSignTransaction` v1, primary type `Message { msg }`)
  /// using the delegated `signer` private key.
  fn sign_v3(&self, payload: &V3SignPayload) -> Result<SignatureHex, SigningError>;
}

/// Builds the canonical lexicographically sorted `k=v&...` signing string from `(key, value)`
/// pairs plus `user`, `signer`, `nonce`, and optional `nonceWindow`.
///
/// Supply unescaped parameter names and already URL-encoded values. A request deadline
/// is retained when no signing deadline is supplied. Conflicting values are rejected.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub fn build_canonical_v3_msg(
  params: &[(String, String)],
  creds: &AgentCredentials,
  nonce: NonceUs,
  nonce_window: Option<NonceWindow>,
) -> Result<Utf8Bytes, SigningError> {
  canonical_agent_params(params, creds, nonce, nonce_window, false).map(|(msg, _)| msg)
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn canonical_agent_params(
  params: &[(String, String)],
  creds: &AgentCredentials,
  nonce: NonceUs,
  nonce_window: Option<NonceWindow>,
  require_original_nonce: bool,
) -> Result<(Utf8Bytes, Option<NonceWindow>), SigningError> {
  let mut sorted = BTreeMap::new();
  for (key, value) in params {
    if key.is_empty()
      || key == "signature"
      || key.contains(['&', '=', '%', '+', '#'])
      || value.contains(['&', '#'])
    {
      return Err(SigningError::InvalidParameters);
    }
    if let Some(previous) = sorted.insert(key.as_str(), value.as_str())
      && previous != value.as_str()
    {
      return Err(match key.as_str() {
        "nonce" => SigningError::ConflictingNonce,
        "nonceWindow" => SigningError::ConflictingNonceWindow,
        _ => SigningError::InvalidParameters,
      });
    }
  }

  for (key, value) in [
    ("user", creds.user().as_str()),
    ("signer", creds.signer().as_str()),
  ] {
    if sorted.insert(key, value).is_some_and(|old| old != value) {
      return Err(SigningError::InvalidParameters);
    }
  }
  let nonce_text = nonce.get().to_string();
  match sorted.get("nonce") {
    Some(&value) if value != nonce_text.as_str() => return Err(SigningError::ConflictingNonce),
    None if require_original_nonce => return Err(SigningError::MissingOriginalNonce),
    _ => {}
  }
  sorted.entry("nonce").or_insert(&nonce_text);

  let window_text = nonce_window.map(|window| window.as_millis().to_string());
  let resolved_window = if let Some(&value) = sorted.get("nonceWindow") {
    let window = value
      .parse::<u16>()
      .ok()
      .filter(|_| value.bytes().all(|byte| byte.is_ascii_digit()))
      .and_then(|millis| NonceWindow::try_new(millis).ok())
      .ok_or(SigningError::InvalidNonceWindow)?;
    if nonce_window.is_some_and(|other| other != window) {
      return Err(SigningError::ConflictingNonceWindow);
    }
    Some(window)
  } else {
    if let Some(value) = window_text.as_deref() {
      sorted.insert("nonceWindow", value);
    }
    nonce_window
  };

  let mut out = String::new();
  for (idx, (k, v)) in sorted.iter().enumerate() {
    if idx > 0 {
      out.push('&');
    }
    out.push_str(k);
    out.push('=');
    out.push_str(v);
  }
  Ok((utf8_from_string(out), resolved_window))
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn parse_query_pairs(query: &str) -> Vec<(String, String)> {
  if query.is_empty() {
    return Vec::new();
  }
  query
    .split('&')
    .filter(|part| !part.is_empty())
    .map(|part| match part.split_once('=') {
      Some((k, v)) => (String::from(k), String::from(v)),
      None => (String::from(part), String::new()),
    })
    .collect()
}

/// Two-phase AsterDEX V3 agent request signer: injects `user`, `signer`, `nonce`, and optional
/// `nonceWindow`, builds the canonical sorted [`V3SignPayload`], obtains the EIP-712 signature via
/// `signer`, and returns a wire-ready [`EncodedRequest`].
///
/// For `GET` and `DELETE` requests, signed parameters live in the query string; for `POST` and
/// `PUT` requests carrying a `FormUrlEncoded` or empty body, signed parameters are encoded in the
/// `application/x-www-form-urlencoded` body.
///
/// Guarded cancellations require the placement nonce in the request and as the signing
/// argument. Conflicting nonces or deadlines fail before the signer is called.
/// Requests requiring main-wallet authorization cannot be signed by an agent.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub fn sign_agent_request(
  request: EncodedRequest,
  creds: &AgentCredentials,
  network: Network,
  nonce: NonceUs,
  nonce_window: Option<NonceWindow>,
  signer: &impl AgentSigner,
) -> Result<EncodedRequest, SigningError> {
  if request.requires_main_wallet_signature() {
    return Err(SigningError::MainWalletRequired);
  }
  let (base_path, existing_query) = match request.path_and_query().split_once('?') {
    Some((p, q)) => (p, q),
    None => (request.path_and_query(), ""),
  };

  let body_query = match request.body() {
    EncodedBody::FormUrlEncoded(bytes) => {
      core::str::from_utf8(bytes).map_err(|_| SigningError::InvalidParameters)?
    }
    EncodedBody::Empty => "",
    _ => return Err(SigningError::InvalidParameters),
  };

  let mut params = parse_query_pairs(existing_query);
  params.extend(parse_query_pairs(body_query));

  let (canonical_msg, nonce_window) = canonical_agent_params(
    &params,
    creds,
    nonce,
    nonce_window,
    base_path == "/fapi/v3/guardedCancelOrder",
  )?;
  let payload = V3SignPayload {
    domain: Eip712Domain::aster_v3(network),
    canonical_msg: canonical_msg.clone(),
    user: creds.user().clone(),
    signer: creds.signer().clone(),
    nonce,
    nonce_window,
  };
  let signature = signer.sign_v3(&payload)?;

  let mut signed_qs = String::with_capacity(canonical_msg.len() + 12 + signature.as_str().len());
  signed_qs.push_str(canonical_msg.as_str());
  signed_qs.push_str("&signature=");
  signed_qs.push_str(&percent_encode_unreserved(signature.as_str()));

  let use_body = matches!(request.method(), HttpMethod::Post | HttpMethod::Put);

  let (new_pq, new_body) = if use_body {
    (
      Utf8Bytes::copy_from_str(base_path),
      EncodedBody::FormUrlEncoded(signed_qs.into_bytes()),
    )
  } else {
    let mut full = String::with_capacity(base_path.len() + 1 + signed_qs.len());
    full.push_str(base_path);
    full.push('?');
    full.push_str(&signed_qs);
    (utf8_from_string(full), EncodedBody::Empty)
  };

  Ok(EncodedRequest::new(
    request.host(),
    request.method(),
    new_pq,
    new_body,
    request.auth(),
    request.weight(),
    request.idempotent(),
  ))
}

/// Main-wallet authorization action signed by the user's master wallet (EVM EIP-712 or Solana
/// Ed25519).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum MainWalletAction {
  /// `POST /fapi/v3/approveAgent`.
  #[view(str = "ApproveAgent")]
  ApproveAgent,
  /// `POST /fapi/v3/registerAndApproveAgent`.
  #[view(str = "RegisterAndApproveAgent")]
  RegisterAndApproveAgent,
  /// `POST /fapi/v3/approveBuilder`.
  #[view(str = "ApproveBuilder")]
  ApproveBuilder,
  /// `POST /fapi/v3/updateBuilder`.
  #[view(str = "UpdateBuilder")]
  UpdateBuilder,
}

/// Pure zero-crypto trait for signing main-wallet agent and builder approval requests.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub trait MainWalletSigner {
  /// Produces a signature for a main-wallet authorization action (`approveAgent` /
  /// `approveBuilder` / `updateBuilder`).
  fn sign_main_wallet(
    &self,
    action: MainWalletAction,
    chain_id: ChainId,
    canonical_payload: &str,
  ) -> Result<SignatureHex, SigningError>;
}
