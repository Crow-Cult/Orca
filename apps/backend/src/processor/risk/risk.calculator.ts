import { Fill } from "../fills/fills.types";

export type RiskMetrics = {
  maxDrawdown: number | null;
  volatility: number | null;
  sharpeRatio: number | null;
  sortinoRatio: number | null;
  calmarRatio: null;
  cagr: null;
  riskPerTrade: null;
};

function mean(values: number[]): number {
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

function sampleStdev(values: number[]): number | null {
  if (values.length < 2) return null;
  const average = mean(values);
  const sumOfSquares = values.reduce(
    (sum, value) => sum + (value - average) ** 2,
    0
  );
  return Math.sqrt(sumOfSquares / (values.length - 1));
}

export function calculateRisk(fills: Fill[]): RiskMetrics {
  let equity = 0;
  let peak = 0;
  let maxDrawdown: number | null = null;

  for (const fill of fills) {
    equity += fill.net;
    if (equity > peak) peak = equity;
    if (peak > 0) {
      const drawdown = Math.min(1, (peak - equity) / peak);
      if (maxDrawdown === null || drawdown > maxDrawdown) {
        maxDrawdown = drawdown;
      }
    }
  }

  const returns = fills
    .map((fill) => fill.tradeReturn)
    .filter((value): value is number => value !== null);
  const deviation = sampleStdev(returns);
  const averageReturn = returns.length === 0 ? null : mean(returns);
  const downsideDeviation = sampleStdev(returns.filter((value) => value < 0));

  return {
    maxDrawdown,
    volatility: deviation === null ? null : deviation * 100,
    sharpeRatio:
      averageReturn === null || deviation === null || deviation === 0
        ? null
        : averageReturn / deviation,
    sortinoRatio:
      averageReturn === null ||
      downsideDeviation === null ||
      downsideDeviation === 0
        ? null
        : averageReturn / downsideDeviation,
    calmarRatio: null,
    cagr: null,
    riskPerTrade: null,
  };
}
