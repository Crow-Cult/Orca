import { Fill } from "../fills/fills.types";

export type PerformanceMetrics = {
  totalReturn: number;
  tradesCount: number;
  winRate: number | null;
  avgWin: number | null;
  avgLoss: number | null;
  profitFactor: number | null;
  expectancy: number | null;
};

function mean(values: number[]): number | null {
  if (values.length === 0) return null;
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

export function calculatePerformance(fills: Fill[]): PerformanceMetrics {
  const totalReturn = fills.reduce((sum, fill) => sum + fill.net, 0);
  const wins = fills.filter((fill) => fill.net > 0);
  const losses = fills.filter((fill) => fill.net < 0);
  const decided = wins.length + losses.length;
  const winNets = wins.map((fill) => fill.net);
  const lossAbsolutes = losses.map((fill) => Math.abs(fill.net));
  const avgWin = mean(winNets);
  const avgLoss = mean(lossAbsolutes);
  const grossProfit = winNets.reduce((sum, net) => sum + net, 0);
  const grossLoss = lossAbsolutes.reduce((sum, net) => sum + net, 0);

  let profitFactor: number | null = null;
  if (grossLoss > 0) {
    profitFactor = grossProfit / grossLoss;
  } else if (grossProfit > 0) {
    profitFactor = 999;
  }

  let expectancy: number | null = null;
  if (decided > 0) {
    const winRate = wins.length / decided;
    const lossRate = 1 - winRate;
    expectancy = winRate * (avgWin ?? 0) - lossRate * (avgLoss ?? 0);
  }

  return {
    totalReturn,
    tradesCount: fills.length,
    winRate: decided === 0 ? null : (wins.length / decided) * 100,
    avgWin,
    avgLoss,
    profitFactor,
    expectancy,
  };
}
