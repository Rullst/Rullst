# Axum and SQLx Public Boundary Study (13.1)

*Status: design study completed on 6 December 2026 (Item 3 of `ROADMAP.md` under `Next: 13.1`); additive Phase 1 `rullst::extract`, `rullst::middleware`, and `rullst::orm` aliases added in `13.1`.*

## 1. Purpose and Scope

Both **Axum** (`0.8.x`) and **SQLx** (`0.9.x`) are pre-1.0 dependencies whose types appear directly in Rullst's public API. Item 3 of the `13.1` roadmap asks for a design study before writing any code:

- Measure the exact surface of Axum and SQLx types exposed in `.github/public-api/*.txt`.
- Classify each boundary into intentional ecosystem interop, `rullst::` import discipline, or unnecessary third-party leakage.
- State honestly what can stay compatible inside `13.x` versus what an upstream breaking major (`axum 0.9`, `sqlx 0.10`) would force.
- Define a phased, additive implementation and `cargo rullst upgrade` path.

## 2. Measured Inventory

Measured from `.github/public-api/*.txt` (built with `docs.rs` features on 6 December 2026):

### Axum and `axum_core` mentions (172 lines across 8 crates)

| Crate | Listing lines | Exposed surface |
|---|---:|---|
| `rullst-core` | 103 | `Router`, `State`, `Path`, `Query`, `Json`, `Form`, `Extension`, `ConnectInfo`, `WebSocket`, `Html`, `Redirect`, `Handler`, `Next`, `from_fn`, `middleware`, `Request`, `Response`, `Body`, `IntoResponse` |
| `rullst-studio` | 32 | Router/handler/middleware integration types (`Router`, `State`, `Path`, `Query`, `Html`, `Next`, `Request`, `Response`, `IntoResponse`) |
| `rullst-nexus` | 15 | Router/handler/extractor integration types (`Router`, `State`, `Path`, `Query`, `Form`, `RawForm`, `Extension`, `Html`, `Response`) |
| `rullst-security` | 12 | Middleware integration (`State`, `Next`, `Request`, `Response`, `Body`) |
| `rullst-connect` | 5 | `Router`, `FromRequest`, `FromRequestParts`, `Body`, and `QueryRejection` |
| `rullst-capital` | 3 | Webhook/billing middleware (`State`, `Next`, `Request`, `Response`) |
| `rullst-auth` | 1 | `Request`/`Response`/`Body` extractor/response surface |
| `rullst` | 1 | `IntoResponse` |

### SQLx mentions (104 lines across 7 crates)

| Crate | Listing lines | Exposed surface |
|---|---:|---|
| `rullst-orm` | 64 | `AnyPool`, `AnyPoolOptions`, `Any`, `AnyQueryResult`, `Database`, `Pool`, `Transaction`, `Row`, `FromRow`, `ColumnIndex`, `Encode`, `Decode`, `Type`, `Error`, `Postgres`, `MySql`, `Sqlite` |
| `rullst-auth` | 12 | `Database`, `Pool`, `Error`, `Postgres`, `MySql`, `Sqlite` |
| `rullst-capital` | 9 | `AnyPool`, `Any`, `Transaction` |
| `rullst-connect` | 8 | `Database`, `Pool`, `Postgres`, `MySql`, `Sqlite` |
| `rullst-studio` | 5 | `AnyPool`, `Database`, `Error` |
| `rullst-core` | 4 | `AnyPool`, `FromRow`, `SqlitePool` |
| `rullst-ai` | 2 | `AnyPool` |

*(Earlier roadmap notes cited 117 Axum and 87 SQLx mentions from `13.0.0-alpha`; the growth to 172 and 104 reflects `axum_core::*` paths in rustdoc JSON and the stabilized `13.0.0` feature surface.)*

## 3. Three-Tier Boundary Classification

### Tier A — Intentional Ecosystem Interop (Do Not Wrap)

Rullst exposes Axum and SQLx by design so applications keep full access to Rust's web and database ecosystem without a leaky abstraction layer:

- **HTTP / Routing / Middleware:** `Router`, handlers, extractors (`State`, `Path`, `Query`, `Json`, `Form`, `Extension`, `ConnectInfo`, `WebSocket`), `Html`, `Redirect`, `IntoResponse`, `Request`, `Response`, `Body`, `Next`, and `from_fn`.
- **Database / ORM:** `RullstPool`, `RullstPoolOptions`, `Transaction`, `Row`, `FromRow`, and `Database` trait bounds for driver-generic stores.

