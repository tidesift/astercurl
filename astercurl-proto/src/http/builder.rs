//! Aster Code builder approval, agent management, and builder reporting REST operations
//! (`/fapi/v3/approveAgent`, `/fapi/v3/approveBuilder`, `/fapi/v3/builder/*`).

use astercurl_types::{
  Empty, Symbol, ThinVec, TimestampMs, Utf8Bytes,
  rest::builder::{
    AgentInfo, ApproveAgentRequest, ApproveBuilderRequest, ApprovedBuilderUser,
    BuilderCommissionRow, BuilderPage, BuilderUserTrade, MAX_FUTURES_BUILDER_FEE_RATE,
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_aster_empty, decode_aster_response,
  },
  network::EndpointHost,
};

#[cfg(test)]
mod tests;

fn encode_approve_agent_form(req: &ApproveAgentRequest) -> Result<EncodedBody, EncodeError> {
  if req.can_withdraw() && req.ip_whitelist().is_none_or(|s| s.trim().is_empty()) {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "ipWhitelist is required when canWithdraw is true",
    )));
  }
  let mut q = QueryBuilder::new();
  q.push_str("asterChain", req.aster_chain().as_str());
  q.push_str("user", req.user().as_str());
  q.push_str("agentName", req.agent_name());
  q.push_str("agentAddress", req.agent_address().as_str());
  q.push_i64("expired", req.expired().as_millis());
  q.push_bool("canSpotTrade", req.can_spot_trade());
  q.push_bool("canPerpTrade", req.can_perp_trade());
  q.push_bool("canWithdraw", req.can_withdraw());
  q.push_u64("nonce", req.nonce().get());
  q.push_u64("signatureChainId", req.signature_chain_id().get());
  if let Some(ip_whitelist) = req.ip_whitelist() {
    q.push_str("ipWhitelist", ip_whitelist);
  }
  if let Some(sig) = req.signature() {
    q.push_str("signature", sig);
  }
  Ok(EncodedBody::FormUrlEncoded(q.into_query().into_bytes()))
}

fn encode_approve_builder_form(req: &ApproveBuilderRequest) -> Result<EncodedBody, EncodeError> {
  let max_fee = req.max_fee_rate();
  if max_fee.is_negative() || max_fee > MAX_FUTURES_BUILDER_FEE_RATE {
    return Err(EncodeError::InvalidBuilderFee(
      astercurl_types::InvalidBuilderFeeError::new(max_fee, MAX_FUTURES_BUILDER_FEE_RATE),
    ));
  }
  let mut q = QueryBuilder::new();
  q.push_str("asterChain", req.aster_chain().as_str());
  q.push_str("user", req.user().as_str());
  q.push_str("builder", req.builder().as_str());
  q.push_display("maxFeeRate", max_fee);
  q.push_str("builderName", req.builder_name());
  q.push_u64("nonce", req.nonce().get());
  q.push_u64("signatureChainId", req.signature_chain_id().get());
  if let Some(sig) = req.signature() {
    q.push_str("signature", sig);
  }
  Ok(EncodedBody::FormUrlEncoded(q.into_query().into_bytes()))
}

/// `POST /fapi/v3/approveAgent` — authorizes a delegated EVM agent wallet.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ApproveAgent {
  /// Main-wallet signed agent approval payload.
  request: ApproveAgentRequest,
}

impl HttpOperation for ApproveAgent {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = encode_approve_agent_form(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/approveAgent"),
      body,
      AuthRequirement::MainWalletSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_empty(status, body, codec)
  }
}

/// `POST /fapi/v3/registerAndApproveAgent` — registers an account and approves an agent wallet in
/// one main-wallet transaction.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct RegisterAndApproveAgent {
  /// Main-wallet signed agent approval payload.
  request: ApproveAgentRequest,
}

impl HttpOperation for RegisterAndApproveAgent {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = encode_approve_agent_form(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/registerAndApproveAgent"),
      body,
      AuthRequirement::MainWalletSigned,
      50,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_empty(status, body, codec)
  }
}

/// `GET /fapi/v3/agent` — lists active delegated agent authorizations.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAgents;

impl HttpOperation for GetAgents {
  type Response = ThinVec<AgentInfo>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/agent"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `POST /fapi/v3/approveBuilder` — approves an Aster Code builder address and fee cap.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ApproveBuilder {
  /// Main-wallet signed builder approval payload.
  request: ApproveBuilderRequest,
}

impl HttpOperation for ApproveBuilder {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = encode_approve_builder_form(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/approveBuilder"),
      body,
      AuthRequirement::MainWalletSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_empty(status, body, codec)
  }
}

/// `POST /fapi/v3/updateBuilder` — updates an existing Aster Code builder approval cap.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct UpdateBuilder {
  /// Main-wallet signed builder update payload.
  request: ApproveBuilderRequest,
}

impl HttpOperation for UpdateBuilder {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = encode_approve_builder_form(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/updateBuilder"),
      body,
      AuthRequirement::MainWalletSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_empty(status, body, codec)
  }
}

/// `GET /fapi/v3/builder/approvedUserList` — paginated list of users who approved the builder.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
pub struct GetApprovedBuilderUsers {
  /// Optional 1-based page number.
  #[view(option, default(value = None))]
  page: Option<u32>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  page_size: Option<u32>,
}

impl HttpOperation for GetApprovedBuilderUsers {
  type Response = BuilderPage<ApprovedBuilderUser>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(page) = self.page {
      q.push_u64("page", u64::from(page));
    }
    if let Some(page_size) = self.page_size {
      q.push_u64("limit", u64::from(page_size));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/builder/approvedUserList")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      5,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/builder/userCommissions` — paginated Aster Code builder fee commissions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetBuilderCommissions {
  /// Optional futures symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
  /// Optional start timestamp filter (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp filter (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional 1-based page number.
  #[view(option, default(value = None))]
  page: Option<u32>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  page_size: Option<u32>,
}

impl HttpOperation for GetBuilderCommissions {
  type Response = BuilderPage<BuilderCommissionRow>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
    }
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(page) = self.page {
      q.push_u64("page", u64::from(page));
    }
    if let Some(page_size) = self.page_size {
      q.push_u64("limit", u64::from(page_size));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/builder/userCommissions")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      5,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/builder/userTrades` — paginated trade fills attributed to the builder code.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetBuilderUserTrades {
  /// Optional futures symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
  /// Optional start timestamp filter (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp filter (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional 1-based page number.
  #[view(option, default(value = None))]
  page: Option<u32>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  page_size: Option<u32>,
}

impl HttpOperation for GetBuilderUserTrades {
  type Response = BuilderPage<BuilderUserTrade>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
    }
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(page) = self.page {
      q.push_u64("page", u64::from(page));
    }
    if let Some(page_size) = self.page_size {
      q.push_u64("limit", u64::from(page_size));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/builder/userTrades")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      5,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}
