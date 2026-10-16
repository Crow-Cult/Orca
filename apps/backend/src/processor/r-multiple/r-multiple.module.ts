import { Module } from "@nestjs/common";
import { RMultipleService } from "./r-multiple.service";

@Module({
  providers: [RMultipleService],
  exports: [RMultipleService],
})
export class RMultipleModule {}
