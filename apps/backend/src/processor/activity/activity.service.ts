import { Injectable } from "@nestjs/common";
import { Fill } from "../fills/fills.types";
import { ActivityMetrics, calculateActivity } from "./activity.calculator";

@Injectable()
export class ActivityService {
  calculate(fills: Fill[]): ActivityMetrics {
    return calculateActivity(fills);
  }
}
