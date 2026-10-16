import {
  ForbiddenException,
  HttpException,
  HttpStatus,
  Injectable,
  NotFoundException,
} from "@nestjs/common";
import { UniqueIdentifier } from "@/connection/connection.abstract";
import { PopulatedPortfolio, Portfolio } from "./portfolio.types";
import { DatabaseService } from "@/database/database.service";
import { sql } from "kysely";
import { Connection } from "@/connection/connection.types";

@Injectable()
export class PortfolioRepository {
  constructor(private readonly db: DatabaseService) {}

  private serialize(portfolio: any): Portfolio {
    return {
      meta: portfolio.meta,
      connection_name: portfolio.connection_name,
      created_at: portfolio.created_at,
      disabled: !!portfolio.disabled,
      id: `${portfolio.id}`,
      last_sync_at: portfolio.last_sync_at,
      title: portfolio.title,
      user_id: `${portfolio.user_id}`,
      color: `${portfolio.color}`,
      status: portfolio.status,
      group_id: portfolio.group_id,
    };
  }

  private serializePopulated(portfolio: any): PopulatedPortfolio {
    return {
      created_at: portfolio.created_at,
      disabled: !!portfolio.disabled,
      id: `${portfolio.id}`,
      last_sync_at: portfolio.last_sync_at,
      title: portfolio.title,
      user_id: `${portfolio.user_id}`,
      color: `${portfolio.color}`,
      status: portfolio.status,
      group_id: portfolio.group_id,
      meta: portfolio.meta,
      connection: portfolio.connection,
      value: portfolio.value,
      asset_count: portfolio.asset_count,
      assets: portfolio.assets,
    };
  }

  private async executePortfolioOperation<T>(
    operation: (query: any) => Promise<any>,
    errorMessage: string
  ): Promise<T> {
    try {
      const result = await operation(this.db.query);
      if (!result) {
        throw new Error(errorMessage);
      }
      return result;
    } catch (error) {
      throw error instanceof HttpException
        ? error
        : new Error(`${errorMessage}: ${(error as Error).message}`);
    }
  }

  async insert(payload: Partial<Portfolio>): Promise<Portfolio> {
    return this.executePortfolioOperation<Portfolio>(
      (query) =>
        query
          .insertInto("portfolio")
          .values(payload as any)
          .returningAll()
          .executeTakeFirst()
          .then((result) => this.serialize(result)),
      "Error creating portfolio"
    );
  }

  async updateById(
    id: UniqueIdentifier,
    payload: Partial<Portfolio>
  ): Promise<Portfolio> {
    return this.executePortfolioOperation<Portfolio>(
      (query) =>
        query
          .updateTable("portfolio")
          .set(payload as any)
          .where("id", "=", `${id}`)
          .where("user_id", "=", payload.user_id)
          .returningAll()
          .executeTakeFirst()
          .then((result) => this.serialize(result)),
      "Error updating portfolio"
    );
  }

  async deleteById(
    id: UniqueIdentifier,
    userId: UniqueIdentifier
  ): Promise<boolean> {
    const result = await this.db.query
      .deleteFrom("portfolio")
      .where("id", "=", `${id}`)
      .where("user_id", "=", `${userId}`)
      .returning("id")
      .executeTakeFirst();

    if (!result) {
      throw new HttpException("Not found", HttpStatus.NOT_FOUND);
    }
    return true;
  }

  async findByUser(userId: UniqueIdentifier): Promise<Portfolio[]> {
    const results = await this.db.query
      .selectFrom("portfolio")
      .selectAll()
      .where("user_id", "=", `${userId}`)
      .execute();

    return results.map(this.serialize);
  }

  async findAll(): Promise<Portfolio[]> {
    const results = await this.db.query
      .selectFrom("portfolio")
      .selectAll()
      .execute();

    return results.map(this.serialize);
  }

  async findByIdAndUser(
    id: UniqueIdentifier,
    userId: UniqueIdentifier
  ): Promise<Portfolio> {
    const result = await this.db.query
      .selectFrom("portfolio")
      .selectAll()
      .where("id", "=", `${id}`)
      .where("user_id", "=", `${userId}`)
      .executeTakeFirst();

    if (!result) {
      throw new Error("Portfolio not found");
    }
    return this.serialize(result);
  }

