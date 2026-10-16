import { Transaction, TransactionType } from "@/connection/connection.abstract";
import { Portfolio } from "@orca/types";

export type MockPortfolio =
    & Pick<
        Portfolio,
        `connection_name` | `title` | `meta` | `group_id`
    >
    & { transactions: Transaction[]; color: string; disabled?: boolean };

export type MockAccount = {
    user: string;
    portfolios: MockPortfolio[];
};

function tx(
    id: string,
    time: string,
    asset: string,
    type: TransactionType,
    amount: number,
): Transaction {
    return { id, time, asset, type, amount };
}

/**
 * Three books for adam@orca.com. Each trade is two legs, and the stablecoin
 * leg equals quantity times the spot price stored for that timestamp, so
 * transaction values line up with public.price. Activity starts after the
 * earliest stored price (2023-10-13).
 */
export const MOCK_ACCOUNTS: MockAccount[] = [
    {
        user: `adam@orca.com`,
        portfolios: [
            {
                connection_name: "mock",
                title: "Core Holdings",
                color: "#f7931a",
                disabled: false,
                group_id: null,
                meta: {
                    api_key: "mock-api-key-1",
                },
                transactions: [
                    tx("core-001", "2023-11-01T09:00:00Z", "usdt", "deposit", 80_000),
                    // Flat round trips before the first lasting position: a win, a gap, then a loss.
                    // USDT legs are quantity times the BTCUSDT 3-minute close at that timestamp.
                    tx("core-032", "2023-11-03T06:00:00Z", "btc", "buy", 0.02),
                    tx("core-033", "2023-11-03T06:00:00Z", "usdt", "sell", 690.38),
                    tx("core-034", "2023-11-09T12:00:00Z", "btc", "sell", 0.02),
                    tx("core-035", "2023-11-09T12:00:00Z", "usdt", "buy", 735.84),
                    tx("core-040", "2023-11-09T15:00:00Z", "btc", "buy", 0.02),
                    tx("core-041", "2023-11-09T15:00:00Z", "usdt", "sell", 756.86),
                    tx("core-042", "2023-11-09T16:00:00Z", "btc", "sell", 0.02),
                    tx("core-043", "2023-11-09T16:00:00Z", "usdt", "buy", 744.05),
                    tx("core-036", "2023-11-10T18:00:00Z", "btc", "buy", 0.02),
                    tx("core-037", "2023-11-10T18:00:00Z", "usdt", "sell", 745.3),
                    tx("core-038", "2023-11-14T18:00:00Z", "btc", "sell", 0.02),
                    tx("core-039", "2023-11-14T18:00:00Z", "usdt", "buy", 721.6),
                    tx("core-002", "2023-11-15T14:00:00Z", "btc", "buy", 0.4),
                    tx("core-003", "2023-11-15T14:00:00Z", "usdt", "sell", 14_436.54),
                    tx("core-004", "2024-01-18T15:00:00Z", "btc", "buy", 0.2),
                    tx("core-005", "2024-01-18T15:00:00Z", "usdt", "sell", 8_539.82),
                    tx("core-006", "2024-02-14T11:00:00Z", "eth", "buy", 6),
                    tx("core-007", "2024-02-14T11:00:00Z", "usdt", "sell", 16_498.08),
                    tx("core-008", "2024-03-01T12:00:00Z", "usdt", "deposit", 40_000),
                    tx("core-009", "2024-05-20T16:00:00Z", "btc", "buy", 0.15),
                    tx("core-010", "2024-05-20T16:00:00Z", "usdt", "sell", 10_149.72),
                    tx("core-011", "2024-08-08T13:00:00Z", "eth", "buy", 4),
                    tx("core-012", "2024-08-08T13:00:00Z", "usdt", "sell", 9_916.44),
                    tx("core-013", "2024-09-02T09:30:00Z", "usdt", "deposit", 30_000),
                    tx("core-014", "2024-11-14T17:00:00Z", "btc", "sell", 0.1),
                    tx("core-015", "2024-11-14T17:00:00Z", "usdt", "buy", 8_889.4),
                    tx("core-016", "2025-01-22T10:00:00Z", "eth", "buy", 3),
                    tx("core-017", "2025-01-22T10:00:00Z", "usdt", "sell", 9_886.53),
                    tx("core-018", "2025-04-10T14:00:00Z", "btc", "buy", 0.12),
                    tx("core-019", "2025-04-10T14:00:00Z", "usdt", "sell", 9_712.61),
                    tx("core-020", "2025-06-02T08:45:00Z", "usdt", "withdrawal", 10_000),
                    tx("core-021", "2025-07-16T12:00:00Z", "eth", "sell", 2),
                    tx("core-022", "2025-07-16T12:00:00Z", "usdt", "buy", 6_301.38),
                    tx("core-023", "2025-10-02T15:00:00Z", "btc", "buy", 0.08),
                    tx("core-024", "2025-10-02T15:00:00Z", "usdt", "sell", 9_502.29),
                    tx("core-025", "2026-01-15T11:00:00Z", "eth", "buy", 2),
                    tx("core-026", "2026-01-15T11:00:00Z", "usdt", "sell", 6_731.76),
                    tx("core-027", "2026-03-10T09:15:00Z", "usdt", "withdrawal", 8_000),
                    tx("core-028", "2026-04-09T16:00:00Z", "btc", "buy", 0.05),
                    tx("core-029", "2026-04-09T16:00:00Z", "usdt", "sell", 3_615.64),
                    tx("core-030", "2026-07-21T13:00:00Z", "eth", "buy", 1.5),
                    tx("core-031", "2026-07-21T13:00:00Z", "usdt", "sell", 2_911.37),
                ],
            },
            {
                connection_name: "mock",
                title: "Growth",
                color: "#14f195",
                disabled: false,
                group_id: null,
                meta: {
                    api_key: "mock-api-key-2",
                },
                transactions: [
                    tx("growth-001", "2023-11-05T09:00:00Z", "usdt", "deposit", 35_000),
                    tx("growth-002", "2023-11-20T11:00:00Z", "sol", "buy", 50),
                    tx("growth-003", "2023-11-20T11:00:00Z", "usdt", "sell", 3_024),
                    tx("growth-004", "2023-12-12T14:00:00Z", "bnb", "buy", 8),
                    tx("growth-005", "2023-12-12T14:00:00Z", "usdt", "sell", 2_017.6),
                    tx("growth-006", "2024-01-09T10:00:00Z", "dot", "buy", 400),
                    tx("growth-007", "2024-01-09T10:00:00Z", "usdt", "sell", 2_929.2),
                    tx("growth-008", "2024-02-06T15:00:00Z", "ada", "buy", 5_000),
                    tx("growth-009", "2024-02-06T15:00:00Z", "usdt", "sell", 2_468.5),
                    tx("growth-010", "2024-03-18T12:00:00Z", "xrp", "buy", 4_000),
                    tx("growth-011", "2024-03-18T12:00:00Z", "usdt", "sell", 2_447.2),
                    tx("growth-012", "2024-04-22T16:00:00Z", "doge", "buy", 20_000),
                    tx("growth-013", "2024-04-22T16:00:00Z", "usdt", "sell", 3_166),
                    tx("growth-014", "2024-06-03T08:30:00Z", "usdt", "deposit", 20_000),
                    tx("growth-015", "2024-06-11T11:00:00Z", "sol", "buy", 40),
                    tx("growth-016", "2024-06-11T11:00:00Z", "usdt", "sell", 6_173.6),
                    tx("growth-017", "2024-07-19T14:00:00Z", "sol", "sell", 20),
                    tx("growth-018", "2024-07-19T14:00:00Z", "usdt", "buy", 3_345.2),
                    tx("growth-019", "2024-08-27T10:00:00Z", "bnb", "buy", 4),
                    tx("growth-020", "2024-08-27T10:00:00Z", "usdt", "sell", 2_209.2),
                    tx("growth-021", "2024-10-15T13:00:00Z", "ada", "sell", 1_500),
                    tx("growth-022", "2024-10-15T13:00:00Z", "usdt", "buy", 542.1),
                    tx("growth-023", "2024-12-03T15:00:00Z", "xrp", "sell", 1_500),
                    tx("growth-024", "2024-12-03T15:00:00Z", "usdt", "buy", 3_777.45),
                    tx("growth-025", "2025-01-28T11:00:00Z", "sol", "buy", 25),
                    tx("growth-026", "2025-01-28T11:00:00Z", "usdt", "sell", 5_979.25),
                    tx("growth-027", "2025-03-14T16:00:00Z", "doge", "sell", 8_000),
                    tx("growth-028", "2025-03-14T16:00:00Z", "usdt", "buy", 1_388.08),
                    tx("growth-029", "2025-05-06T10:00:00Z", "dot", "buy", 300),
                    tx("growth-030", "2025-05-06T10:00:00Z", "usdt", "sell", 1_166.1),
                    tx("growth-031", "2025-08-19T14:00:00Z", "bnb", "sell", 3),
                    tx("growth-032", "2025-08-19T14:00:00Z", "usdt", "buy", 2_532.9),
                    tx("growth-033", "2025-11-04T12:00:00Z", "xrp", "buy", 2_500),
                    tx("growth-034", "2025-11-04T12:00:00Z", "usdt", "sell", 5_709),
                    tx("growth-035", "2026-01-20T15:00:00Z", "ada", "buy", 2_500),
                    tx("growth-036", "2026-01-20T15:00:00Z", "usdt", "sell", 899.5),
                    tx("growth-037", "2026-02-12T09:20:00Z", "usdt", "withdrawal", 5_000),
                    tx("growth-038", "2026-04-14T11:00:00Z", "sol", "sell", 25),
                    tx("growth-039", "2026-04-14T11:00:00Z", "usdt", "buy", 2_147.75),
                    tx("growth-040", "2026-06-30T13:00:00Z", "doge", "buy", 10_000),
                    tx("growth-041", "2026-06-30T13:00:00Z", "usdt", "sell", 698.1),
                    tx("growth-042", "2026-09-08T10:00:00Z", "dot", "sell", 200),
                    tx("growth-043", "2026-09-08T10:00:00Z", "usdt", "buy", 218),
                ],
            },
            {
                connection_name: "mock",
                title: "Treasury",
                color: "#2775ca",
                disabled: false,
                group_id: null,
                meta: {
                    api_key: "mock-api-key-3",
                },
                transactions: [
                    tx("treasury-001", "2023-11-02T09:00:00Z", "usdt", "deposit", 150_000),
                    tx("treasury-002", "2023-11-08T10:30:00Z", "usdc", "deposit", 100_000),
                    tx("treasury-003", "2024-02-20T13:15:00Z", "usdt", "sell", 30_000),
                    tx("treasury-004", "2024-02-20T13:15:00Z", "usdc", "buy", 30_000),
                    tx("treasury-005", "2024-07-01T12:00:00Z", "btc", "buy", 0.25),
                    tx("treasury-006", "2024-07-01T12:00:00Z", "usdt", "sell", 15_678.91),
                    tx("treasury-007", "2025-02-10T15:00:00Z", "btc", "sell", 0.08),
                    tx("treasury-008", "2025-02-10T15:00:00Z", "usdt", "buy", 7_785.91),
                    tx("treasury-009", "2025-06-18T09:10:00Z", "usdt", "withdrawal", 25_000),
                    tx("treasury-010", "2025-09-01T14:00:00Z", "usdc", "withdrawal", 15_000),
                    tx("treasury-011", "2026-01-12T11:00:00Z", "btc", "buy", 0.12),
                    tx("treasury-012", "2026-01-12T11:00:00Z", "usdt", "sell", 10_857.32),
                    tx("treasury-013", "2026-05-04T10:05:00Z", "usdt", "deposit", 20_000),
                    tx("treasury-014", "2026-08-18T08:40:00Z", "usdt", "withdrawal", 12_000),
                ],
            },
        ],
    },
];
