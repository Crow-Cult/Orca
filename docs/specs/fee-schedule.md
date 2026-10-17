# Scorpius base fee schedule

Confirmed by Ali Ahmadi on 2026-10-17. Decisions: DR-0007, DR-0008 and DR-0015 in the [decision register](../decisions/README.md). These are Scorpius product choices supplied by the owner, not a claim about another venue's current rates.

| Product | Maker | Taker | Maker ppm | Taker ppm |
| --- | --- | --- | --- | --- |
| Spot | 0.040% | 0.070% | 400 | 700 |
| Perpetual futures | 0.015% | 0.045% | 150 | 450 |

```yaml
status: base_rates_confirmed
owner: Ali Ahmadi
spot:
  maker_ppm: 400
  taker_ppm: 700
  fee_asset: USDC
  rounding: ceil_cumulative_per_order_and_role   # incremental charge per fill (DR-0015)
perpetuals:
  maker_ppm: 150
  taker_ppm: 450
perpetual_maker_tiers:
  status: deferred_parameters_unresolved
  zero_or_negative_rates: permitted_in_future_design
```

One percent is 10,000 ppm; 1 ppm is 0.0001%. For 1,000 quote units of notional, base spot maker/taker charges before rounding are 0.40/0.70 quote units; perpetual maker/taker charges are 0.15/0.45 quote units.

Spot SOL/USDC beta applies these base rates to mock and Devnet trading balances. There is no separate approved zero-fee override. Perpetual rates are recorded for M6 and do not expand the spot MVP.

Spot fees are charged in USDC. Each order's fee is calculated cumulatively per liquidity role and rounded up to one USDC atomic unit, and each fill charges only the increment (DR-0015, resolves U-03). The reservation formula and release policy are part of the accepted [markets, money and identity](markets-money-identity.md#5-fees-and-reservations) contract (DR-0012). These are planning decisions; fee calculation is not yet implemented or tested.

Higher-tier perpetual maker fees may reach zero or negative rebates. No tier thresholds, discount amounts, volume windows, rebate funding or eligibility have been supplied. U-12 must resolve these before enabling tiers. The current positive spot-fee arithmetic must not be reused blindly for negative rebates: that requires signed fee postings and a separately reviewed funding/rounding policy. Tiered fees remain outside the initial spot MVP.
