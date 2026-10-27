-- Durable ledger projections. The journal stays in public.events.
-- Applied by the ledger migration runner; safe to re-run only as a recorded version.

CREATE SCHEMA IF NOT EXISTS ledger;

CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS ledger.balances (
    account TEXT NOT NULL,
    asset TEXT NOT NULL,
    available_amount BIGINT NOT NULL DEFAULT 0,
    locked_amount BIGINT NOT NULL DEFAULT 0,
    scale INTEGER NOT NULL,
    PRIMARY KEY (account, asset)
);

CREATE TABLE IF NOT EXISTS ledger.reservations (
    order_id TEXT NOT NULL,
    asset TEXT NOT NULL,
    account TEXT NOT NULL,
    scale INTEGER NOT NULL,
    reserved BIGINT NOT NULL,
    consumed BIGINT NOT NULL,
    released BIGINT NOT NULL,
    PRIMARY KEY (order_id, asset),
    CHECK (reserved >= 0 AND consumed >= 0 AND released >= 0),
    CHECK (reserved >= consumed + released)
);

CREATE TABLE IF NOT EXISTS ledger.settlement_receipts (
    trade_id TEXT PRIMARY KEY,
    buyer_account TEXT NOT NULL,
    seller_account TEXT NOT NULL,
    buyer_order_id TEXT NOT NULL,
    seller_order_id TEXT NOT NULL,
    base_asset TEXT NOT NULL,
    quote_asset TEXT NOT NULL,
    base_amount BIGINT NOT NULL,
    base_scale INTEGER NOT NULL,
    quote_notional BIGINT NOT NULL,
    quote_scale INTEGER NOT NULL,
    buyer_fee BIGINT NOT NULL,
    seller_fee BIGINT NOT NULL,
    fee_account TEXT NOT NULL,
    event_id UUID NOT NULL REFERENCES events (event_id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE idempotency_keys
    ADD COLUMN IF NOT EXISTS payload_canonical TEXT NOT NULL DEFAULT '';
