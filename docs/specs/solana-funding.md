# Solana wallet funding and real-money migration foundation

Updated: 2026-10-17. Owner/reviewer: Ali Ahmadi. Status: scope revision approved for M0 (AC-M0-05, DR-0012); technical design `in_review`. Product scope is confirmed by DR-0009/0010/0011; technical choices marked proposed (DR-0112) still require review before M2-E05-T01, and custody/signing stays open (U-01). No wallet integration or recovery test has been executed by writing this specification.

## 1. Confirmed scope and proposed implementation

- First spot pair: **SOL/USDC**. SOL is the base asset, USDC the quote asset; Solana is the blockchain, not a currency.
- Only crypto-wallet funding on **Solana**. Ethereum, bank/card/fiat rails and cross-chain bridges are outside the current scope.
- Mock data and money support development. MVP acceptance also requires a test-network funding journey before real assets are enabled.
- Mainnet is a separate M5 gate, not an environment toggle that makes test balances valuable.
- Proposed network: **Solana Devnet**. Solana recommends Devnet for application development; its named Testnet serves validator/network stress testing. Devnet tokens have no real value and its ledger may reset. Source: [Solana clusters](https://solana.com/docs/references/clusters).
- Proposed assets for the funding adapter: native Devnet SOL and the allowlisted Devnet USDC mint. This funds both sides of a fully backed spot book without inventing exchange SOL credits. Native SOL transaction fees and account-rent costs are accounted for separately from trading fees.

## 2. Environment and asset isolation

```yaml
scope_status: confirmed
architecture_status: proposed
market: SOL/USDC
supported_chain_family: solana
application_test_cluster: devnet
mainnet_enabled: false
mock:
  synthetic_faucet: true
  external_withdrawals: false
devnet:
  synthetic_ledger_credits: false
  verified_wallet_deposits: true
  reconciled_wallet_withdrawals: true
mainnet:
  entry_gate: G-M5
  import_test_balances: false
```

Use separate deployment/storage namespaces, books, accounts, credentials and funding records for mock, Devnet and mainnet. Asset identity includes environment, network and mint/native-asset identifier; a symbol such as USDC is insufficient. Keep SOL/USDC asset registry allocations distinct from the historical BTC/USDT fixtures. Environment isolation must apply to commands, queries, caches, events, idempotency and replay—not just frontend labels.

Circle currently lists Devnet USDC mint `4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU`. Verify the mint, token program and decimals against the source and chain before enabling deposits. Never accept an arbitrary same-symbol token. Circle explicitly states test-network USDC has no financial value. Sources checked 2026-10-17: [USDC addresses](https://developers.circle.com/stablecoins/usdc-contract-addresses), [test-token faucet](https://faucet.circle.com/).

Confirmed decimal representation (DR-0014): native SOL uses 9 decimals, USDC 6; verify chain metadata in implementation. The confirmed lot and tick are in [the money contract](markets-money-identity.md). Fetching a faucet token is an external funding observation; it does not authorize directly increasing the Devnet ledger. Automated local tests may use a local validator/test mint, clearly labeled, but do not replace the Devnet acceptance run.

## 3. Custody and wallet identity decision — U-01

Wallet deposits do not establish that the exchange is non-custodial. Before implementing the adapter, record who controls funds and signing: operator/provider-controlled deposit wallets, or a program/escrow design with specified withdrawal authority. Also select deposit attribution, address/token-account creation and key recovery. This decision now precedes M2 funding work instead of being deferred entirely to M5. Revalidate the selected model for real money at M5.

Proposed wallet linking: retain existing application sign-in and bind a wallet using a domain-, account-, network- and expiry-bound challenge with a one-use nonce. A client-supplied wallet address or transaction signature alone proves neither ownership nor a deposit. Deposits are attributed using verified destination/transfer rules selected in the custody design. Wallet identity is not a replacement for authenticated order ownership.

Never request or store a user's seed phrase. Service signing, if selected, belongs in a restricted signer/provider boundary with environment-specific credentials and auditable authorization.

## 4. Deposit lifecycle

Proposed states: `observed → pending_finality → verified → credited`, plus `rejected` and `needs_review`.

1. Observe supported transfers and independently inspect successful transaction execution, correct network/mint, expected recipient/token-account owner and amount. Define native SOL versus token transfer decoding explicitly, including inner instructions when applicable.
2. Wait for the selected commitment policy; proposed credit threshold is `finalized`. Solana distinguishes processed, confirmed and finalized commitments. Source: [RPC commitment overview](https://solana.com/docs/rpc).
3. Deduplicate by stable network + transaction signature + transfer/instruction position, allowing multiple transfers in one transaction. Atomically record the verified transfer, ledger credit and delivery checkpoint/outcome so retries cannot double-credit.
4. Keep an external cursor and rescan overlapping ranges after reconnect. A browser callback is a hint to inspect, never a money-authorizing event.
5. Publish pending/credited/rejected states and chain references. Reject incorrect mint/network/destination and failed transactions; do not quietly reinterpret them.

## 5. Withdrawal lifecycle

Proposed states: `requested → reserved → authorized → signed → submitted → confirmed`, plus `failed`, `outcome_unknown` and `needs_review`.

1. Authenticate the owner; validate destination/network, available settled Devnet-backed balance, limits and expected external fees. Mock credits are ineligible by construction.
2. Persist intent, request key and reserved amount before signing. Record signed transaction identity and its validity bounds before broadcast.
3. On timeout, query/reconcile the known transaction before any replacement. Define blockhash expiry and rebroadcast/re-sign rules so a fresh signature cannot cause an additional payment for the same intent.
4. Confirm using the selected finality policy and reconcile ledger debit, chain transfer and external fees. Release funds only on a proven safe terminal failure; ambiguous outcomes remain reserved and visible.
5. Preserve enough durable state to recover after storage restore without automatically re-sending already executed withdrawals.

Withdrawal limits, custody approvals, exact fee/rent charging and RPC-provider policy are implementation decisions in M2-E05-T01, not approved defaults in this document.

## 6. Reconciliation and recovery

Reconcile native SOL and USDC independently: controlled chain assets, customer liabilities, treasury/test maker inventory, trading-fee accounts, external fees/rent and in-flight transfers. Each discrepancy must be explainable or halt affected funding/trading. External Devnet faucets fund wallets; exchange test makers must deposit real Devnet tokens for the Devnet environment.

Durability policy is DR-0011: process crashes with intact storage must preserve acknowledged orders. Storage loss may restore to an earlier beta checkpoint; the exact allowable loss interval (RPO) and restoration duration (RTO) remain U-13. Proposed drill:

1. Record a consistent baseline and backup across order workflows, matching log, ledger, funding transfer records and deduplication.
2. Generate known accepted orders, deposits and withdrawals before/after that checkpoint; retain an independent expected-outcome manifest.
3. Simulate loss of the isolated test storage instance, restore, and measure last recoverable commit plus time until reconciled readiness—not just database startup.
4. Rescan chain activity and reconcile submitted withdrawals before enabling signing. Verify no duplicate credit/payment and disclose lost off-chain orders/trades; the chain cannot reconstruct the matching engine's missing history.
5. Test unavailable RPC history and Devnet reset separately. Keep affected state quarantined, or start a new explicitly labeled test epoch with an audited reconciliation/reset decision. Never reset mainnet balances using this beta procedure.

Target versus actual RPO/RTO and external-history coverage are mandatory evidence. No numeric storage-loss objectives are implied by the separate five-minute process-recovery KPI.

## 7. MVP acceptance and later migration

M2-E05 implements a safe wallet → deposit → trade → withdrawal journey on Devnet. M3-E04 verifies it with transaction references, duplicate/outage/wrong-mint tests, and the storage-loss recovery drill. Both are required before G-M3/G-M4 under the expanded MVP scope. Mock trading remains independently testable without network availability.

Before M5/mainnet:

- Revalidate custody, signing authority, supported network/mints, wallet attribution and asset precision; provision fresh credentials/storage with zero imported test balances.
- Reuse reviewed funding interfaces/state machines, not test balances, keys, IDs or unverified provider assumptions.
- Define and demonstrate preservation of acknowledged orders and financial records through storage-node failure; specify zone-loss scope, replication/failover, fencing and RPO/RTO.
- Reconcile controlled assets to liabilities and pending transfers, perform mainnet-appropriate security/operating reviews, and record a bounded launch decision.

The Devnet adapter does not imply on-chain matching or Hyperliquid-equivalent settlement guarantees. Matching/ledger remain the proposed off-chain microservices unless a separate architecture decision changes that.
