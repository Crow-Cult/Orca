export const QUOTE_ASSETS = new Set(["usdt", "usdc"]);

export type FillSide = "open" | "close";

export type FillDirection = "long";

export type FillInput = {
  id: string;
  portfolioId: string;
  asset: string;
  time: string | Date;
  type: string;
  amount: number;
  value: number;
};

export type Fill = {
  id: string;
  portfolioId: string;
  asset: string;
  time: number;
  side: FillSide;
  direction: FillDirection;
  amount: number;
  value: number;
  net: number;
  cost: number;
  tradeReturn: number | null;
};
