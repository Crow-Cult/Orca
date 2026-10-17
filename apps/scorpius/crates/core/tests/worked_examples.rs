//! Reproduces the money-contract worked examples from the shared fixture.

use scorpius_core::fees::{fee_ceil, FeeRates, LiquidityRole, OrderFees};
use scorpius_core::market_config::{MarketRegistry, DEFAULT_MARKETS_CONFIG};
use scorpius_core::{
    AssetId, AtomicAmount, LimitOrderInput, MarketConfig, MarketId, OrderType, PriceTicks, QtyLots,
    RejectCode, Side, TimeInForce,
};
use serde_json::Value;
use std::path::Path;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/sol_usdc_examples.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn registry() -> MarketRegistry {
    MarketRegistry::load(Path::new(DEFAULT_MARKETS_CONFIG)).unwrap()
}

fn market() -> MarketConfig {
    registry().get(MarketId(2)).unwrap().clone()
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not an integer: {v}"))
}

fn side(s: &str) -> Side {
    match s {
        "buy" => Side::Buy,
        "sell" => Side::Sell,
        other => panic!("side {other}"),
    }
}

fn order_type(s: &str) -> OrderType {
    match s {
        "limit" => OrderType::Limit,
        "market" => OrderType::Market,
        other => panic!("type {other}"),
    }
}

fn tif(s: &str) -> TimeInForce {
    match s {
        "gtc" => TimeInForce::Gtc,
        "ioc" => TimeInForce::Ioc,
        "fok" => TimeInForce::Fok,
        other => panic!("tif {other}"),
    }
}

/// Validates a fixture request body the way a service does: registry lookup
/// first, then market-level validation.
fn validate(
    registry: &MarketRegistry,
    request: &Value,
) -> Result<scorpius_core::ValidatedOrder, RejectCode> {
    let market_id = u32::try_from(int(&request["market_id"])).unwrap();
    let market = registry.get(MarketId(market_id))?;
    market.validate_limit_order(LimitOrderInput {
        side: side(request["side"].as_str().unwrap()),
        order_type: order_type(request["type"].as_str().unwrap()),
        time_in_force: tif(request["time_in_force"].as_str().unwrap()),
        price: request["price"].as_str(),
        quantity: request["quantity"].as_str().unwrap(),
    })
}

fn rates(f: &Value) -> FeeRates {
    FeeRates {
        maker_ppm: int(&f["fee_rates_ppm"]["maker"]) as u32,
        taker_ppm: int(&f["fee_rates_ppm"]["taker"]) as u32,
    }
}

#[test]
fn fixture_rates_match_config() {
    let f = fixture();
    assert_eq!(market().fees, rates(&f));
}

#[test]
fn example_7_1_valid_limit_buy() {
    let f = fixture();
    let ex = &f["valid_limit_buy"];
    let order = validate(&registry(), &ex["request"]).unwrap();
    assert_eq!(order.price, PriceTicks(int(&ex["price_ticks"]) as u64));
    assert_eq!(order.quantity, QtyLots(int(&ex["quantity_lots"]) as u64));
    assert_eq!(order.notional, AtomicAmount(int(&ex["notional"])));
    assert_eq!(
        order.reserve_asset_id,
        AssetId(int(&ex["reserve_asset_id"]) as u32)
    );
    assert_eq!(order.reserve_amount, AtomicAmount(int(&ex["reserve"])));
    assert_eq!(
        order.reserve_amount.0 - order.notional.0,
        int(&ex["fee_reserve"])
    );
    assert_eq!(
        market().quote.format_atomic(order.reserve_amount),
        ex["reserve_display"].as_str().unwrap()
    );
}

#[test]
fn valid_limit_sell_reserves_base() {
    let f = fixture();
    let ex = &f["valid_limit_sell"];
    let order = validate(&registry(), &ex["request"]).unwrap();
    assert_eq!(
        order.reserve_asset_id,
        AssetId(int(&ex["reserve_asset_id"]) as u32)
    );
    assert_eq!(order.reserve_amount, AtomicAmount(int(&ex["reserve"])));
    assert_eq!(
        market().base.format_atomic(order.reserve_amount),
        ex["reserve_display"].as_str().unwrap()
    );
}

