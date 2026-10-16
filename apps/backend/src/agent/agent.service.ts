import { HttpService } from "@nestjs/axios";
import { Injectable, Logger } from "@nestjs/common";
import { randomUUID } from "crypto";
import { firstValueFrom } from "rxjs";

export interface ChatResponse {
  question: string;
  answer: string;
  status: string;
}

interface AgentEvent {
  content?: {
    parts?: Array<{ text?: string }>;
  };
}

@Injectable()
export class AgentService {
  private readonly logger = new Logger(AgentService.name);
  private readonly stellaUrl = process.env.STELLA_URL || "http://127.0.0.1:8000";

  private inFlight = false;

  constructor(private readonly httpService: HttpService) {}

  async ask(
    question: string,
    token: string,
    portfolioId: string
  ): Promise<ChatResponse> {
    if (this.inFlight) {
      return {
        question,
        answer:
          "Stella is still waiting on the previous message. Wait for that reply, then try again.",
        status: "error",
      };
    }

    this.inFlight = true;
    try {
      this.logger.log(
        `Asking Stella: ${question} for portfolio: ${portfolioId}`
      );
      const answer = await this.askStella(question, token, portfolioId);
      return {
        question,
        answer: answer || "No response from agent",
        status: answer ? "success" : "error",
      };
    } catch (error) {
      this.logger.error(`Error calling Stella: ${error.message}`);
      const busy =
        error.code === "ECONNABORTED" ||
        error.response?.status === 500 ||
        error.response?.status === 503;
      return {
        question,
        answer: busy
          ? "Gemini is busy right now, so this reply did not come back. Please try again in a moment."
          : "Failed to get response from agent. Please try again.",
        status: "error",
      };
    } finally {
      this.inFlight = false;
    }
  }

  private async askStella(
    question: string,
    token: string,
    portfolioId: string
  ): Promise<string> {
    const userId = "app";
    const sessionId = randomUUID();

    await firstValueFrom(
      this.httpService.post(
        `${this.stellaUrl}/apps/stella/users/${userId}/sessions/${sessionId}`,
        { token, portfolio_id: portfolioId },
        { timeout: 10000 }
      )
    );

    const response = await firstValueFrom(
      this.httpService.post<AgentEvent[]>(
        `${this.stellaUrl}/run`,
        {
          app_name: "stella",
          user_id: userId,
          session_id: sessionId,
          new_message: {
            role: "user",
            parts: [
              {
                text: `portfolio_id: ${portfolioId}\n${question}`,
              },
            ],
          },
        },
        { timeout: 25000 }
      )
    );

    const texts = (response.data ?? []).flatMap((event) =>
      (event.content?.parts ?? [])
        .map((part) => part.text)
        .filter((text): text is string => Boolean(text))
    );

    return texts.at(-1) ?? "";
  }

  async handleWebhook(payload: any): Promise<void> {
    this.logger.log("Webhook received:", payload);
  }
}
