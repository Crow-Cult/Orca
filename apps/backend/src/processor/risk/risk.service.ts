import { Injectable } from "@nestjs/common";
import { Fill } from "../fills/fills.types";
import { calculateRisk, RiskMetrics } from "./risk.calculator";

@Injectable()
export class RiskService {
  calculate(fills: Fill[]): RiskMetrics {
    return calculateRisk(fills);
  }
}