#[test]
fn example_7_2_fills_price_improvement_and_release() {
    let f = fixture();
    let m = market();
    let rates = rates(&f);
    let mut reservation = int(&f["valid_limit_buy"]["reserve"]);
    let mut fees = OrderFees::default();
    let mut total_debit = 0;
    let mut base_received = 0;

    for fill in f["fills"].as_array().unwrap() {
        let price = m.parse_price(fill["price"].as_str().unwrap()).unwrap();
        let qty = m
            .parse_quantity(fill["quantity"].as_str().unwrap())
            .unwrap();
        assert_eq!(price.0, int(&fill["price_ticks"]) as u64);
        assert_eq!(qty.0, int(&fill["quantity_lots"]) as u64);
        let notional = m.notional(price, qty).unwrap();
        assert_eq!(notional.0, int(&fill["notional"]));
        let role = match fill["role"].as_str().unwrap() {
            "maker" => LiquidityRole::Maker,
            _ => LiquidityRole::Taker,
        };
        let fee = fees.charge_fill(role, notional, rates).unwrap();
        assert_eq!(fee.0, int(&fill["fee"]));
        reservation -= notional.0 + fee.0;
        total_debit += notional.0 + fee.0;
        base_received += qty.0 as i64 * m.lot_base_atomic as i64;
        assert_eq!(reservation, int(&fill["reservation_left"]));
    }

    assert_eq!(reservation, int(&f["final_release"]));
    assert_eq!(
        m.quote.format_atomic(AtomicAmount(reservation)),
        f["final_release_display"].as_str().unwrap()
    );
    assert_eq!(total_debit, int(&f["buyer_total_debit"]));
    assert_eq!(base_received, int(&f["buyer_base_received"]));

    let fill_1 = AtomicAmount(int(&f["fills"][0]["notional"]));
    let maker_fee = fee_ceil(fill_1, rates.maker_ppm).unwrap();
    assert_eq!(
        fill_1.0 - maker_fee.0,
        int(&f["fill_1_maker_seller_proceeds"])
    );
}

#[test]
fn example_7_3_rounding() {
    let f = fixture();
    let ex = &f["rounding"];
    let m = market();
    let price = m.parse_price(ex["price"].as_str().unwrap()).unwrap();
    assert_eq!(price.0, int(&ex["price_ticks"]) as u64);
    let notional = m
        .notional(price, QtyLots(int(&ex["quantity_lots"]) as u64))
        .unwrap();
    assert_eq!(notional.0, int(&ex["notional"]));
    let mut fees = OrderFees::default();
    let fee = fees
        .charge_fill(LiquidityRole::Taker, notional, rates(&f))
        .unwrap();
    assert_eq!(fee.0, int(&ex["taker_fee"]));
}

#[test]
fn example_7_6_cancel_after_first_fill_releases_remaining_reservation() {
    let f = fixture();
    let m = market();
    let first = &f["fills"][0];
    let mut fees = OrderFees::default();
    let notional = AtomicAmount(int(&first["notional"]));
    let fee = fees
        .charge_fill(LiquidityRole::Taker, notional, rates(&f))
        .unwrap();
    let release = int(&f["valid_limit_buy"]["reserve"]) - notional.0 - fee.0;
    let ex = &f["cancel_after_fill_1"];
    assert_eq!(release, int(&ex["release"]));
    assert_eq!(
        m.quote.format_atomic(AtomicAmount(release)),
        ex["release_display"].as_str().unwrap()
    );
    assert_eq!(
        m.format_quantity(QtyLots(int(&first["quantity_lots"]) as u64)),
        ex["filled_quantity"].as_str().unwrap()
    );
}

#[test]
fn example_7_4_rejections_before_mutation() {
    let f = fixture();
    let registry = registry();
    let base = &f["valid_limit_buy"]["request"];
    let mut checked = 0;
    for case in f["rejections"].as_array().unwrap() {
        if case["layer"].as_str() == Some("gateway") {
            continue;
        }
        let mut request = base.clone();
        for (key, value) in case["override"].as_object().unwrap() {
            request[key] = value.clone();
        }
        let expected: RejectCode = case["code"].as_str().unwrap().parse().unwrap();
        assert_eq!(
            validate(&registry, &request).unwrap_err(),
            expected,
            "{case}"
        );
        checked += 1;
    }
    assert!(checked >= 15);
}
