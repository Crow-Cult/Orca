# M0 engineering baseline — Scorpius

```yaml
task_id: M0-E02-T02
status: accepted
revision: 50cf15676643fee8d4efb856ef801064e9391450 plus uncommitted M0 working-tree changes (listed under "Changes under test")
environment: macOS Darwin 27.0.0 arm64; local Docker Desktop; isolated compose project scorpius-test
date: 2026-10-17 (local, UTC+03:30); commands ran 2026-10-16T21:23Z–21:28Z
scope: Scorpius Cargo workspace only; NestJS backend and Next.js frontend not run (agreed scope)
reviewer: Ali Ahmadi (approved 2026-10-17, DR-0012)
```

This is a record of what happened on one developer machine. It is not a certification of correctness, performance or production readiness. Raw outputs are in [logs/](logs/).

## Environment

| Item | Value |
| --- | --- |
| Toolchain file | `apps/scorpius/rust-toolchain.toml`: `channel = "stable"`, components `rustfmt`, `clippy` (no version pin) |
| cargo / rustc | 1.89.0 (`c24e10642 2025-06-23`) / 1.89.0 (`29483883e 2025-08-04`), `stable-aarch64-apple-darwin` |
| Docker / Compose | 28.5.2 / v2.40.3-desktop.1 |
| psql (host) | 14.15 (Homebrew); test server image `postgres:15` |
| protoc | libprotoc 33.4 |
| grpcurl | 1.9.3 |
| Cargo target dir | The agent shell sets `CARGO_TARGET_DIR` to a sandbox cache outside the repo; a developer shell uses `apps/scorpius/target`. Crates were already in the local registry cache |

Full listing: [00-environment-before.txt](logs/00-environment-before.txt).

## Changes under test

M0-E02-T02-S01 changes present in the tested tree:

- Env overrides `MATCHING_LISTEN_ADDR`, `LEDGER_LISTEN_ADDR`, `GATEWAY_LISTEN_ADDR`, `MATCHING_GRPC_URL`, `LEDGER_GRPC_URL`, `API_LISTEN_ADDR` (defaults unchanged).
- [infra/docker/compose.test.yml](../../../apps/scorpius/infra/docker/compose.test.yml), [scripts/test_db.sh](../../../apps/scorpius/scripts/test_db.sh), populated [.env.example](../../../apps/scorpius/.env.example).
- `_test` database-name guard and port-55432 default in [scripts/test_all.sh](../../../apps/scorpius/scripts/test_all.sh) and the ledger [integration test](../../../apps/scorpius/crates/ledger/tests/integration_test.rs); `query_ledger_db.sh` default container renamed to `scorpius-postgres-test`.

No production logic was changed to make checks pass.

## Checks

All commands run from `apps/scorpius`. `DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test` for database-backed steps (local disposable container credentials).

| # | Command | Expected | Actual | Result | Log |
| --- | --- | --- | --- | --- | --- |
| 1 | `cargo fmt --all -- --check` | exit 0 | exit 1: 26 diff hunks in 9 files, all in code not touched by M0 | **FAIL (pre-existing)** | [01](logs/01-fmt-check.raw.txt) |
| 2 | `cargo build --workspace --all-targets` | exit 0 | exit 0; 6 distinct compiler warnings (unused imports/variable, dead test helper) and a future-incompatibility notice for `sqlx-postgres v0.7.4` | PASS with warnings | [02](logs/02-build.raw.txt) |
| 3 | `cargo clippy --workspace --all-targets` | exit 0 | exit 0; 30 warnings of 18 kinds (e.g. 6× `MutexGuard` held across `await`, 6× too many arguments, missing `Default`); none on M0-edited lines. Not run with `-D warnings` | PASS with warnings | [03](logs/03-clippy.raw.txt) |
| 4 | `./scripts/test_db.sh up` then `status` | healthy container, 7 tables | healthy on `127.0.0.1:55432`; `schema.sql` applied by init hook; 7 tables | PASS | [04](logs/04-test-db-up.txt) |
| 5 | `./scripts/test_db.sh reset` | fresh volume, schema reapplied | volume removed and recreated; 7 base tables | PASS | [05](logs/05-test-db-reset-and-guards.txt) |
| 6 | `DATABASE_URL=…/postgres ./scripts/test_all.sh` | refuse | exit 1, `Refusing to run: database 'postgres' does not end in '_test'` | PASS (guard) | [05](logs/05-test-db-reset-and-guards.txt) |
| 7 | `DATABASE_URL=…/postgres cargo test -p ledger --test integration_test test_idempotency` | refuse before connecting | panics with the refusal message; 0 passed, 1 failed | PASS (guard) | [05](logs/05-test-db-reset-and-guards.txt) |
| 8 | `./scripts/test_all.sh` | all pass | ledger integration 6/6, matching integration 6/6, `--lib` 33 passed, 5 ignored | PASS | [06](logs/06-test-all.raw.txt) |
| 9 | `cargo test --workspace --no-fail-fast` | all pass | **45 passed, 0 failed, 5 ignored**; 0 doc-tests | PASS | [07](logs/07-cargo-test-workspace.raw.txt) |
| 10 | Start 4 supported services on override ports (50061, 50062, 18080, 18081); probe HTTP health | 200 | gateway `GET /` 200 JSON; api `GET /health` 200 `OK`; listen logs show override addresses | PASS | [08](logs/08-smoke.txt) |
| 11 | `grpcurl … grpc.health.v1.Health/Check` via reflection | SERVING | `target server does not expose service "grpc.health.v1.Health"` — reflection registers only the exchange descriptor set | **FAIL (tooling gap)** | [08](logs/08-smoke.txt) |
| 12 | Same check with explicit `health.proto` (tonic-health 0.11.0), default ports with no env set | SERVING | `""` → `SERVING` on 50051 and 50052; `exchange.matching.MatchingService` → `NotFound: service not registered` | PASS (overall only) | [09](logs/09-grpc-health.txt) |
| 13 | Gateway functional probe using MANUAL_TESTING values (deposit, sell, buy, ledger, idempotent retry) | documents current behavior | see defects D3–D6 | Recorded | [08](logs/08-smoke.txt) |
| 14 | `./scripts/test_db.sh destroy`; compare Docker containers/volumes with step 0 | identical | identical; pre-existing `scorpius-postgres` still exited since 2026-03-14; Supabase DB still running since 2026-10-13 | PASS | [10](logs/10-environment-after.txt) |
| 15 | Re-run of checks 1–3 on the final working tree (after later comment and formatting-only edits) | same as 1–3 | build and clippy exit 0, 30 clippy warnings; fmt 26 pre-existing hunks, none in M0-edited code | Same as recorded | [13](logs/13-final-tree-recheck.txt) |

