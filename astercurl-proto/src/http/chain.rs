//! Aster Chain V3 (`/aster-chain/v3/*`) account privacy, L1 transfers, batch transfers, and
//! staking REST operations.

use astercurl_types::{
  ClientTranId, InvalidClientTranIdError, ThinVec, TimestampMs, Utf8Bytes,
  rest::{
    chain::{
      AccountPrivacy, BatchTransferHistory, BatchTransferRequest, ChainTransferRequest,
      MAX_BATCH_TRANSFER_ITEMS, ModifyAccountPrivacyRequest, StakingPosition,
    },
    futures::WalletTransferResponse,
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_aster_response},
  network::EndpointHost,
};

/// `GET /aster-chain/v3/account/status` — fetches the caller's Aster Chain account privacy mode.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAccountPrivacy;

impl HttpOperation for GetAccountPrivacy {
  type Response = AccountPrivacy;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/aster-chain/v3/account/status"),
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

/// `POST /aster-chain/v3/account/modify-status` — updates account visibility (`PUBLIC`/`PRIVATE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ModifyAccountPrivacy {
  /// Desired account privacy status.
  request: ModifyAccountPrivacyRequest,
}

impl HttpOperation for ModifyAccountPrivacy {
  type Response = AccountPrivacy;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("status", self.request.status().as_str());
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/aster-chain/v3/account/modify-status"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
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

/// `POST /aster-chain/v3/transfer` — submits a single Aster Chain L1 transfer.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SubmitChainTransfer {
  /// Transfer payload.
  request: ChainTransferRequest,
}

impl HttpOperation for SubmitChainTransfer {
  type Response = WalletTransferResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if let Some(tran_id) = self.request.client_tran_id()
      && !ClientTranId::is_valid_wallet_str(tran_id.as_str())
    {
      return Err(EncodeError::InvalidClientTranId(
        InvalidClientTranIdError::new(),
      ));
    }
    let mut q = QueryBuilder::new();
    q.push_str("toAddress", self.request.to_address().as_str());
    q.push_str("asset", self.request.asset().as_str());
    q.push_display("amount", self.request.amount());
    if let Some(tran_id) = self.request.client_tran_id() {
      q.push_str("clientTranId", tran_id.as_str());
    }
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/aster-chain/v3/transfer"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      5,
      self.request.client_tran_id().is_some(),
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

/// `POST /aster-chain/v3/batch-transfer` — submits `1..=10` idempotent L1 recipient transfers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SubmitBatchTransfer {
  /// Multi-recipient L1 batch transfer request.
  request: BatchTransferRequest,
}

impl HttpOperation for SubmitBatchTransfer {
  type Response = BatchTransferHistory;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let count = self.request.transfers().len();
    if count == 0 || count > MAX_BATCH_TRANSFER_ITEMS {
      return Err(EncodeError::InvalidBatchSize {
        actual: count,
        max: MAX_BATCH_TRANSFER_ITEMS,
      });
    }
    if !ClientTranId::is_valid_batch_str(self.request.client_tran_id().as_str()) {
      return Err(EncodeError::InvalidClientTranId(
        InvalidClientTranIdError::new(),
      ));
    }
    let transfers_json = codec.encode_vec(self.request.transfers())?;
    let transfers_str = core::str::from_utf8(&transfers_json).unwrap_or("[]");
    let mut q = QueryBuilder::new();
    q.push_str("clientTranId", self.request.client_tran_id().as_str());
    q.push_str("transfers", transfers_str);
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/aster-chain/v3/batch-transfer"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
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

/// `GET /aster-chain/v3/batch-transfer/history` — queries historical L1 batch transfer records.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetBatchTransferHistory {
  /// Optional client batch transfer ID filter.
  #[view(option, default(value = None))]
  client_tran_id: Option<ClientTranId>,
  /// Optional start timestamp filter (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp filter (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetBatchTransferHistory {
  type Response = ThinVec<BatchTransferHistory>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(id) = &self.client_tran_id {
      q.push_str("clientTranId", id.as_str());
    }
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/aster-chain/v3/batch-transfer/history")),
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

/// `GET /aster-chain/v3/staking/myStaking` — fetches active Aster Chain staking positions.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetMyStaking;

impl HttpOperation for GetMyStaking {
  type Response = ThinVec<StakingPosition>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/aster-chain/v3/staking/myStaking"),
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

/// `GET /aster-chain/v3/staking/claimableRewards` — fetches accrued claimable staking rewards.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetClaimableRewards;

impl HttpOperation for GetClaimableRewards {
  type Response = ThinVec<StakingPosition>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/aster-chain/v3/staking/claimableRewards"),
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
