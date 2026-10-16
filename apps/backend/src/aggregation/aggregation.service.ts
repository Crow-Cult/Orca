import { PageOptionsDto } from "@/pagination/dto";
import { PortfolioGroupService } from "@/portfolio/portfolio-group/portfolio-group.service";
import { PortfolioService } from "@/portfolio/portfolio.service";
import {
  PerformanceType,
  PortfolioType,
  Timeframe,
} from "@/portfolio/portfolio.types";
import { ProcessorService } from "@/processor/processor.service";
import { Injectable } from "@nestjs/common";

@Injectable()
export class AggregationService {
  constructor(
    private readonly portfolioService: PortfolioService,
    private readonly portfolioGroupService: PortfolioGroupService,
    private readonly processorService: ProcessorService
  ) {}

  async getBalance(
    id: string,
    userId: string,
    type: PortfolioType,
    quote: string = "usdt"
  ): Promise<{ balance: number }> {
    const portfolioIds = await this.getPortfolioIds(id, userId, type);
    return this.portfolioService.getBalance(portfolioIds, userId, quote);
  }

  async getAssets(
    id: string,
    userId: string,
    pageOptionsDto: PageOptionsDto,
    type: PortfolioType,
    quote: string = "usdt"
  ) {
    const portfolioIds = await this.getPortfolioIds(id, userId, type);
    return this.portfolioService.getAssetsPaginated(
      portfolioIds,
      userId,
      pageOptionsDto,
      quote
    );
  }

  async getAssetAllocation(
    id: string,
    userId: string,
    type: PortfolioType,
    quote: string = "usdt"
  ) {
    const portfolioIds = await this.getPortfolioIds(id, userId, type);
    return this.portfolioService.getAssetAllocation(
      portfolioIds,
      userId,
      quote
    );
  }

  async getAllocation(
    id: string,
    userId: string,
    type: PortfolioType,
    quote: string = "usdt"
  ) {
    const portfolioIds = await this.getPortfolioIds(id, userId, type);
    return this.portfolioService.getAllocation(portfolioIds, userId, quote);
  }

  async getTransactions(
    id: string,
    userId: string,
    pageOptionsDto: PageOptionsDto,
    type: PortfolioType,
    quote: string = "usdt"
  ) {
    const portfolioIds = await this.getPortfolioIds(id, userId, type);
    return this.portfolioService.getTransactionsPaginated(
      portfolioIds,
      userId,
      pageOptionsDto,
      quote
    );
  }

  async getHistoricalBalance(
    id: string,
    userId: string,
    timeframe: Timeframe,
    type: PortfolioType,
    quote: string = "usdt"
  ) {
    const portfolioIds = await this.getPortfolioIds(id, userId, type);
    return this.portfolioService.getHistoricalBalanceStrict(
      portfolioIds,
      userId,
      timeframe,
      quote
    );
  }

  async getPerformance(
    id: string,
    userId: string,
    type: PortfolioType,
    quote: string = "usdt"
  ) {
    const portfolioIds = await this.getPortfolioIds(id, userId, type);
    return this.processorService.getPerformance(portfolioIds, userId, quote);
  }

  async getAssetPerformance(
    id: string,
    userId: string,
    timeframe: Timeframe,
    type: PortfolioType,
    performanceType: PerformanceType,
    quote: string = "usdt"
  ) {
    const portfolioIds = await this.getPortfolioIds(id, userId, type);
    return this.portfolioService.getAssetPerformanceStrict(
      portfolioIds,
      userId,
      timeframe,
      performanceType,
      quote
    );
  }

  private async getPortfolioIds(
    id: string,
    userId: string,
    type: PortfolioType
  ): Promise<string | string[]> {
    if (type === "group") {
      const portfolios = await this.portfolioGroupService.getById(id, userId);
      return portfolios.map((portfolio) => portfolio.id);
    }

    return id;
  }
}