## Skipped and not run

| Item | Reason |
| --- | --- |
| Five `#[ignore]` tests (`ledger::test::tests::{test_balance_read_model_rebuild_from_scratch, test_projector_sync, test_projector_rebuild}`, `matching::matching_event_projector::tests::{test_projector_sync, test_projector_rebuild}`) | Marked "Requires database setup", but their bodies are entirely commented out. Running them would pass without testing anything |
| `cargo build --release` (what the deploy workflow runs) | Not needed for the baseline; the workflow is not executed by GitHub from `apps/scorpius/.github` |
| `clippy -D warnings` | Would fail on pre-existing warnings; recorded as counts instead |
| Backend (`apps/backend`) and frontend (`apps/frontend`) build/lint/test | Out of agreed M0 scope; note that `pnpm` in the repo requires corepack `pnpm@9.0.0`, which is not installed locally |
| Load, latency, recovery, concurrency | Not M0 work; no KPI baseline is claimed |

## Reproducible defects and findings

None of these were fixed in M0.

| ID | Finding | Evidence | Filed against |
| --- | --- | --- | --- |
| D1 | `cargo fmt --check` fails on existing code (api, core, ledger, gateway-service) | check 1 | M3-E01-T01 (CI gate) |
| D2 | gRPC health is not discoverable through reflection; only the overall `""` status is registered, so per-service readiness is unavailable. Reflection on each server also advertises all three exchange services, including ones it does not serve | checks 11–12 | M1-E03-T02 (readiness), M3-E01-T02 |
| D3 | Buy of 1000 base units (scale 8) at price 50000 (scale 8): gateway reserved `50000000` USDT units (`price × quantity`), matching reported `quote_amount: 0` (`50000×1000 / 10^8` truncated) | check 13 | M0-E03-T01 contract; M1-E01-T01 |
| D4 | After the fill, no settlement happens: buyer keeps `50000000` USDT locked and seller keeps `1000` BTC locked; order book is empty | check 13 | M1-E02-T02, M1-E04-T01 |
| D5 | Reusing `Idempotency-Key: m0-smoke-buy-1` with a different body (quantity 1) returns the original response with HTTP 200 instead of a conflict | check 13 | M1-E04-T01 |
| D6 | `GET /balances/1001` on `api` returns 404 while the ledger holds balances for 1001: nothing projects serving-path balances | check 13 | M1-E02-T01, M2-E03-T01 |
| D7 | `sqlx-postgres v0.7.4` triggers a future-incompatibility warning | check 2 | M3-E01-T01 (dependency review) |
| D8 | Five ignored tests are empty placeholders | skipped list | M1 test work (unfiled) |
| D9 | Ledger integration tests delete the entire `ledger` event stream in their cleanup; now guarded by the `_test` name check, but still unsafe for any shared test database | code review | M1-E02-T01 |

## Safety verification

- The test database runs as compose project `scorpius-test`, container `scorpius-postgres-test`, volume `scorpius_test_pgdata`, bound to `127.0.0.1:55432` only.
- Before and after the run, Docker containers and volumes were identical, apart from the test project being created and then destroyed (check 14). No host process was listening on 5432 or 55432 before the run.
- The pre-existing container `scorpius-postgres` (port 5432, exited) and the Supabase database (`supabase_db_orca-revenant`, port 54322) were never started, stopped or written to.
- Destructive test code refuses database names that do not end in `_test` (checks 6–7).

## Limitations

- A single run on one machine. Cargo dependencies came from the local cache, so network-dependent fetch failures were not exercised.
- Test pass counts show that the existing tests pass. They do not show that the money, matching or recovery behavior is correct.
- The functional probe used in-memory services; restarting them discards all state.

## Reproduce

```bash
cd apps/scorpius
./scripts/test_db.sh up
export DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test
cargo fmt --all -- --check
cargo build --workspace --all-targets
cargo clippy --workspace --all-targets
./scripts/test_all.sh
cargo test --workspace --no-fail-fast
./scripts/test_db.sh destroy
```

Service startup and health probes: see [apps/scorpius/README.md](../../../apps/scorpius/README.md).
