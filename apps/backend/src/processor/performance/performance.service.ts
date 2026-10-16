import { Injectable } from "@nestjs/common";
import { Fill } from "../fills/fills.types";
import { calculatePerformance, PerformanceMetrics } from "./performance.calculator";

@Injectable()
export class PerformanceService {
  calculate(fills: Fill[]): PerformanceMetrics {
    return calculatePerformance(fills);
  }
}
