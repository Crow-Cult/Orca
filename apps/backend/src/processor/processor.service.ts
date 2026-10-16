import { PriceConversionService } from "@/price/price-conversion.service";
import { TransactionService } from "@/transaction/transaction.service";
import { Injectable } from "@nestjs/common";
import { ActivityService } from "./activity/activity.service";
import { FillsService } from "./fills/fills.service";
import { PerformanceService } from "./performance/performance.service";
import { TradingPerformance } from "./processor.types";
import { RMultipleService } from "./r-multiple/r-multiple.service";
import { RiskService } from "./risk/risk.service";

@Injectable()
export class ProcessorService {
  constructor(
    private readonly transactionService: TransactionService,
    private readonly priceConversionService: PriceConversionService,
    private readonly fillsService: FillsService,
    private readonly performanceService: PerformanceService,
    private readonly riskService: RiskService,
    private readonly rMultipleService: RMultipleService,
    private readonly activityService: ActivityService
  ) {}

  async getPerformance(
    portfolioIds: string | string[],
    userId: string,
    quote = "usdt"
  ): Promise<TradingPerformance> {
    const transactions = await this.transactionService.getForPerformance(
      portfolioIds,
      userId
    );
    const fills = this.fillsService.build(transactions);
    const performance = this.performanceService.calculate(fills);
    const risk = this.riskService.calculate(fills);
    const rMultiple = this.rMultipleService.calculate(
      fills,
      performance.avgLoss
    );
    const activity = this.activityService.calculate(fills);
    const rate = await this.priceConversionService.getConversionRate(quote);
    const money = (value: number | null) =>
      value === null ? null : value / rate;

    return {
      totalReturn: money(performance.totalReturn) ?? 0,
      tradesCount: performance.tradesCount,
      winRate: performance.winRate,
      avgWin: money(performance.avgWin),
      avgLoss: money(performance.avgLoss),
      profitFactor: performance.profitFactor,
      expectancy: money(performance.expectancy),
      maxDrawdown: risk.maxDrawdown,
      volatility: risk.volatility,
      sharpeRatio: risk.sharpeRatio,
      sortinoRatio: risk.sortinoRatio,
      calmarRatio: risk.calmarRatio,
      cagr: risk.cagr,
      rMultipleAvg: rMultiple.rMultipleAvg,
      rMultipleMedian: rMultiple.rMultipleMedian,
      avgHoldingTimeMs: activity.avgHoldingTimeMs,
      exposure: activity.exposure,
      riskPerTrade: risk.riskPerTrade,
    };
  }
}
