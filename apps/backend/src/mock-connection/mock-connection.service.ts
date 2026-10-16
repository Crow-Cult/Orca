// mock-connection.service.ts
import { Injectable } from "@nestjs/common";
import {
    Asset,
    ConnectionAbstract,
    Health,
    Transaction,
} from "@/connection/connection.abstract";
import { MOCK_ACCOUNTS } from "./mock-connection.constant";
import { MockMeta } from "./mock-connection.types";

@Injectable()
export class MockConnectionService implements ConnectionAbstract {
    constructor() {}

    private findPortfolioByApiKey(apiKey: string) {
        for (const account of MOCK_ACCOUNTS) {
            const portfolio = account.portfolios.find((p) =>
                (p.meta as MockMeta).api_key === apiKey && !p.disabled
            );
            if (portfolio) {
                return portfolio;
            }
        }
        return null;
    }

    async checkHealth(): Promise<Health> {
        // Simulate occasional health check failures
        const isHealthy = Math.random() > 0.1; // 10% chance of failure
        return isHealthy ? "active" : "inactive";
    }

    async getTransactions(mock: MockMeta): Promise<Transaction[]> {
        // Simulate network delay
        await new Promise((resolve) => setTimeout(resolve, 100));

        const portfolio = this.findPortfolioByApiKey(mock.api_key);
        if (!portfolio) {
            throw new Error("Invalid API key");
        }

        return [...portfolio.transactions].sort((a, b) =>
            new Date(a.time).getTime() - new Date(b.time).getTime()
        );
    }

    async getAssets(mock: MockMeta): Promise<Asset[]> {
        // Simulate network delay
        await new Promise((resolve) => setTimeout(resolve, 100));

        const portfolio = this.findPortfolioByApiKey(mock.api_key);
        if (!portfolio) {
            throw new Error("Invalid API key");
        }

        const balances = new Map<string, number>();

        for (const transaction of portfolio.transactions) {
            const currentBalance = balances.get(transaction.asset) || 0;
            const increases =
                transaction.type === "deposit" || transaction.type === "buy";
            const nextBalance = increases
                ? currentBalance + transaction.amount
                : currentBalance - transaction.amount;
            balances.set(transaction.asset, nextBalance);
        }

        return Array.from(balances.entries())
            .filter(([, balance]) => balance > 0)
            .map(([symbol, balance]) => ({
                symbol: symbol.toLowerCase(),
                balance,
            }));
    }
}