  async updateStatusById(
    portfolioId: string,
    userId: string,
    status: Portfolio["status"]
  ): Promise<Portfolio> {
    const result = await this.db.query
      .updateTable("portfolio")
      .set({
        status,
        last_sync_at: new Date().toISOString(),
      })
      .where("id", "=", portfolioId)
      .where("user_id", "=", userId)
      .returningAll()
      .executeTakeFirst();

    if (!result) {
      throw new Error("Error updating portfolio status");
    }

    return this.serialize(result);
  }

  async findUnsynced(minutes: number): Promise<Portfolio[]> {
    const thresholdTime = new Date(
      Date.now() - minutes * 60 * 1000
    ).toISOString();

    const results = await this.db.query
      .selectFrom("portfolio")
      .selectAll()
      .where((qb) =>
        qb.or([
          qb("last_sync_at", "is", null),
          qb("last_sync_at", "<", thresholdTime as any),
        ])
      )
      .execute();

    return results.map(this.serialize);
  }

  private getPortfolioBalanceQuery(portfolioIds: string[]) {
    return sql<{
      id: string;
      title: string;
      balance: string;
      percentage: string;
    }>`
      WITH portfolio_balances AS (
          SELECT 
              p.id,
              p.title,
              COALESCE(SUM(pa.amount * price.price), 0) as balance
          FROM portfolio p
          LEFT JOIN portfolio_assets pa ON pa.portfolio_id = p.id
          LEFT JOIN LATERAL (
              SELECT price
              FROM price
              WHERE asset = pa.asset
              ORDER BY time DESC
              LIMIT 1
          ) price ON true
          WHERE p.id = ANY(${portfolioIds})
          GROUP BY p.id, p.title
      ),
      total_balance AS (
          SELECT SUM(balance) as total FROM portfolio_balances
      )
      SELECT 
          pb.id,
          pb.title,
          pb.balance::text,
          (pb.balance / NULLIF(tb.total, 0) * 100)::text as percentage
      FROM portfolio_balances pb
      CROSS JOIN total_balance tb
      ORDER BY pb.balance DESC;
    `;
  }

  async findPortfolioAllocation(
    portfolioIds: string | string[],
    userId: string
  ): Promise<
    Array<{
      portfolio: {
        id: string;
        title: string;
      };
      balance: number;
      percentage: number;
    }>
  > {
    const ids = Array.isArray(portfolioIds) ? portfolioIds : [portfolioIds];
    await this.isOwner(ids, userId);

    const query = this.getPortfolioBalanceQuery(ids);
    const result = await query.execute(this.db.query);

    return result.rows.map((row) => ({
      portfolio: {
        id: String(row.id),
        title: String(row.title || ""),
      },
      balance: Number(row.balance || 0),
      percentage: Number(row.percentage || 0),
    }));
  }

  async findAllocation(portfolioIds: string[], userId: string) {
    return this.findPortfolioAllocation(portfolioIds, userId);
  }

  async findBalance(
    portfolioIds: UniqueIdentifier | UniqueIdentifier[],
    userId: UniqueIdentifier
  ): Promise<number> {
    const ids = Array.isArray(portfolioIds) ? portfolioIds : [portfolioIds];

    await this.isOwner(ids, userId);

    const result = await sql`
        WITH portfolio_balances AS (
            SELECT 
                pa.portfolio_id,
                pa.asset,
                pa.amount,
                p.price
            FROM portfolio_assets pa
            CROSS JOIN LATERAL (
                SELECT price
                FROM price
                WHERE asset = pa.asset
                ORDER BY time DESC
                LIMIT 1
            ) p
            WHERE pa.portfolio_id = ANY(${ids})
        )
        SELECT 
            COALESCE(SUM(amount * price), 0)::text as total_value,
            COUNT(DISTINCT portfolio_id) as found_portfolios
        FROM portfolio_balances;
    `.execute(this.db.query);

    type BalanceResult = { total_value: string; found_portfolios: number };
    const firstRow = result.rows[0] as BalanceResult | undefined;
    return Number(firstRow?.total_value || 0);
  }

