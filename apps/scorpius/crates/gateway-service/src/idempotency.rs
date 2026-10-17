use dashmap::DashMap;
use dashmap::mapref::entry::Entry;
use scorpius_core::{
    AccountId, ClientOrderId, MarketId, OrderType, PriceTicks, QtyLots, Side, TimeInForce,
};

/// Place-order requests are the same request only if these validated fields
/// match. Equivalent decimal spellings (`"65000"` and `"65000.00"`) are equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderFingerprint {
    pub market_id: MarketId,
    pub side: Side,
    pub order_type: OrderType,
    pub time_in_force: TimeInForce,
    pub price: PriceTicks,
    pub quantity: QtyLots,
}

pub type ClaimKey = (AccountId, ClientOrderId);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
enum ClaimState {
    InFlight {
        fingerprint: OrderFingerprint,
    },
    Done {
        fingerprint: OrderFingerprint,
        order_id: u64,
        response: StoredResponse,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    /// First request for this key: the caller owns the claim.
    Acquired,
    /// Identical earlier request: return its stored response unchanged.
    Replay(StoredResponse),
    /// Same key, different payload. Nothing may execute.
    Conflict { order_id: Option<u64> },
    /// Identical request still being processed.
    InFlight,
}

/// Process-local idempotency claims keyed by (account, client order ID), so
/// keys from different accounts never collide. Durable claims replace this in
/// M1-E04-T01; matching also deduplicates by the same key.
#[derive(Default)]
pub struct OrderClaims {
    claims: DashMap<ClaimKey, ClaimState>,
}

impl OrderClaims {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn claim(&self, key: ClaimKey, fingerprint: OrderFingerprint) -> Claim {
        match self.claims.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(ClaimState::InFlight { fingerprint });
                Claim::Acquired
            }
            Entry::Occupied(slot) => match slot.get() {
                ClaimState::InFlight { fingerprint: held } if *held == fingerprint => {
                    Claim::InFlight
                }
                ClaimState::InFlight { .. } => Claim::Conflict { order_id: None },
                ClaimState::Done {
                    fingerprint: held,
                    response,
                    ..
                } if *held == fingerprint => Claim::Replay(response.clone()),
                ClaimState::Done { order_id, .. } => Claim::Conflict {
                    order_id: Some(*order_id),
                },
            },
        }
    }

    pub fn complete(
        &self,
        key: ClaimKey,
        fingerprint: OrderFingerprint,
        order_id: u64,
        response: StoredResponse,
    ) {
        self.claims.insert(
            key,
            ClaimState::Done {
                fingerprint,
                order_id,
                response,
            },
        );
    }

    /// Drops an in-flight claim so the client may retry with the same key.
    pub fn abandon(&self, key: &ClaimKey) {
        self.claims
            .remove_if(key, |_, state| matches!(state, ClaimState::InFlight { .. }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(quantity: u64) -> OrderFingerprint {
        OrderFingerprint {
            market_id: MarketId(2),
            side: Side::Buy,
            order_type: OrderType::Limit,
            time_in_force: TimeInForce::Gtc,
            price: PriceTicks(6_500_000),
            quantity: QtyLots(quantity),
        }
    }

    fn key(account: u64) -> ClaimKey {
        (AccountId(account), ClientOrderId::parse("a-0001").unwrap())
    }

    #[test]
    fn replay_conflict_and_account_scoping() {
        let claims = OrderClaims::new();
        assert_eq!(claims.claim(key(1), fp(150)), Claim::Acquired);
        assert_eq!(claims.claim(key(1), fp(150)), Claim::InFlight);
        assert_eq!(
            claims.claim(key(1), fp(100)),
            Claim::Conflict { order_id: None }
        );

        let response = StoredResponse {
            status: 201,
            body: b"{}".to_vec(),
        };
        claims.complete(key(1), fp(150), 418, response.clone());
        assert_eq!(claims.claim(key(1), fp(150)), Claim::Replay(response));
        assert_eq!(
            claims.claim(key(1), fp(100)),
            Claim::Conflict {
                order_id: Some(418)
            }
        );
        assert_eq!(claims.claim(key(2), fp(150)), Claim::Acquired);
    }

    #[test]
    fn abandon_only_releases_in_flight_claims() {
        let claims = OrderClaims::new();
        assert_eq!(claims.claim(key(1), fp(150)), Claim::Acquired);
        claims.abandon(&key(1));
        assert_eq!(claims.claim(key(1), fp(150)), Claim::Acquired);
        claims.complete(
            key(1),
            fp(150),
            7,
            StoredResponse {
                status: 201,
                body: vec![],
            },
        );
        claims.abandon(&key(1));
        assert!(matches!(claims.claim(key(1), fp(150)), Claim::Replay(_)));
    }
}
