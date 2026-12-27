//! Aster Chain V3 (`/aster-chain/v3/*`) account privacy, L1 transfers, batch transfers, and
//! staking REST operations.

use astercurl_types::{
  ClientTranId, EvmAddress, InvalidClientTranIdError, NonceUs, ThinVec, TimestampMs, Utf8Bytes,
  rest::chain::{
    AccountPrivacy, BatchTransferHistoryPage, BatchTransferReceipt, BatchTransferReceiptItem,
    BatchTransferRequest, ChainTransferReceipt, ChainTransferRequest, ClaimableRewards,
    MAX_BATCH_TRANSFER_ITEMS, ModifyAccountPrivacyRequest, StakingPosition,
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  auth::SignatureHex,
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_aster_response},
  network::EndpointHost,
};

#[cfg(test)]
mod tests;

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
      5,
      false,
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

/// Source-wallet authorization for an Aster Chain single or batch transfer.
///
/// The caller supplies the source wallet's EIP-712 signature for the exact transfer,
/// including its microsecond nonce and the encoded `items` for a batch. The client
/// forwards the signature without deriving or verifying it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct TransferAuthorization {
  /// Source account's EVM wallet.
  user: EvmAddress,
  /// Microsecond nonce used to authorize this transfer.
  nonce: NonceUs,
  /// Signature produced by the source account.
  #[view(skip(get))]
  signature: SignatureHex,
}

impl TransferAuthorization {
  fn append_to(&self, form: &mut QueryBuilder) -> Result<(), EncodeError> {
    if !self.user.is_valid() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "transfer authorization requires a valid EVM source wallet",
      )));
    }
    form.push_u64("nonce", self.nonce.get());
    form.push_str("user", self.user.as_str());
    form.push_str("signature", self.signature.as_str());
    Ok(())
  }
}

/// `POST /aster-chain/v3/transfer` — submits a single transfer authorized by the source wallet.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SubmitChainTransfer {
  /// Transfer payload.
  request: ChainTransferRequest,
  /// Source-wallet authorization for this request.
  authorization: TransferAuthorization,
}

impl HttpOperation for SubmitChainTransfer {
  type Response = ChainTransferReceipt;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.to_address().is_valid() || self.request.asset().as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "transfer requires a valid recipient address and asset",
      )));
    }
    if !self.request.amount().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "amount must be positive",
      )));
    }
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
    self.authorization.append_to(&mut q)?;
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/aster-chain/v3/transfer"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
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
    let receipt: ChainTransferReceipt = decode_aster_response(status, body, codec)?;
    if receipt.transfer_id.as_str().is_empty() {
      return Err(DecodeError::InvalidResponse(Utf8Bytes::from_static(
        "missing transfer ID",
      )));
    }
    Ok(receipt)
  }
}

/// Outcome of one submitted batch position.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum BatchTransferItemOutcome {
  /// The exchange associated this item with a transfer ID.
  Accepted(BatchTransferReceiptItem),
  /// No unique matching acknowledgement was available; reconcile this item.
  Unknown,
}

/// Batch acknowledgement and positional outcomes, retaining the request and wire body.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct BatchTransferSubmission {
  /// Original batch request, including every caller-supplied item.
  request: BatchTransferRequest,
  /// Aster's batch acknowledgement.
  receipt: BatchTransferReceipt,
  /// One outcome per requested item, in request order.
  #[view(get(const = false))]
  outcomes: ThinVec<BatchTransferItemOutcome>,
  /// Complete response body for reconciliation.
  #[view(get(const = false))]
  raw_body: ThinVec<u8>,
}

/// `POST /aster-chain/v3/batch-transfer` — submits `1..=10` L1 recipient transfers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SubmitBatchTransfer {
  /// Multi-recipient L1 batch transfer request.
  request: BatchTransferRequest,
  /// Source-wallet authorization for this request.
  authorization: TransferAuthorization,
}

impl HttpOperation for SubmitBatchTransfer {
  type Response = BatchTransferSubmission;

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
    for (index, item) in self.request.transfers().iter().enumerate() {
      if !item.to_address().is_evm() {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "batch recipient must be an EVM address",
        )));
      }
      if item
        .to_address()
        .as_str()
        .eq_ignore_ascii_case(self.authorization.user.as_str())
      {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "batch recipient cannot be the source wallet",
        )));
      }
      if item.asset().as_str().is_empty()
        || !item.amount().is_positive()
        || item.amount().scale() > 8
      {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "batch item requires an asset and a positive amount with at most 8 decimal places",
        )));
      }
      if self.request.transfers()[..index].iter().any(|other| {
        item
          .to_address()
          .as_str()
          .eq_ignore_ascii_case(other.to_address().as_str())
          && item
            .asset()
            .as_str()
            .eq_ignore_ascii_case(other.asset().as_str())
      }) {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "duplicate batch recipient and asset",
        )));
      }
    }
    let transfers_json = codec.encode_vec(self.request.transfers())?;
    let transfers_str = core::str::from_utf8(&transfers_json).map_err(|_| {
      EncodeError::InvalidParameter(Utf8Bytes::from_static("batch items must encode as UTF-8"))
    })?;
    let mut q = QueryBuilder::new();
    q.push_str("clientTranId", self.request.client_tran_id().as_str());
    q.push_str("items", transfers_str);
    self.authorization.append_to(&mut q)?;
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/aster-chain/v3/batch-transfer"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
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
    let receipt: BatchTransferReceipt = decode_aster_response(status, body, codec)?;
    let matching_batch = receipt.client_tran_id.as_ref() == Some(self.request.client_tran_id());
    let items = receipt.items.as_deref().unwrap_or(&[]);
    let outcomes = self
      .request
      .transfers()
      .iter()
      .map(|requested| {
        if !matching_batch {
          return BatchTransferItemOutcome::Unknown;
        }
        let mut matches = items.iter().filter(|item| {
          item.to_address.as_ref().is_some_and(|address| {
            address
              .as_str()
              .eq_ignore_ascii_case(requested.to_address().as_str())
          }) && item.asset.as_ref().is_some_and(|asset| {
            asset
              .as_str()
              .eq_ignore_ascii_case(requested.asset().as_str())
          })
        });
        let Some(item) = matches.next() else {
          return BatchTransferItemOutcome::Unknown;
        };
        if matches.next().is_some() {
          return BatchTransferItemOutcome::Unknown;
        }
        let Some(id) = item
          .transfer_id
          .as_ref()
          .filter(|id| !id.as_str().is_empty())
        else {
          return BatchTransferItemOutcome::Unknown;
        };
        if items
          .iter()
          .filter(|other| other.transfer_id.as_ref() == Some(id))
          .count()
          != 1
        {
          return BatchTransferItemOutcome::Unknown;
        }
        BatchTransferItemOutcome::Accepted(item.clone())
      })
      .collect::<std::vec::Vec<_>>();
    Ok(BatchTransferSubmission {
      request: self.request.clone(),
      receipt,
      outcomes: ThinVec::from(outcomes),
      raw_body: ThinVec::from(body.to_vec()),
    })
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
  type Response = BatchTransferHistoryPage;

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
  type Response = StakingPosition;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/aster-chain/v3/staking/myStaking"),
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

/// `GET /aster-chain/v3/staking/claimableRewards` — fetches accrued claimable staking rewards.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetClaimableRewards;

impl HttpOperation for GetClaimableRewards {
  type Response = ClaimableRewards;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::ChainRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/aster-chain/v3/staking/claimableRewards"),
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