Wrapping these types in opaque newtypes would break third-party Tower/Axum middleware and raw SQLx escape hatches (`ROADMAP.md` and `tutorials/30-framework-escape-hatch.md`).

### Tier B — Application Import Discipline (`rullst::` Paths)

Rullst already re-exports several core paths so application code does not need direct `axum` or `sqlx` imports:

- Existing re-exports: `rullst::http`, `rullst::response::{Html, IntoResponse, Redirect, Response}`, `rullst::routing::{get, post, put, patch, delete}`, `rullst::orm::{RullstPool, RullstPoolOptions}`, and `rullst::db::*`.
- Remaining gaps where applications still import `axum::` or `sqlx::` directly:
  - Axum extractors (`State`, `Path`, `Query`, `Json`, `Form`, `Extension`, `ConnectInfo`, `WebSocket`) and middleware helpers (`Next`, `from_fn`, `middleware`) are not yet uniformly grouped under a concise `rullst::extract` / `rullst::middleware` (or root) surface.
  - ORM transaction/row/error aliases (`rullst::orm::Transaction`, `rullst::orm::Row`, `rullst::orm::SqlxError` or typed domain wrappers) are not consistently aliased alongside `RullstPool`.

### Tier C — Unnecessary Third-Party Leaks (Additive 13.x Cleanup)

A small set of domain crates expose raw upstream types where a crate-owned error or pool type is cleaner:

- `rullst-connect` exposes `axum::extract::rejection::QueryRejection` directly in a public error/signature instead of mapping it to `ConnectError`.
- `rullst-auth`, `rullst-connect`, and `rullst-studio` expose raw `sqlx::Error` or `sqlx::AnyPool` in helpers where `RullstPool` or a crate error would decouple callers from SQLx specifics.
- Macro-support re-exports such as `rullst_orm::_sqlx` are already `#[doc(hidden)]` and must remain hidden from the documented API.

## 4. Honest SemVer Reality: `13.x` vs. a Forced `14.0`

Because Tier A types from `axum 0.8` and `sqlx 0.9` appear in public trait bounds and function signatures:

- **Bumping to a breaking upstream major (`axum 0.9` or `sqlx 0.10`) cannot happen silently inside `13.x`.** Any downstream crate that mentions `axum 0.8` or `sqlx 0.9` alongside `rullst 13` would fail to compile, which is why `.github/public-dependencies.json` forbids off-line major bumps during `13.x`.
- **What this boundary strategy *does* achieve:**
  1. Applications written with `rullst::` paths require **zero manual import path changes** across upgrades.
  2. `cargo rullst upgrade` (`cargo-rullst/src/generators/build/upgrade/rules/`) can mechanically rewrite legacy `axum::` / `sqlx::` imports in application source to `rullst::` paths during `13.x`.
  3. If an upstream major eventually forces a `14.0` (under the rule in `ROADMAP.md`), `cargo rullst upgrade` already owns the AST rewrite rules to carry signature moves automatically, while Tier C domain crates will already be insulated.

## 5. Phased Execution Plan

1. **Phase 1 (`13.1`, additive, done):**
   - `rullst::extract` (`State`, `Path`, `Query`, `Json`, `Form`, `Extension`, `ConnectInfo`, `WebSocketUpgrade`, `Request`, `FromRequest`, `FromRequestParts`), `rullst::middleware` (`Next`, `from_fn`, `from_fn_with_state`, `map_response`, `map_response_with_state`), `rullst::body` (`Body`, `Bytes`, `to_bytes`) and `rullst::orm::{Row, SqlxError, Transaction}` added without deprecating or altering any existing `13.0` path.
   - The `cargo-rullst` starters and generators (`blank`, `security_tests`, `make:controller`, `make:middleware`, `make:chat`, `make:billing`, JWT, OAuth accounts, Nexus access and `eject`) emit these paths with `rullst::response` and `rullst::http`; they keep `rullst::web::axum` only for `Router`, `routing` and `serve`, which have no alias. `docs/src/crates/core.md` lists the modules (HTTP types).
2. **Phase 2 (`13.2`, additive):**
   - Add `cargo rullst upgrade` rules that rewrite direct `axum::` / `sqlx::` imports in application crates to the canonical `rullst::` re-exports.
   - Add crate-owned error/pool wrappers for Tier C leaks (`rullst-connect`, `rullst-auth`, `rullst-studio`) while keeping existing `13.0` signatures intact.
3. **Phase 3 (only if a breaking upstream major forces a major release):**
   - Ship the upstream upgrade alongside tested `cargo rullst upgrade` rules covering every Tier A signature change, keeping manual migration to a minimum.
