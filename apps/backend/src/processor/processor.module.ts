import { Module } from "@nestjs/common";
import { PriceModule } from "@/price/price.module";
import { TransactionModule } from "@/transaction/transaction.module";
import { ActivityModule } from "./activity/activity.module";
import { FillsModule } from "./fills/fills.module";
import { PerformanceModule } from "./performance/performance.module";
import { ProcessorService } from "./processor.service";
import { RMultipleModule } from "./r-multiple/r-multiple.module";
import { RiskModule } from "./risk/risk.module";

@Module({
  imports: [
    TransactionModule,
    PriceModule,
    FillsModule,
    PerformanceModule,
    RiskModule,
    RMultipleModule,
    ActivityModule,
  ],
  providers: [ProcessorService],
  exports: [ProcessorService],
})
export class ProcessorModule {}
