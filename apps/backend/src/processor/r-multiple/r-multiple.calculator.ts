import { Fill } from "../fills/fills.types";

export type RMultipleMetrics = {
  rMultipleAvg: number | null;
  rMultipleMedian: number | null;
};

function median(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  if (sorted.length % 2 === 0) {
    return (sorted[mid - 1] + sorted[mid]) / 2;
  }
  return sorted[mid];
}

export function calculateRMultiple(
  fills: Fill[],
  avgLoss: number | null
): RMultipleMetrics {
  if (avgLoss === null || avgLoss === 0) {
    return { rMultipleAvg: null, rMultipleMedian: null };
  }

  const multiples = fills
    .filter((fill) => fill.net !== 0)
    .map((fill) => fill.net / avgLoss);

  if (multiples.length === 0) {
    return { rMultipleAvg: null, rMultipleMedian: null };
  }

  const average =
    multiples.reduce((sum, value) => sum + value, 0) / multiples.length;

  return {
    rMultipleAvg: average,
    rMultipleMedian: median(multiples),
  };
}
