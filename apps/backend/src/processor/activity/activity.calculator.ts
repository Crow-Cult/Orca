import { Fill } from "../fills/fills.types";

export type ActivityMetrics = {
  avgHoldingTimeMs: number | null;
  exposure: number | null;
};

type Interval = {
  start: number;
  end: number;
};

function coveredDuration(intervals: Interval[]): number {
  const sorted = intervals
    .filter((interval) => interval.end > interval.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);

  let total = 0;
  let currentStart = 0;
  let currentEnd = 0;
  let open = false;

  for (const interval of sorted) {
    if (!open || interval.start > currentEnd) {
      if (open) total += currentEnd - currentStart;
      currentStart = interval.start;
      currentEnd = interval.end;
      open = true;
      continue;
    }

    if (interval.end > currentEnd) currentEnd = interval.end;
  }

  if (open) total += currentEnd - currentStart;
  return total;
}

export function calculateActivity(fills: Fill[]): ActivityMetrics {
  if (fills.length === 0) {
    return { avgHoldingTimeMs: null, exposure: null };
  }

  const first = Math.min(...fills.map((fill) => fill.time));
  const last = Math.max(...fills.map((fill) => fill.time));
  const groups = new Map<string, Fill[]>();

  for (const fill of fills) {
    const key = `${fill.portfolioId}|${fill.asset}|${fill.direction}`;
    const group = groups.get(key) ?? [];
    group.push(fill);
    groups.set(key, group);
  }

  const durations: number[] = [];
  const intervals: Interval[] = [];

  for (const group of groups.values()) {
    const ordered = [...group].sort(
      (a, b) => a.time - b.time || (a.side === "open" ? -1 : 1)
    );
    let pendingOpen: Fill | null = null;

    for (const fill of ordered) {
      if (fill.side === "open") {
        if (pendingOpen === null) pendingOpen = fill;
        continue;
      }

      if (pendingOpen === null) continue;

      durations.push(fill.time - pendingOpen.time);
      intervals.push({ start: pendingOpen.time, end: fill.time });
      pendingOpen = null;
    }

    if (pendingOpen !== null) {
      intervals.push({ start: pendingOpen.time, end: last });
    }
  }

  const avgHoldingTimeMs =
    durations.length === 0
      ? null
      : durations.reduce((sum, duration) => sum + duration, 0) /
        durations.length;

  const span = last - first;
  if (span <= 0) {
    return { avgHoldingTimeMs, exposure: null };
  }

  const exposure = Math.min(
    100,
    Math.max(0, (coveredDuration(intervals) / span) * 100)
  );

  return { avgHoldingTimeMs, exposure };
}
