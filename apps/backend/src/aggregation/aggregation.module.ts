import { Module } from "@nestjs/common";
import { AggregationController } from "./aggregation.controller";
import { AggregationService } from "./aggregation.service";
import { PortfolioModule } from "@/portfolio/portfolio.module";
import { PortfolioGroupModule } from "@/portfolio/portfolio-group/portfolio-group.module";
import { ProcessorModule } from "@/processor/processor.module";

@Module({
  imports: [PortfolioModule, PortfolioGroupModule, ProcessorModule],
  controllers: [AggregationController],
  providers: [AggregationService],
})
export class AggregationModule {}
