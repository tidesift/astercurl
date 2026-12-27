//! AsterDEX V3 WebSocket stream names, live subscription control RPC frames, combined-stream
//! envelopes, public market events, and private user data stream events.

/// Stream name builders, combined-stream envelope, and live subscription control RPC frames.
pub mod control;

/// Public market data stream events (`aggTrade`, `markPriceUpdate`, `kline`, `24hrMiniTicker`,
/// `24hrTicker`, `bookTicker`, `forceOrder`, `depthUpdate`).
pub mod market;

/// Private user data stream events (`listenKeyExpired`, `MARGIN_CALL`, `ACCOUNT_UPDATE`,
/// `ORDER_TRADE_UPDATE`, `ACCOUNT_CONFIG_UPDATE`, `TRADE_PRO`, announcements).
pub mod user;

pub use control::{
  WsCombinedEnvelope, WsControlParams, WsControlRequest, WsControlResponse, WsControlResult,
  WsDepthLevels, WsDepthSpeed, WsGetPropertyParams, WsSetPropertyParams, WsStreamName,
};
pub use market::{
  WsAggTrade, WsBookTicker, WsDepthUpdate, WsForceOrder, WsForceOrderData, WsKline, WsKlineData,
  WsMarkPrice, WsMarketEvent, WsMiniTicker, WsPublicTradePro, WsSpotPartialDepth, WsTicker,
};
pub use user::{
  WsAccountConfigUpdate, WsAccountLeverageConfig, WsAccountMultiAssetConfig, WsAccountUpdate,
  WsAccountUpdateData, WsAnnouncement, WsBalanceUpdate, WsListenKeyExpired, WsMarginCall,
  WsMarginCallPosition, WsOrderTradeUpdate, WsOrderUpdateData, WsPositionUpdate,
  WsSpotAccountPosition, WsSpotBalance, WsSpotExecutionReport, WsTradePro, WsUserEvent,
};
