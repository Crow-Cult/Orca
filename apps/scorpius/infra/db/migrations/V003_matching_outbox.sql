CREATE SCHEMA IF NOT EXISTS matching;

CREATE TABLE IF NOT EXISTS matching.outbox (
    outbox_id BIGSERIAL PRIMARY KEY,
    market_id INTEGER NOT NULL,
    sequence BIGINT NOT NULL,
    trade_id TEXT NOT NULL UNIQUE,
    payload JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    delivered_at TIMESTAMPTZ
);