  async findBalanceHistory(
    portfolioIds: string | string[],
    userId: string,
    startDate: Date,
    endDate: Date,
    resolution: string
  ) {
    const ids = Array.isArray(portfolioIds) ? portfolioIds : [portfolioIds];
    const interval = resolution;

    await this.isOwner(ids, userId);

    const records = await sql`
      WITH params AS (
          SELECT ${interval}::interval AS step
      ),
      time_buckets AS (
          SELECT DISTINCT time_bucket(p.step, gs) AS bucket_time
          FROM params p
          CROSS JOIN LATERAL generate_series(
              ${startDate}::timestamptz,
              ${endDate}::timestamptz,
              p.step
          ) AS gs
      ),
      first_bucket AS (
          SELECT MIN(bucket_time) AS bucket_time
          FROM time_buckets
      ),
      opening AS (
          SELECT
              t.portfolio_id,
              t.asset,
              SUM(CASE
                  WHEN t.type IN ('buy', 'deposit') THEN t.amount::numeric
                  WHEN t.type IN ('sell', 'withdrawal') THEN -t.amount::numeric
                  ELSE 0
              END) AS amount
          FROM public.transaction t
          WHERE t.portfolio_id = ANY(${ids})
            AND t.time < ${startDate}::timestamptz
          GROUP BY t.portfolio_id, t.asset
      ),
      deltas AS (
          SELECT
              portfolio_id,
              asset,
              bucket_time,
              SUM(signed_amount) AS amount
          FROM (
              SELECT
                  t.portfolio_id,
                  t.asset,
                  time_bucket(p.step, t.time) AS bucket_time,
                  CASE
                      WHEN t.type IN ('buy', 'deposit') THEN t.amount::numeric
                      WHEN t.type IN ('sell', 'withdrawal') THEN -t.amount::numeric
                      ELSE 0
                  END AS signed_amount
              FROM public.transaction t
              CROSS JOIN params p
              WHERE t.portfolio_id = ANY(${ids})
                AND t.time >= ${startDate}::timestamptz
                AND t.time <= ${endDate}::timestamptz
          ) bucketed
          GROUP BY portfolio_id, asset, bucket_time
      ),
      movements AS (
          SELECT portfolio_id, asset, bucket_time, SUM(amount) AS delta
          FROM (
              SELECT
                  o.portfolio_id,
                  o.asset,
                  fb.bucket_time,
                  o.amount
              FROM opening o
              CROSS JOIN first_bucket fb
              UNION ALL
              SELECT portfolio_id, asset, bucket_time, amount
              FROM deltas
          ) combined
          GROUP BY portfolio_id, asset, bucket_time
      ),
      running AS (
          SELECT
              portfolio_id,
              asset,
              bucket_time,
              SUM(delta) OVER (
                  PARTITION BY portfolio_id, asset
                  ORDER BY bucket_time
              ) AS balance
          FROM movements
      ),
      carried AS MATERIALIZED (
          SELECT DISTINCT ON (tb.bucket_time, r.portfolio_id, r.asset)
              tb.bucket_time,
              r.asset,
              r.balance
          FROM time_buckets tb
          INNER JOIN running r ON r.bucket_time <= tb.bucket_time
          ORDER BY tb.bucket_time, r.portfolio_id, r.asset, r.bucket_time DESC
      ),
      aggregated_balances AS (
          SELECT
              bucket_time,
              asset,
              SUM(balance) AS total_balance
          FROM carried
          GROUP BY bucket_time, asset
      ),
      held_assets AS (
          SELECT DISTINCT asset
          FROM aggregated_balances
          WHERE total_balance != 0
      ),
      price_seed AS (
          SELECT
              a.asset,
              fb.bucket_time,
              p.price,
              0 AS priority
          FROM held_assets a
          CROSS JOIN first_bucket fb
          JOIN LATERAL (
              SELECT price
              FROM public.price
              WHERE asset = a.asset
                AND time < ${startDate}::timestamptz
              ORDER BY time DESC
              LIMIT 1
          ) p ON true
      ),
      price_window AS (
          SELECT
              asset,
              bucket_time,
              last(price, tick_time) AS price,
              1 AS priority
          FROM (
              SELECT
                  a.asset,
                  time_bucket(params.step, tick.time) AS bucket_time,
                  tick.price,
                  tick.time AS tick_time
              FROM held_assets a
              CROSS JOIN params
              JOIN LATERAL (
                  SELECT time, price
                  FROM public.price
                  WHERE asset = a.asset
                    AND time >= ${startDate}::timestamptz
                    AND time <= ${endDate}::timestamptz
              ) tick ON true
          ) bucketed
          GROUP BY asset, bucket_time
      ),
      price_points AS MATERIALIZED (
          SELECT DISTINCT ON (asset, bucket_time)
              asset,
              bucket_time,
              price
          FROM (
              SELECT asset, bucket_time, price, priority FROM price_seed
              UNION ALL
              SELECT asset, bucket_time, price, priority FROM price_window
          ) priced
          ORDER BY asset, bucket_time, priority DESC
      ),
      valued_buckets AS (
          SELECT
              ab.bucket_time,
              ab.asset,
              ab.total_balance,
              pp.price AS tick
          FROM aggregated_balances ab
          LEFT JOIN price_points pp
              ON pp.asset = ab.asset
              AND pp.bucket_time = ab.bucket_time
          WHERE ab.total_balance != 0
      ),
      valuations AS (
          SELECT
              bucket_time,
              asset,
              total_balance AS amount,
              price AS price_per_unit,
              (total_balance * price) AS value
          FROM (
              SELECT
                  bucket_time,
                  asset,
                  total_balance,
                  first_value(tick) OVER (
                      PARTITION BY asset, grp
                      ORDER BY bucket_time
                  ) AS price
              FROM (
                  SELECT
                      bucket_time,
                      asset,
                      total_balance,
                      tick,
                      count(tick) OVER (
                          PARTITION BY asset
                          ORDER BY bucket_time
                      ) AS grp
                  FROM valued_buckets
              ) grouped
          ) carried_prices
      )
      SELECT
          v.bucket_time AS time,
          jsonb_agg(
              jsonb_build_object(
                  'asset', v.asset,
                  'amount', v.amount::text,
                  'price_per_unit', v.price_per_unit::text,
                  'value', v.value::text
              )
          ) AS balances,
          SUM(v.value)::text AS total_value
      FROM valuations v
      GROUP BY v.bucket_time
      ORDER BY v.bucket_time;
  `.execute(this.db.query);

    return records.rows;
  }

