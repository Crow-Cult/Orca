# Orca Revenant

A modern, scalable platform built with a monorepo architecture using NestJS, Supabase, and Kysely.

## Scorpius MVP planning

See [the project documentation](docs/README.md) for the [MVP plan, KPIs, and roadmap](docs/MVP_PLAN.md), current implementation assessment, and proposed microservices architecture.

## Project Overview

Orca Revenant is organized as a monorepo using pnpm workspaces and Nx. pnpm installs JavaScript dependencies. Nx orders and caches tasks. Cargo and Poetry still build Scorpius and the agents app.

## Tech Stack

- **Backend**: NestJS with TypeScript
- **Database**: PostgreSQL via Supabase
- **ORM**: Kysely for type-safe SQL query building
- **Documentation**: Repository docs in `docs/`
- **Package Management**: pnpm
- **Task Runner**: Nx
- **Job Queue**: BullMQ
- **API Documentation**: Swagger

## Repository Structure

```
orca-revenant/
├── apps/
│   ├── backend/             # NestJS backend application
│   ├── scorpius/            # Rust exchange services (Cargo)
│   └── agents/              # Python agents (Poetry, Make)
├── packages/
│   └── types/               # Shared TypeScript type definitions
├── database/                # Database migrations and seeds
├── docs/                    # Project documentation
├── supabase/                # Supabase configuration
```

## Getting Started

### Prerequisites

- Node.js 18 or higher
- pnpm 9.0.0 or higher
- Docker (for local database)

### Installation

1. Clone the repository:
   ```bash
   git clone <repository-url>
   cd orca-revenant
   ```

2. Install dependencies:
   ```bash
   pnpm install
   ```

3. Set up environment variables:
   ```bash
   cp .env.example .env.development.local
   # Edit .env.development.local with your configuration
   ```

4. Start Supabase locally:
   ```bash
   pnpm start:supabase
   ```

5. Initialize the database:
   ```bash
   pnpm db:reset
   ```

6. Start the Nest backend:
   ```bash
   pnpm start:dev
   ```

## Development Workflow

### Running Services

- **Nest backend** (`start:dev` runs only JavaScript projects tagged `scope:js`; it does not start Scorpius):
  ```bash
  pnpm start:dev
  ```

- **Backend only**:
  ```bash
  pnpm app:backend
  ```

- **Task graph**:
  ```bash
  pnpm graph
  ```

### Database Management

- **Reset Database**:
  ```bash
  pnpm db:reset
  ```

- **Generate Types**:
  ```bash
  pnpm typegen
  ```

- **Dump Database**:
  ```bash
  pnpm db:dump
  ```

- **Restore Database**:
  ```bash
  pnpm db:restore
  ```

### Other Commands

- **Build Nest backend and shared types**:
  ```bash
  pnpm build
  ```

- **Lint the Nest backend**:
  ```bash
  pnpm lint
  ```

- **Typecheck Nest backend and shared types**:
  ```bash
  pnpm typecheck
  ```

- **Format JavaScript and Markdown**:
  ```bash
  pnpm format
  ```

- **Scorpius format, clippy, and build** (Cargo; does not start services):
  ```bash
  pnpm check:scorpius
  ```
  `nx run scorpius:test` runs `apps/scorpius/scripts/test_all.sh` and needs the disposable test database described in [apps/scorpius/README.md](apps/scorpius/README.md).

- **Agents lint and tests** (Poetry via Make):
  ```bash
  pnpm check:agents
  ```
  `nx run agents:format` rewrites Python formatting.

## Contributing

Please follow the established code style and conventions when contributing to this project. Make sure to run `pnpm lint` and `pnpm format` before committing changes.

## License

This project is licensed under the ISC License - see the package.json file for details. 