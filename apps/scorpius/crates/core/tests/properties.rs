//! Property tests for the numeric contract: reserve-versus-settlement
//! agreement, parse/format round trips and panic freedom.

use proptest::prelude::*;
use scorpius_core::fees::{fee_ceil, LiquidityRole, OrderFees};
use scorpius_core::market_config::{MarketRegistry, DEFAULT_MARKETS_CONFIG};
use scorpius_core::numeric::{format_decimal, parse_decimal};
use scorpius_core::{
    LimitOrderInput, MarketConfig, MarketId, OrderType, PriceTicks, QtyLots, Side, TimeInForce,
};
use std::path::Path;
use std::sync::OnceLock;

fn market() -> &'static MarketConfig {
    static MARKET: OnceLock<MarketConfig> = OnceLock::new();
    MARKET.get_or_init(|| {
        MarketRegistry::load(Path::new(DEFAULT_MARKETS_CONFIG))
            .unwrap()
            .get(MarketId(2))
            .unwrap()
            .clone()
    })
}

/// A planned fill: share of the remaining quantity (percent), price
/// improvement in ticks, and liquidity role.
fn fill_plan() -> impl Strategy<Value = Vec<(u64, u64, bool)>> {
    prop::collection::vec((1u64..=100, 0u64..=1_000_000, any::<bool>()), 1..12)
}

fn admissible_buy() -> impl Strategy<Value = (u64, u64)> {
    let m = market();
    (m.min_price.0..=m.max_price.0, 1u64..=m.max_quantity.0).prop_filter(
        "below minimum notional",
        move |(price, qty)| {
            m.notional(PriceTicks(*price), QtyLots(*qty))
                .map(|n| n >= m.min_notional)
                .unwrap_or(false)
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Whatever the fill split, fill prices (at or better than the limit) and
    /// maker/taker mix, the buyer's settlement debits never exceed the
    /// reservation, so the release at final state is never negative.
    #[test]
    fn buy_reservation_covers_any_settlement(
        (price, qty) in admissible_buy(),
        plan in fill_plan(),
        stop_early in any::<bool>(),
    ) {
        let m = market();
        let order = m.validate_ticks(Side::Buy, PriceTicks(price), QtyLots(qty)).unwrap();
        let mut reservation = order.reserve_amount.0;
        let mut remaining = qty;
        let mut fees = OrderFees::default();

        for (i, (share, improvement, maker)) in plan.iter().enumerate() {
            if remaining == 0 {
                break;
            }
            let last = i == plan.len() - 1 && !stop_early;
            let lots = if last { remaining } else { (remaining * share / 100).max(1) };
            let fill_price = price.saturating_sub(*improvement).max(m.min_price.0);
            let notional = m.notional(PriceTicks(fill_price), QtyLots(lots)).unwrap();
            let role = if *maker { LiquidityRole::Maker } else { LiquidityRole::Taker };
            let fee = fees.charge_fill(role, notional, m.fees).unwrap();
            reservation -= notional.0 + fee.0;
            prop_assert!(reservation >= 0, "reservation overdrawn: {reservation}");
            remaining -= lots;
        }
        prop_assert!(reservation >= 0);
    }

    /// A seller's base reservation equals exactly the base delivered by a
    /// complete fill, and the seller fee is always below proceeds.
    #[test]
    fn sell_reservation_matches_delivery((price, qty) in admissible_buy(), maker in any::<bool>()) {
        let m = market();
        let order = m.validate_ticks(Side::Sell, PriceTicks(price), QtyLots(qty)).unwrap();
        prop_assert_eq!(order.reserve_amount.0 as u128, qty as u128 * m.lot_base_atomic as u128);
        let rate = if maker { m.fees.maker_ppm } else { m.fees.taker_ppm };
        let fee = fee_ceil(order.notional, rate).unwrap();
        prop_assert!(fee.0 < order.notional.0);
    }

    #[test]
    fn price_and_quantity_round_trip(price in 0u64..=2_000_000_000, qty in 0u64..=20_000_000) {
        let m = market();
        prop_assert_eq!(m.parse_price(&m.format_price(PriceTicks(price))), Ok(PriceTicks(price)));
        prop_assert_eq!(m.parse_quantity(&m.format_quantity(QtyLots(qty))), Ok(QtyLots(qty)));
    }

    #[test]
    fn decimal_round_trip(value in any::<u64>(), decimals in 0u32..=18) {
        let text = format_decimal(value as u128, decimals);
        prop_assert_eq!(parse_decimal(&text, decimals), Ok(value as u128));
    }

    /// Arbitrary client strings never panic and are either rejected or produce
    /// an order that satisfies every bound.
    #[test]
    fn validation_never_panics(
        price in "\\PC{0,48}",
        quantity in "\\PC{0,48}",
        sell in any::<bool>(),
        market_order in any::<bool>(),
        tif in 0u8..3,
    ) {
        let m = market();
        let result = m.validate_limit_order(LimitOrderInput {
            side: if sell { Side::Sell } else { Side::Buy },
            order_type: if market_order { OrderType::Market } else { OrderType::Limit },
            time_in_force: [TimeInForce::Gtc, TimeInForce::Ioc, TimeInForce::Fok][tif as usize],
            price: Some(&price),
            quantity: &quantity,
        });
        if let Ok(order) = result {
            prop_assert!(order.price >= m.min_price && order.price <= m.max_price);
            prop_assert!(order.quantity.0 >= 1 && order.quantity <= m.max_quantity);
            prop_assert!(order.notional >= m.min_notional);
        }
    }

    /// Digit strings near the bounds are classified, never rounded.
    #[test]
    fn numeric_strings_are_exact(int_part in "[0-9]{1,12}", frac in "[0-9]{0,6}") {
        let m = market();
        let text = if frac.is_empty() { int_part.clone() } else { format!("{int_part}.{frac}") };
        if let Ok(price) = m.parse_price(&text) {
            let back = m.format_price(price);
            prop_assert_eq!(parse_decimal(&back, 6).unwrap(), parse_decimal(&text, 6).unwrap());
        }
        if let Ok(qty) = m.parse_quantity(&text) {
            let back = m.format_quantity(qty);
            prop_assert_eq!(parse_decimal(&back, 9).unwrap(), parse_decimal(&text, 9).unwrap());
        }
    }
}