  async findBestPerformingAsset(
    portfolioId: string | string[],
    userId: string,
    startDate: Date,
    endDate: Date
  ): Promise<{
    asset: {
      symbol: string;
      name: string;
      logo: string;
    };
    start_price: number;
    current_price: number;
    price_change: number;
    percentage_change: number;
    total_value: number;
    pnl: number;
    amount: number;
  }> {
    const ids = Array.isArray(portfolioId) ? portfolioId : [portfolioId];

    await this.isOwner(ids, userId);

    const result = await sql<{
      asset: string;
      name: string;
      logo: string;
      amount: string;
      start_price: string;
      current_price: string;
      price_change: string;
      percentage_change: string;
      total_value: string;
      pnl: string;
    }>`
        WITH portfolio_assets_aggregated AS (
            SELECT 
                pa.asset,
                SUM(pa.amount) as amount
            FROM portfolio_assets pa
            WHERE pa.portfolio_id = ANY(${ids})
            GROUP BY pa.asset
        ),
        asset_prices AS (
            SELECT 
                paa.asset,
                paa.amount,
                a.name,
                a.logo,
                a.alt_names,
                first_price.price as start_price,
                last_price.price as current_price,
                (last_price.price - first_price.price) as price_change,
                ((last_price.price - first_price.price) / NULLIF(first_price.price, 0) * 100) as percentage_change,
                (paa.amount * last_price.price) as total_value,
                (paa.amount * (last_price.price - first_price.price)) as pnl
            FROM portfolio_assets_aggregated paa
            INNER JOIN asset a ON a.symbol = paa.asset
            LEFT JOIN LATERAL (
                SELECT price
                FROM price p
                WHERE p.asset = paa.asset
                AND p.time >= ${startDate}
                ORDER BY p.time ASC
                LIMIT 1
            ) first_price ON true
            LEFT JOIN LATERAL (
                SELECT price
                FROM price p
                WHERE p.asset = paa.asset
                AND p.time <= ${endDate}
                ORDER BY p.time DESC
                LIMIT 1
            ) last_price ON true
            WHERE paa.amount > 0
        )
        SELECT *
        FROM asset_prices
        ORDER BY percentage_change DESC
        LIMIT 1;
    `.execute(this.db.query);

    if (result.rows.length === 0) {
      throw new NotFoundException(
        "No assets found for the specified portfolios"
      );
    }

    const asset = result.rows[0];
    return {
      asset: {
        symbol: asset.asset,
        name: asset.name,
        logo: asset.logo,
      },
      start_price: Number(asset.start_price),
      current_price: Number(asset.current_price),
      price_change: Number(asset.price_change),
      percentage_change: Number(asset.percentage_change),
      total_value: Number(asset.total_value),
      pnl: Number(asset.pnl),
      amount: Number(asset.amount),
    };
  }

