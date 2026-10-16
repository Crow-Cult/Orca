import { Injectable } from "@nestjs/common";
import { Fill } from "../fills/fills.types";
import {
  calculateRMultiple,
  RMultipleMetrics,
} from "./r-multiple.calculator";

@Injectable()
export class RMultipleService {
  calculate(fills: Fill[], avgLoss: number | null): RMultipleMetrics {
    return calculateRMultiple(fills, avgLoss);
  }
}
