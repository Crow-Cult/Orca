import { Injectable } from "@nestjs/common";
import { buildFills } from "./fills.calculator";
import { Fill, FillInput } from "./fills.types";

@Injectable()
export class FillsService {
  build(transactions: FillInput[]): Fill[] {
    return buildFills(transactions);
  }
}