  async findWorstPerformingAsset(
    portfolioId: string | string[],
    userId: string,
    startDate: Date,
    endDate: Date
  ): Promise<{
    asset: {
      symbol: string;
      name: string;
      logo: string;
    };
    start_price: number;
    current_price: number;
    price_change: number;
    percentage_change: number;
    total_value: number;
    pnl: number;
    amount: number;
  }> {
    const ids = Array.isArray(portfolioId) ? portfolioId : [portfolioId];

    await this.isOwner(ids, userId);

    const result = await sql<{
      asset: string;
      name: string;
      logo: string;
      amount: string;
      start_price: string;
      current_price: string;
      price_change: string;
      percentage_change: string;
      total_value: string;
      pnl: string;
    }>`
        WITH portfolio_assets_aggregated AS (
            SELECT 
                pa.asset,
                SUM(pa.amount) as amount
            FROM portfolio_assets pa
            WHERE pa.portfolio_id = ANY(${ids})
            GROUP BY pa.asset
        ),
        asset_prices AS (
            SELECT 
                paa.asset,
                paa.amount,
                a.name,
                a.logo,
                a.alt_names,
                first_price.price as start_price,
                last_price.price as current_price,
                (last_price.price - first_price.price) as price_change,
                ((last_price.price - first_price.price) / NULLIF(first_price.price, 0) * 100) as percentage_change,
                (paa.amount * last_price.price) as total_value,
                (paa.amount * (last_price.price - first_price.price)) as pnl
            FROM portfolio_assets_aggregated paa
            INNER JOIN asset a ON a.symbol = paa.asset
            LEFT JOIN LATERAL (
                SELECT price
                FROM price p
                WHERE p.asset = paa.asset
                AND p.time >= ${startDate}
                ORDER BY p.time ASC
                LIMIT 1
            ) first_price ON true
            LEFT JOIN LATERAL (
                SELECT price
                FROM price p
                WHERE p.asset = paa.asset
                AND p.time <= ${endDate}
                ORDER BY p.time DESC
                LIMIT 1
            ) last_price ON true
            WHERE paa.amount > 0
        )
        SELECT *
        FROM asset_prices
        ORDER BY percentage_change ASC
        LIMIT 1;
    `.execute(this.db.query);

    if (result.rows.length === 0) {
      throw new NotFoundException(
        "No assets found for the specified portfolios"
      );
    }

    const asset = result.rows[0];
    return {
      asset: {
        symbol: asset.asset,
        name: asset.name,
        logo: asset.logo,
      },
      start_price: Number(asset.start_price),
      current_price: Number(asset.current_price),
      price_change: Number(asset.price_change),
      percentage_change: Number(asset.percentage_change),
      total_value: Number(asset.total_value),
      pnl: Number(asset.pnl),
      amount: Number(asset.amount),
    };
  }

  async populatePortfolio(
    portfolioInput: Portfolio[] | Portfolio
  ): Promise<PopulatedPortfolio[]> {
    const portfolios: Portfolio[] = Array.isArray(portfolioInput)
      ? portfolioInput
      : [portfolioInput];

    if (portfolios.length === 0) {
      return [];
    }

    const portfolioIds = portfolios.map((p) => p.id);

    const result: PopulatedPortfolio[] = portfolios.map((portfolio) => {
      // eslint-disable-next-line @typescript-eslint/no-unused-vars
      const { connection_name, ...portfolioWithoutConnectionName } = portfolio;
      return {
        ...portfolioWithoutConnectionName,
        connection: null,
        value: 0,
        asset_count: 0,
        assets: [],
      };
    });

    const statsResult = await this.getPortfolioStats(portfolioIds);

    type PortfolioStats = {
      id: string;
      value: number;
      asset_count: number;
      assets: string[];
    };

    const statsByPortfolioId = statsResult.reduce(
      (acc, row) => {
        acc[row.id] = row;
        return acc;
      },
      {} as Record<string, PortfolioStats>
    );

    result.forEach((portfolio) => {
      const stats = statsByPortfolioId[portfolio.id];
      if (stats) {
        portfolio.value = stats.value;
        portfolio.asset_count = stats.asset_count;
        portfolio.assets = stats.assets;
      }
    });

    const connectionNames = portfolios
      .map((p) => p.connection_name)
      .filter(Boolean);
    if (connectionNames.length > 0) {
      const connections = await this.getConnectionsByNames(connectionNames);

      result.forEach((portfolio, index) => {
        const connectionName = portfolios[index].connection_name;
        if (connectionName) {
          portfolio.connection = connections[connectionName] || null;
        }
      });
    }

    return result.map(this.serializePopulated);
  }

