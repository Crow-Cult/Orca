import { Fill } from "./fills/fills.types";
import { buildFills } from "./fills/fills.calculator";
import { calculateActivity } from "./activity/activity.calculator";
import { calculatePerformance } from "./performance/performance.calculator";
import { calculateRMultiple } from "./r-multiple/r-multiple.calculator";
import { calculateRisk } from "./risk/risk.calculator";

function fill(overrides: Partial<Fill> & Pick<Fill, "id" | "time" | "side">): Fill {
  return {
    portfolioId: "p",
    asset: "btc",
    direction: "long",
    amount: 1,
    value: 0,
    net: 0,
    cost: 0,
    tradeReturn: null,
    ...overrides,
  };
}

describe("trading performance calculators", () => {
  const fills: Fill[] = [
    fill({ id: "1", time: 0, side: "open", asset: "btc" }),
    fill({
      id: "2",
      time: 1_000,
      side: "close",
      asset: "btc",
      net: 100,
      cost: 500,
      tradeReturn: 0.2,
    }),
    fill({ id: "3", time: 5_000, side: "open", asset: "btc" }),
    fill({
      id: "4",
      time: 8_000,
      side: "close",
      asset: "btc",
      net: -50,
      cost: 500,
      tradeReturn: -0.1,
    }),
    fill({ id: "5", time: 9_000, side: "open", asset: "eth" }),
    fill({
      id: "6",
      time: 10_000,
      side: "close",
      asset: "eth",
      net: -25,
      cost: 250,
      tradeReturn: -0.25,
    }),
    fill({ id: "7", time: 10_500, side: "open", asset: "sol" }),
    fill({
      id: "8",
      time: 10_500,
      side: "close",
      asset: "sol",
      net: 0,
      cost: 100,
      tradeReturn: 0,
    }),
    fill({ id: "9", time: 11_000, side: "open", asset: "eth" }),
  ];

  it("computes performance, risk, r-multiples, and activity from a fixed fill list", () => {
    const performance = calculatePerformance(fills);
    const risk = calculateRisk(fills);
    const rMultiple = calculateRMultiple(fills, performance.avgLoss);
    const activity = calculateActivity(fills);

    expect(performance.totalReturn).toBe(25);
    expect(performance.tradesCount).toBe(9);
    expect(performance.winRate).toBeCloseTo(100 / 3);
    expect(performance.avgWin).toBe(100);
    expect(performance.avgLoss).toBe(37.5);
    expect(performance.profitFactor).toBeCloseTo(100 / 75);
    expect(performance.expectancy).toBeCloseTo(25 / 3);

    expect(risk.maxDrawdown).toBeCloseTo(0.75);
    expect(risk.volatility).toBeCloseTo(Math.sqrt(0.035625) * 100);
    expect(risk.sharpeRatio).toBeCloseTo(-0.0375 / Math.sqrt(0.035625));
    expect(risk.sortinoRatio).toBeCloseTo(-0.0375 / Math.sqrt(0.01125));
    expect(risk.cagr).toBeNull();
    expect(risk.calmarRatio).toBeNull();
    expect(risk.riskPerTrade).toBeNull();

    expect(rMultiple.rMultipleAvg).toBeCloseTo(2 / 9);
    expect(rMultiple.rMultipleMedian).toBeCloseTo(-2 / 3);

    expect(activity.avgHoldingTimeMs).toBe(1250);
    expect(activity.exposure).toBeCloseTo((5000 / 11000) * 100);
  });

  it("builds close nets with FIFO cost and ignores quote and cash legs", () => {
    const built = buildFills([
      {
        id: "deposit",
        portfolioId: "p",
        asset: "usdt",
        time: "2024-01-01T00:00:00Z",
        type: "deposit",
        amount: 10_000,
        value: 10_000,
      },
      {
        id: "open",
        portfolioId: "p",
        asset: "btc",
        time: "2024-01-02T00:00:00Z",
        type: "buy",
        amount: 0.4,
        value: 100,
      },
      {
        id: "quote-leg",
        portfolioId: "p",
        asset: "usdt",
        time: "2024-01-02T00:00:00Z",
        type: "sell",
        amount: 100,
        value: 100,
      },
      {
        id: "add",
        portfolioId: "p",
        asset: "btc",
        time: "2024-02-01T00:00:00Z",
        type: "buy",
        amount: 0.2,
        value: 60,
      },
      {
        id: "close",
        portfolioId: "p",
        asset: "btc",
        time: "2024-03-01T00:00:00Z",
        type: "sell",
        amount: 0.5,
        value: 200,
      },
    ]);

    expect(built.map((item) => item.id)).toEqual(["open", "add", "close"]);
    expect(built[0].net).toBe(0);
    expect(built[0].side).toBe("open");
    expect(built[2].side).toBe("close");
    expect(built[2].direction).toBe("long");
    expect(built[2].cost).toBeCloseTo(130);
    expect(built[2].net).toBeCloseTo(70);
    expect(built[2].tradeReturn).toBeCloseTo(70 / 130);
  });

  it("caps profit factor at 999 when there are no losses", () => {
    const performance = calculatePerformance([
      fill({ id: "win", time: 1, side: "close", net: 40, tradeReturn: 0.2 }),
    ]);

    expect(performance.profitFactor).toBe(999);
    expect(performance.expectancy).toBe(40);
  });

  it("caps max drawdown at 1 when equity falls through zero", () => {
    const risk = calculateRisk([
      fill({ id: "win", time: 1, side: "close", net: 100, tradeReturn: 0.5 }),
      fill({
        id: "loss",
        time: 2,
        side: "close",
        net: -250,
        tradeReturn: -1.2,
      }),
    ]);

    expect(risk.maxDrawdown).toBe(1);
  });
});
