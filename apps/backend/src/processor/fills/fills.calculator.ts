import { Fill, FillInput, QUOTE_ASSETS } from "./fills.types";

const AMOUNT_EPSILON = 1e-10;

function compareInputs(a: FillInput, b: FillInput) {
  const timeDelta = new Date(a.time).getTime() - new Date(b.time).getTime();
  if (timeDelta !== 0) return timeDelta;
  if (a.type !== b.type) return a.type === "buy" ? -1 : 1;
  return String(a.id).localeCompare(String(b.id));
}

type Lot = {
  amount: number;
  value: number;
};

export function buildFills(inputs: FillInput[]): Fill[] {
  const eligible = inputs
    .filter((tx) => {
      const asset = tx.asset?.toLowerCase();
      return (
        (tx.type === "buy" || tx.type === "sell") &&
        asset &&
        !QUOTE_ASSETS.has(asset) &&
        Number(tx.amount) > 0
      );
    })
    .sort(compareInputs);

  const books = new Map<string, Lot[]>();
  const fills: Fill[] = [];

  for (const tx of eligible) {
    const asset = tx.asset.toLowerCase();
    const key = `${tx.portfolioId}:${asset}`;
    const book = books.get(key) ?? [];
    books.set(key, book);

    const amount = Number(tx.amount);
    const value = Number(tx.value) || 0;
    const time = new Date(tx.time).getTime();

    if (tx.type === "buy") {
      book.push({ amount, value });
      fills.push({
        id: String(tx.id),
        portfolioId: String(tx.portfolioId),
        asset,
        time,
        side: "open",
        direction: "long",
        amount,
        value,
        net: 0,
        cost: 0,
        tradeReturn: null,
      });
      continue;
    }

    let remaining = amount;
    let cost = 0;

    while (remaining > AMOUNT_EPSILON && book.length > 0) {
      const lot = book[0];
      const take = Math.min(remaining, lot.amount);
      const fraction = lot.amount > 0 ? take / lot.amount : 0;
      const takenValue = lot.value * fraction;
      cost += takenValue;
      lot.amount -= take;
      lot.value -= takenValue;
      remaining -= take;
      if (lot.amount <= AMOUNT_EPSILON) book.shift();
    }

    if (remaining < 0) remaining = 0;
    const matched = amount - remaining;
    const proceeds = amount > 0 ? value * (matched / amount) : 0;
    const net = proceeds - cost;

    fills.push({
      id: String(tx.id),
      portfolioId: String(tx.portfolioId),
      asset,
      time,
      side: "close",
      direction: "long",
      amount,
      value,
      net,
      cost,
      tradeReturn: cost > 0 ? net / cost : null,
    });
  }

  return fills;
}
