import { forwardRef, Module } from "@nestjs/common";
import { PortfolioSyncService } from "./portfolio-sync.service";
import { ConnectionModule } from "@/connection/connection.module";
import { BullModule } from "@nestjs/bullmq";
import { PortfolioSyncProcessor } from "./portfolio-sync.processor";
import { BullBoardModule } from "@bull-board/nestjs";
import { BullMQAdapter } from "@bull-board/api/bullMQAdapter";
import { TransactionModule } from "@/transaction/transaction.module";
import { PortfolioModule } from "@/portfolio/portfolio.module";
import { AssetModule } from "@/asset/asset.module";
import { DatabaseModule } from "@/database/database.module";
import { PriceModule } from "@/price/price.module";
import { BackfillModule } from "@/price/backfill/backfill.module";
import { PortfolioAssetModule } from "../portfolio-asset/portfolio-asset.module";

@Module({
  imports: [
    BullModule.registerQueue({
      name: "portfolio-sync",
      defaultJobOptions: {
        removeOnComplete: true,
        removeOnFail: 100,
        attempts: 3,
        backoff: 5000,
      },
    }),
    BullBoardModule.forFeature({
      name: "portfolio-sync",
      adapter: BullMQAdapter,
    }),
    DatabaseModule,
    ConnectionModule,
    TransactionModule,
    AssetModule,
    forwardRef(() => PortfolioModule),
    PriceModule,
    BackfillModule,
    PortfolioAssetModule,
  ],
  providers: [
    PortfolioSyncService,
    PortfolioSyncProcessor,
  ],
  exports: [PortfolioSyncService],
})
export class PortfolioSyncModule {}
