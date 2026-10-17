# Hyperliquid core concepts — reference for Scorpius

Reviewed: **2026-10-17**. Source: [official Hyperliquid documentation](https://hyperliquid.gitbook.io/hyperliquid-docs). Discovery index: [official documentation index](https://hyperliquid.gitbook.io/hyperliquid-docs/llms.txt).

This is a curated, paraphrased engineering reference, not a full documentation mirror, protocol specification, or claim about Scorpius's implementation. It covers exchange architecture, spot execution, accounts, APIs, perpetual risk and selected ecosystem extensions. Exact parameters and deployment status must be rechecked before implementation. Documentation pages can describe different generations of behavior; known tensions are recorded below.

**Reading convention:** “Hyperliquid” describes the linked documentation. “Scorpius implication” is our proposed interpretation, not a Hyperliquid requirement or an approved implementation decision. Scorpius's agreed sequence remains **spot MVP → perpetuals**; consult the [MVP plan](../MVP_PLAN.md), [architecture](../ARCHITECTURE.md), and [repository assessment](../CURRENT_STATE.md).

## Contents

1. [Architecture and finality](#1-architecture-and-finality)
2. [Spot markets and execution](#2-spot-markets-and-execution)
3. [Accounts, APIs and streaming](#3-accounts-apis-and-streaming)
4. [Perpetuals and risk](#4-perpetuals-and-risk)
5. [Liquidity and ecosystem extensions](#5-liquidity-and-ecosystem-extensions)
6. [Mapping to Scorpius](#6-mapping-to-scorpius)
7. [Source caveats and maintenance](#7-source-caveats-and-maintenance)

## 1. Architecture and finality

### 1.1 HyperCore, HyperEVM and HyperBFT

Hyperliquid is an L1 blockchain. HyperCore contains native spot/perpetual trading state; HyperEVM provides general-purpose EVM execution. HyperBFT establishes transaction ordering and committed state. These are parts of a shared blockchain architecture, not evidence that Hyperliquid runs the same microservice design proposed for Scorpius. Sources: [About Hyperliquid](https://hyperliquid.gitbook.io/hyperliquid-docs), [HyperCore overview](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/overview).

HyperEVM shares consensus with HyperCore and is intended to let applications use native trading primitives. Integration capabilities and rollout status require the developer documentation for the relevant network; the overview mixes examples with rollout notes. Source: [HyperEVM](https://hyperliquid.gitbook.io/hyperliquid-docs/hyperevm).

**Scorpius implication:** reproduce useful trading behavior through explicit service contracts. On-chain finality, public verifiability and consensus are separate architectural commitments; a persisted database acknowledgement is not blockchain finality. Do not adopt Hyperliquid's published performance numbers as Scorpius benchmarks without matching hardware, workloads and measurement boundaries.

### 1.2 Order books and clearinghouses

Hyperliquid maintains asset order books using price-time priority. Perpetual matching consults the clearinghouse, including margin validation when an order is opened and again for a resting order at execution. Within each consensus batch, action classes are ordered before proposal order is applied within each class. Source: [HyperCore order book](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/order-book).

The perpetual clearinghouse manages balances, positions and margin. Its spot counterpart manages token balances and holds. Cross and isolated margin describe different ways of allocating collateral. Source: [Clearinghouse](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/clearinghouse).

**Scorpius implication:** matching owns execution sequence; ledger owns balances and reservations; later risk/clearing owns positions and margin. Splitting these across processes introduces partial failures that shared on-chain execution does not resolve for us. Durable workflows and reconciliation remain necessary. Choose and document our own cancel/order ordering rules rather than assuming network arrival order is sufficient.

## 2. Spot markets and execution

### 2.1 Assets, pairs and precision

Spot metadata distinguishes tokens from trading pairs and supplies identifiers and size precision. Display names are not a substitute for canonical asset identity. Source: [Spot information API](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/info-endpoint/spot).

Hyperliquid applies both significant-figure and decimal-place restrictions to prices, with exceptions for integer prices; size precision comes from asset metadata. Spot and perpetual price precision use different bounds. This is more specific than assuming one universal price tick. Source: [Tick and lot size](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/tick-and-lot-size).

**Scorpius implication:** define server-owned market IDs, base/quote assets, amount units, tick/lot rules, minimum notional and rounding. Use checked integer/fixed-point calculations. Price precision, order quantity precision and custody token precision may differ. Validate before reserving funds; never infer trusted market configuration from user-supplied strings alone.

### 2.2 Execution options

| Concept | Meaning in the documented trading model |
| --- | --- |
| Limit | Execute at the limit price or better |
| Market | Seek immediate execution against available liquidity |
| GTC | Allow eligible unfilled quantity to remain on the book |
| IOC | Execute immediately where possible; cancel unfilled remainder |
| ALO / post-only | Cancel an order that would immediately take liquidity |
| Reduce-only | Restrict an order to reducing a position |
| Trigger orders | Activate an order when a specified price condition is met |
| TWAP | Split an intended trade into timed child orders; completion is not guaranteed |

Hyperliquid also documents scale, chase and trailing-stop behavior. Some features have client-side execution dependencies; for example, its documented chase order runs in the originating browser tab. Sources: [Order types](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/order-types), [Exchange endpoint](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/exchange-endpoint).

**Scorpius implication:** specify semantics independently of the UI label. Prioritize limit/GTC, cancellation and bounded immediate execution. If immediate execution is implemented as a price-capped IOC, the remainder must never rest. Reject unsupported options explicitly. Keep advanced scheduling and perpetual reduce-only outside initial spot acceptance.

### 2.3 Self-trade prevention

When the same address would trade against itself, Hyperliquid cancels the resting order. That cancellation creates neither a fill nor a trading fee and does not appear as a trade. Source: [Self-trade prevention](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/self-trade-prevention).

**Scorpius implication:** choose the ownership scope—account, master account, or account group—and test it. Cancellation must release the correct remaining reservation, and the incoming order may continue against other eligible liquidity according to our chosen policy. Do not count these cancellations as trading volume.

### 2.4 Fees and liquidity roles

Maker and taker describe whether an execution provides or consumes resting liquidity. Hyperliquid maintains distinct spot/perpetual fee schedules, volume-based tiers, and rebate/discount mechanisms. Fee tier aggregation and treatment of subaccounts differ from vault treatment. Source: [Fees](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/fees).

**Scorpius implication:** start with a documented fee schedule. Record the fee asset, rate, rounding and actual charged amount on each fill; settle fees atomically with trading transfers. Reserve sufficient assets for worst-case fees. Keep configuration versioned so historical settlement can be explained without today's fee settings. Copying current fee rates is not necessary to copy the accounting concept.

## 3. Accounts, APIs and streaming

### 3.1 Account versus signer

Hyperliquid lets an account authorize API/agent wallets to sign actions. The signing identity may therefore differ from the account whose balances are queried. Nonces are tracked per signer; concurrent processes using the same signer must coordinate them. Removing an API wallet may eventually prune its nonce state, so the docs advise against reusing its address. Source: [Nonces and API wallets](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/nonces-and-api-wallets).

**Scorpius implication:** separate user identity, trading account, API credential and authorization scope. Cryptographic replay prevention and application idempotency solve different problems: a valid fresh request may still duplicate a user's intended order. Maintain durable account-scoped request keys, payload checks and original outcomes in addition to any nonce scheme. Restrict trading credentials separately from funding/admin privileges.

### 3.2 Account abstraction modes

The current documentation distinguishes unified accounts, portfolio margin and standard/manual accounts. Unified accounts share a balance for an asset across eligible spot and cross-margin use; standard mode separates spot/perpetual and DEX balances. Portfolio margin considers multiple eligible collateral assets. Consequently, the right balance query depends on the account mode. Source: [Account abstraction modes](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/account-abstraction-modes).

**Scorpius implication:** keep the first spot account model simple and explicit. Before adding perpetuals, decide whether collateral is transferred to a separate wallet or shared. Avoid both double-counting collateral and promising unified balances before the risk model supports them.

### 3.3 Commands, queries and outcomes

Hyperliquid's exchange API covers trading actions, including orders, cancellation, modification and scheduled cancellation. It supports client order identifiers and returns action-level outcomes such as resting, filled or rejected; an HTTP success response alone does not prove that every order succeeded. Source: [Exchange endpoint](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/exchange-endpoint).

**Scorpius implication:** expose distinct command and query contracts, stable public order IDs and explicit per-command outcomes. Preserve identifiers through retries, fills, cancellation and history. Resolve ambiguous timeouts through durable status lookup. A future cancel-all timeout mechanism can help automated traders limit stale orders, but its lifecycle and failure behavior need tests.

### 3.4 Market and account streams

Documented WebSocket feeds include book data, trades, candles, order updates, fills and account-related events. Certain time-series subscription acknowledgements include historical snapshots marked as such. Source: [WebSocket subscriptions](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/websocket/subscriptions).

The heartbeat protocol provides ping/pong messages to keep quiet connections alive; the documented server timeout is 60 seconds without a server message. Source: [Timeouts and heartbeats](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/websocket/timeouts-and-heartbeats).

**Scorpius implication:** distinguish snapshots from subsequent updates and deduplicate repeated fills. Define sequence numbers, snapshot checkpoints, reconnect reconciliation and stale-data indicators for our protocol. These are proposed Scorpius guarantees, not a claim that every Hyperliquid feed uses resumable deltas. Our account streams should enforce the privacy model chosen for Scorpius; address-based public blockchain queries do not establish authorization rules for our application.

### 3.5 Rate limits and backpressure

Hyperliquid applies weighted request limits, WebSocket resource limits and address-level action limits. Cancellation receives additional allowance so an account hitting action limits can still reduce outstanding orders. Source: [Rate limits and user limits](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/rate-limits-and-user-limits).

**Scorpius implication:** budget expensive reads, order traffic, connections and subscriptions separately. Preserve capacity for cancellation and recovery. Publish retry behavior and load-shed predictably. Treat API quotas as product controls, distinct from matching-engine throughput.

### 3.6 External funding

The current USDC page describes native USDC on Hyperliquid, points to Circle CCTP transfers and still discusses a legacy Arbitrum bridge. A description that assumes all funding exclusively uses the old bridge would be incomplete. Source: [USDC](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/usdc).

**Scorpius implication:** keep test balance credits separate from real deposits. A real funding adapter needs verified transfer identity, finality policy, duplicate-credit protection, withdrawal state and custody reconciliation. Select the actual provider/chain design before deriving operational rules from any Hyperliquid example.

## 4. Perpetuals and risk

### 4.1 Positions and margin

A perpetual position creates exposure requiring collateral. Initial margin governs opening exposure; maintenance requirements govern when liquidation becomes necessary. Cross margin shares collateral within the relevant account scope; isolated margin confines a position to its allocated collateral. Account abstraction affects the exact cross-margin scope. Source: [Margining](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/margining).

**Scorpius implication:** adding leverage requires positions, realized/unrealized PnL, collateral reservations, margin limits, withdrawal checks and deterministic risk calculations. Test risk at order admission and execution as prices and positions change. An orderbook plus a leverage input does not constitute a perpetual exchange.

### 4.2 Oracle, mark and execution prices

| Price | Purpose |
| --- | --- |
| Execution price | Actual fill price, used for trade accounting |
| Book midpoint | Midpoint of best bid/ask; a market observation |
| Oracle price | Reference estimate for the underlying asset, including funding inputs |
| Mark price | Risk valuation used for margin, liquidation, unrealized PnL and relevant triggers |

Hyperliquid validators submit oracle observations, with aggregation designed to reduce dependence on an individual source. Asset-specific source selection can differ. Source: [Oracle](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/oracle).

Its mark calculation combines external and local market information, including smoothed inputs, rather than simply taking the last trade. Source: [Robust price indices](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/robust-price-indices).

**Scorpius implication:** store each price with source, timestamp, version and intended use. Specify stale-source, outlier, missing-feed and market-halt behavior. Never trigger liquidation from an arbitrary last-trade price without a validated risk design.

### 4.3 Funding

Funding transfers value between long and short holders to help align perpetual and underlying prices. Hyperliquid describes hourly payments and a calculation expressed on an eight-hour basis, with adjustments for premium and interest. Positive funding generally transfers from longs to shorts; negative funding reverses that direction. Funding payment notional uses the oracle price, not the mark price. Source: [Funding](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/funding).

**Scorpius implication:** model rate basis, interval boundaries, position snapshots, rounding and payment direction explicitly. Make interval settlement idempotent and replayable. Separate funding transfers from exchange trading fees. Recheck market-specific formulas, caps and deployer settings instead of treating this summary as executable mathematics.

### 4.4 Liquidation and backstop

Hyperliquid documents liquidation when equity falls below maintenance requirements, initially attempting to close exposure through the order book. It also describes partial-liquidation rules and a backstop mechanism for sufficiently undercollateralized positions. Liquidation relies on mark prices; estimated liquidation prices can change with funding and other positions. Source: [Liquidations](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/liquidations).

**Scorpius implication:** define who submits liquidation orders, how execution competes with user orders, how collateral is allocated, and what happens with insufficient book liquidity. Stress-test price gaps, oracle failure, cancel races, exhausted backstop capacity and concurrent liquidations. A displayed liquidation estimate is not a guaranteed execution price.

### 4.5 Auto-deleveraging

Hyperliquid describes ADL as a last-resort solvency mechanism: when an account or isolated position becomes negative, selected opposing positions are closed according to a ranking rule. Its documented invariant excludes users without open positions from sharing platform losses. Source: [Auto-deleveraging](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/auto-deleveraging).

**Scorpius implication:** write a complete loss-allocation policy before enabling real leveraged exposure. Normal liquidation, backstop handling and ADL are different stages. Their solvency properties require proof and stress tests; citing another exchange's invariant does not establish ours.

## 5. Liquidity and ecosystem extensions

### 5.1 HLP

HLP is a protocol vault participating in market making and liquidation, among other documented activities. Depositors share strategy PnL. Source: [Protocol vaults](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/vaults/protocol-vaults).

**Scorpius implication:** liquidity provision is a separate requirement from matching correctness. Begin with transparent test liquidity and later explicit provider arrangements. Vault products introduce strategy risk, allocation and withdrawal requirements and are outside the initial spot MVP.

### 5.2 HIP-1, HIP-2 and HIP-3

| Extension | Core idea | Scorpius relevance |
| --- | --- | --- |
| HIP-1 | Native fungible token representation and spot trading; distinguishes token units from tradable size precision | Learn asset identity and precision design; token issuance is not needed for the MVP |
| HIP-2 | Protocol-operated liquidity strategy participating in a native spot order book | Study liquidity bootstrapping later; a simulator is not equivalent to protocol liquidity |
| HIP-3 | Builder-deployed perpetual markets using HyperCore infrastructure, with deployer responsibilities for market definition and operation | Long-term market governance reference; defer until the core perpetual risk system exists |

Sources: [HIP-1](https://hyperliquid.gitbook.io/hyperliquid-docs/hyperliquid-improvement-proposals-hips/hip-1-native-token-standard), [HIP-2](https://hyperliquid.gitbook.io/hyperliquid-docs/hyperliquid-improvement-proposals-hips/hip-2-hyperliquidity), [HIP-3](https://hyperliquid.gitbook.io/hyperliquid-docs/hyperliquid-improvement-proposals-hips/hip-3-builder-deployed-perpetuals).

Other ecosystem subjects—outcome markets, staking, referrals, builder economics and detailed validator operations—are outside this core exchange reference. Use the official index to expand coverage when a concrete Scorpius requirement needs them.

## 6. Mapping to Scorpius

The following is **our proposed engineering mapping**, not an assertion about Hyperliquid internals. It adds reference context without changing the approved spot-first sequence or marking any backlog work complete.

| Concept to apply | Scorpius owner/boundary | Priority | Evidence to require |
| --- | --- | --- | --- |
| Canonical market identity and precision | Market configuration + gateway | Spot M0–M1 | Reject wrong units, invalid sizes and unknown markets |
| Deterministic isolated books | Matching | Spot M1 | Cross-market isolation; price-time priority survives replay |
| Holds and correct settlement | Ledger + order workflow | Spot M1 | Reservations reconcile through fills, retries and cancellations |
| Stable command outcomes | Gateway + durable workflow | Spot M1 | Same request returns same outcome after restart |
| Self-trade rules and fees | Matching + ledger | Spot M2 | No self-fill/fee; deterministic fee accounting |
| Identity and signer separation | Identity + gateway | Spot M1–M2 | Account ownership and credential scopes enforced |
| Queries and live streams | Projections + market data + frontend | Spot M2 | Reconnect restores correct state without duplicate fills |
| Capacity and cancel allowance | Gateway + operations | Spot M3 | Overload still permits defined risk-reducing operations |
| Liquidity provision | Operations | Spot M3–M4 | Measured two-sided depth/spread; simulated volume labeled |
| Verified external funding | Funding adapter + ledger | Devnet M2–M3; real-money hardening M5 | Exactly one credit per transfer; withdrawal reconciliation |
| Margin, oracle, funding, liquidation and loss policy | Risk/clearing + ledger + matching | Perpetuals M6 | Deterministic accounting and extreme-market stress tests |
| Chain, EVM and permissionless deployment | Separate future architecture program | Deferred | Explicit requirements, threat model and feasibility decision |

### Questions to resolve during design

- What event makes an order durably accepted, and how is that status recovered after a timeout?
- Which balance/reservation state authorizes execution, and how is it made consistent with matching?
- Which numeric units and rounding rules apply to each asset, price, fill and fee?
- Which identities share self-trade rules, quotas, signing permissions and collateral?
- How do clients distinguish accepted, executed, settled, stale and disconnected states?
- What happens when the ledger, market feed or later oracle is unavailable?
- Before perpetuals: who absorbs losses at each stage, and which invariants are proven under stress?

## 7. Source caveats and maintenance

1. **Account evolution:** the clearinghouse overview describes separate spot/perpetual concepts, while the account-abstraction page describes unified and portfolio modes. Treat mode-specific pages as required context; do not assume all users have separate wallets.
2. **Oracle source differences:** the robust-price page broadly describes an external-source oracle, while the oracle page includes asset-specific Hyperliquid spot-source exceptions. Resolve the selected asset's current rules before implementation.
3. **HyperEVM status:** the overview includes capability examples and rollout caveats together. This reference captures the architecture, not a verified list of live mainnet features.
4. **Changing funding rails:** the current USDC page describes native issuance/CCTP alongside legacy bridging. Do not use older bridge-only architecture diagrams as the current funding specification.
5. **Parameters:** fees, leverage, oracle weights, quotas, nonce windows and funding parameters can change. Only copy values into a design after a dated recheck of the relevant primary source and tests.
6. **Verification scope:** official pages were read for this reference; no live trading actions, API conformance tests or independent performance benchmarks were performed. No complete source-document archive is included.

When updating: record the new review date, revisit the topic's linked official pages, identify changed behavior and unresolved conflicts, and update the Scorpius mapping separately from source facts. Add implementation decision records only when a design choice is made.
