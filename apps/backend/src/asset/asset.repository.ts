import { Injectable } from "@nestjs/common";
import { Asset } from "./asset.types";
import { DatabaseService } from "@/database/database.service";
import { sql } from "kysely";

@Injectable()
export class AssetRepository {
  constructor(private readonly db: DatabaseService) {}

  private serialize(asset: any): Asset {
    return {
      alt_names: asset.alt_names,
      logo: asset.logo,
      name: asset.name,
      symbol: asset.symbol.toLowerCase(),
    };
  }

  async findAll(): Promise<Asset[]> {
    const assets = await this.db.query
      .selectFrom("asset")
      .selectAll()
      .execute();

    return assets.map(this.serialize);
  }

  async findAssetPriceHistory(
    assetSymbol: string,
    startDate: Date,
    endDate: Date,
    resolution: string
  ) {
    const interval = resolution;

    const result = await sql`
      WITH 
      -- Generate a series of timestamps
      time_series AS (
        SELECT generate_series(
          ${startDate}::timestamptz,
          ${endDate}::timestamptz,
          ${interval}::interval
        ) AS ts
      ),
      -- Bucket the times and remove duplicate bucket entries
      time_buckets AS (
        SELECT DISTINCT time_bucket(${interval}::interval, ts) AS bucket_time
        FROM time_series
      ),
      -- Build the price history by getting the last known price at or before each bucket time
      price_history AS (
        SELECT 
          tb.bucket_time AS time,
          COALESCE(
            p.price, 
            LAG(p.price) OVER (ORDER BY tb.bucket_time)
          ) AS price
        FROM time_buckets tb
        LEFT JOIN LATERAL (
          SELECT price
          FROM price
          WHERE asset = ${assetSymbol}
            AND time <= tb.bucket_time
          ORDER BY time DESC
          LIMIT 1
        ) p ON true
      )
      SELECT 
        time, 
        price
      FROM price_history
      ORDER BY time;
    `.execute(this.db.query);

    if (!result.rows.length) {
      throw new Error("No data found for the given asset and date range.");
    }

    // Map the rows to an array of objects containing only time and price.
    const priceHistory = result.rows.map((row: any) => ({
      time: row.time,
      price: Number(row.price),
    }));

    return priceHistory;
  }

  async findAssetPrice(assetSymbol: string, at?: Date) {
    if (!at) {
      const result = await sql<{ price: number; time: Date }>`
        SELECT price, time
        FROM price
        WHERE asset = ${assetSymbol}
        ORDER BY time DESC
        LIMIT 1
      `.execute(this.db.query);

      const row = result.rows[0];
      return row
        ? { price: Number(row.price), time: row.time }
        : null;
    }

    const [before, after] = await Promise.all([
      sql<{ price: number; time: Date }>`
        SELECT price, time
        FROM price
        WHERE asset = ${assetSymbol}
          AND time <= ${at}::timestamptz
        ORDER BY time DESC
        LIMIT 1
      `.execute(this.db.query),
      sql<{ price: number; time: Date }>`
        SELECT price, time
        FROM price
        WHERE asset = ${assetSymbol}
          AND time >= ${at}::timestamptz
        ORDER BY time ASC
        LIMIT 1
      `.execute(this.db.query),
    ]);

    const earlier = before.rows[0];
    const later = after.rows[0];
    if (!earlier && !later) return null;

    const chosen = (() => {
      if (!earlier) return later;
      if (!later) return earlier;
      const target = at.getTime();
      const earlierDistance = Math.abs(new Date(earlier.time).getTime() - target);
      const laterDistance = Math.abs(new Date(later.time).getTime() - target);
      return earlierDistance <= laterDistance ? earlier : later;
    })();

    return {
      price: Number(chosen.price),
      time: chosen.time,
    };
  }
}
