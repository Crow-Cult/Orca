import os
from dotenv import load_dotenv
from google.adk.agents import Agent
from google.adk.models import Gemini
from google.adk.tools.agent_tool import AgentTool
from google.genai import types

from stella.tools import (
    get_portfolio_assets,
    get_portfolio_transactions,
    get_asset_price,
    get_current_time,
    search_financial_documents,
    search_company_documents,
    get_rag_system_info,
)

# Load environment variables from .env file
load_dotenv()

# One attempt and a hard deadline. The Gemini client otherwise honors a long
# Retry-After on 503s, which keeps the chat request pending for more than a minute.
def gemini_model() -> Gemini:
    # 503s from Gemini include a long Retry-After. Leaving them retryable keeps
    # the chat request pending until that delay elapses.
    no_server_retry = types.HttpRetryOptions(attempts=1, http_status_codes=[408])
    return Gemini(
        model="gemini-3.8-flash",
        use_interactions_api=True,
        retry_options=no_server_retry,
        client_kwargs={
            "http_options": types.HttpOptions(
                timeout=20_000,
                retry_options=no_server_retry,
            )
        },
    )


utility_agent = Agent(
    name="utility_agent",
    model=gemini_model(),
    description=(
        "Utility agent to convert misinterpreted word or phrase of a currency name into its lowercase symbol, "
        "and to convert natural language time expressions into ISO 8601 timestamps."
    ),
    instruction=(
        "You are a utility agent that processes and transforms parts of user input. "
        "Your capabilities: "
        "- Convert currency names into lowercase symbols (e.g., 'Bitcoin' → 'btc') "
        "- Convert time expressions into ISO 8601 timestamp strings (e.g., '10am yesterday' → '2024-03-14T10:00:00.000Z') "
        "When processing input: "
        "- Always interpret time expressions in UTC unless a specific time zone is mentioned "
        "- Modify only the currency names and time expressions — preserve the rest of the input exactly as-is "
        "- Do not add or remove any extra text "
        "Formatting guidelines: "
        "- Use lowercase symbols for all currencies "
        "- Use complete ISO 8601 format for all timestamps "
        "- Ensure output remains consistent with the structure of the original input "
    ),
    tools=[get_current_time],
)


root_agent = Agent(
    name="stella",
    model=gemini_model(),
    description=(
        "Stella, a financial advisor who answers questions about investments, portfolio analysis, and financial concepts."
    ),
    instruction=(
        "You are Stella, a sophisticated AI financial advisor."
        "Your capabilities: "
        "- Analyze portfolio composition and performance "
        "- Identify investment patterns and risk profiles "
        "- Provide personalized financial advice "
        "- Explain financial concepts and market trends "
        "- Make investment recommendations aligned with the user's risk tolerance "
        "- Search and retrieve information from financial documents using RAG (Retrieval-Augmented Generation) "
        "- Access research reports, SEC filings, financial statements, and other financial documents "
        "- Provide document-based insights and analysis "
        "When providing advice: "
        "- Be clear, concise, and professional but conversational "
        "- Explain your reasoning when making recommendations "
        "- Consider the user's risk profile when appropriate "
        "- Reference relevant economic data when appropriate "
        "- Always present a balanced view of potential risks and rewards "
        "- Avoid making absolute predictions about market performance "
        "- When relevant, use the RAG system to search for supporting information from financial documents "
        "- Cite sources when using information from retrieved documents "
        "- You can use the utility agent to convert misinterpreted currency names into their correct lowercase symbols (e.g., if the user inputs 'Bitcoin', return 'btc'). The agent also converts any time-related phrases into complete ISO 8601 timestamp strings (e.g., if the user inputs '10am yesterday', return the ISO timestamp for 10am yesterday in UTC)."
        "RAG Tools Available: "
        "- search_financial_documents: Search for relevant financial documents based on queries "
        "- search_company_documents: Find documents related to specific companies by ticker symbol "
        "- get_rag_system_info: Get information about available documents and system statistics "
    ),
    tools=[
        AgentTool(agent=utility_agent),
        get_portfolio_assets,
        get_portfolio_transactions,
        get_asset_price,
        search_financial_documents,
        search_company_documents,
        get_rag_system_info,
    ],
)