  private async getPortfolioStats(portfolioIds: string[]): Promise<
    Array<{
      id: string;
      value: number;
      asset_count: number;
      assets: string[];
    }>
  > {
    // Add type parameter to sql template literal
    const statsResult = await sql<{
      id: string | number;
      value: string | number | null;
      asset_count: string | number | null;
      assets: string[] | null;
    }>`
      WITH portfolio_values AS (
        SELECT 
          pa.portfolio_id,
          pa.asset,
          SUM(pa.amount * p.price) as total_value
        FROM portfolio_assets pa
        LEFT JOIN LATERAL (
          SELECT price
          FROM price
          WHERE asset = pa.asset
          ORDER BY time DESC
          LIMIT 1
        ) p ON true
        WHERE pa.portfolio_id = ANY(${portfolioIds})
        GROUP BY pa.portfolio_id, pa.asset
      ),
      portfolio_stats AS (
        SELECT 
          p.id,
          COALESCE(SUM(pv.total_value), 0) as value,
          COUNT(DISTINCT pv.asset) as asset_count,
          array_agg(DISTINCT pv.asset) as assets
        FROM portfolio p
        LEFT JOIN portfolio_values pv ON p.id = pv.portfolio_id
        WHERE p.id = ANY(${portfolioIds})
        GROUP BY p.id
      )
      SELECT * FROM portfolio_stats
    `.execute(this.db.query);

    // Transform the raw SQL results to the expected type with proper null handling
    return statsResult.rows.map((row) => ({
      id: String(row.id),
      value: Number(row.value || 0),
      asset_count: Number(row.asset_count || 0),
      assets: Array.isArray(row.assets) ? row.assets : [],
    }));
  }

  private async getConnectionsByNames(
    connectionNames: string[]
  ): Promise<
    Record<string, Pick<Connection, "logo" | "name" | "title" | "type">>
  > {
    const connectionsResult = await this.db.query
      .selectFrom("connection")
      .select(["name", "logo", "title", "type"])
      .where("name", "in", connectionNames)
      .execute();

    return connectionsResult.reduce(
      (acc, conn) => {
        if (conn.name) {
          acc[conn.name] = {
            name: conn.name,
            logo: conn.logo || null,
            title: conn.title || null,
            type: conn.type || null,
          };
        }
        return acc;
      },
      {} as Record<string, Pick<Connection, "logo" | "name" | "title" | "type">>
    );
  }

  private getResolutionInterval(resolution: string): string {
    const intervals: Record<string, string> = {
      hourly: "1 hour",
      daily: "1 day",
      weekly: "1 week",
      monthly: "1 month",
    };
    return intervals[resolution] || "1 day";
  }

  async isOwner(
    portfolioId: UniqueIdentifier | UniqueIdentifier[],
    userId: UniqueIdentifier
  ): Promise<boolean> {
    const ids = Array.isArray(portfolioId) ? portfolioId : [portfolioId];

    const portfolios = await this.db.query
      .selectFrom("portfolio")
      .select(["id", "user_id"])
      .where(
        "id",
        "in",
        ids.map((id) => `${id}`)
      )
      .execute();

    if (portfolios.length !== ids.length) {
      throw new NotFoundException("Portfolio not found");
    }

    const hasUnauthorizedAccess = portfolios.some(
      (portfolio) => portfolio.user_id !== `${userId}`
    );

    if (hasUnauthorizedAccess) {
      throw new ForbiddenException("Not authorized to access this portfolio");
    }

    return true;
  }
}
