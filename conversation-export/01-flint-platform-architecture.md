# Prometheus Platform Vision — Part 1: Full-Stack Supabase Replacement in Rust
## Session: 2026-03-26 | Source: Claude Project — travisjames.ai

---

## Context

This document captures the architectural decisions made for replacing the entire Supabase stack
with a purpose-built Rust infrastructure suited for AI-native applications. The replacement is
called the **Flint Platform**, whose decentralized multi-node execution layer is a first-class component.

---

## pgforge: PostgREST Replacement

pgforge is a Rust/Axum service that replaces PostgREST and postgres-meta simultaneously.

**Core stack:**
- `axum 0.8` — HTTP framework
- `async-graphql 7` with dynamic schema — runtime schema construction from Postgres introspection
- `deadpool-postgres` — connection pooling
- `tokio-postgres` — async Postgres driver

**Key architectural decision:** Use `async-graphql`'s `dynamic` module to construct the GraphQL
schema at runtime from introspected Postgres metadata. This is what makes the whole thing viable —
the schema is built from `information_schema` queries and can hot-reload when DDL changes.

**Three capabilities in one service:**
1. GraphQL API (queries, mutations, subscriptions) — replaces PostgREST
2. `/meta/*` REST endpoints — replaces postgres-meta
3. LISTEN/NOTIFY based subscriptions — replaces Supabase Realtime for data changes

**Schema hot-reload:** Uses `arc-swap` crate for lock-free schema swaps on the hot path.
When DDL changes via the meta API, `SchemaRegistry::reload()` rebuilds the schema and atomically
swaps the `ArcSwap<Schema>`.

**RLS/JWT passthrough:** Per-request, before executing user queries, the server calls
`set_config('role', ...)` and `set_config('request.jwt.claims', ...)` so Postgres RLS policies
have full JWT claim context. This means a rogue agent literally cannot read outside its scope
at the database layer — not by convention, enforced by Postgres.

---

## Flint Gate: Oathkeeper + Kong Replacement

Flint Gate is an Axum-based API gateway that replaces both Kong (routing) and Oathkeeper
(auth/token transformation) simultaneously.

**Three credential types handled:**
1. `BearerJwt` — already a Flint-minted JWT (mobile app, M2M)
2. `KratosSession` — browser session cookie, validated against Kratos `/sessions/whoami`
3. `ApiKey` — service role / anon key (Supabase compatibility)

**JWT minting layer:** After auth resolution, Flint Gate mints a short-lived JWT (30s TTL)
for upstream services. This JWT carries RLS context: `sub`, `role`, `email`, custom claims.
The JWT secret is the single shared credential between Flint Gate and pgforge.

**Session cache:** Uses `moka` async cache (10,000 entries, 30s TTL) to avoid hitting Kratos
`/sessions/whoami` on every request. Cache keyed by session token.

**Route table:** YAML-driven, hot-reloaded via `arc-swap`. Each route specifies:
- path prefix + methods
- upstream URL
- auth requirements (required, min_role, inject_rls_jwt)
- optional path rewrite

**GoTrue shim:** For Supabase client SDK compatibility, Flint Gate can expose a GoTrue-shaped
API at `/auth/v1/*` that translates to Kratos self-service flows. This provides a clean
migration path without forking supabase-js.

---

## Kratos: GoTrue Replacement

Ory Kratos replaces GoTrue for identity management.

**Key advantages over GoTrue:**
- Separates identity from JWT issuance (Flint Gate handles JWT minting)
- Identity schema is configurable — Kratos traits map to JWT custom claims
- Self-service flows (login, registration, recovery) are UI-agnostic
- Admin API for identity management separate from public API

**Identity schema design:**
```json
{
  "traits": {
    "email": { "ory.sh/kratos": { "credentials": { "password": { "identifier": true } } } },
    "name": { "first": {}, "last": {} },
    "app_role": { "enum": ["user", "admin", "moderator"], "default": "user" }
  }
}
```

`app_role` from Kratos traits flows through Flint Gate JWT minting as a custom claim,
available in Postgres policies via `current_setting('request.jwt.claim.app_role')`.

---

## Supabase Component Replacement Map

| Supabase Component | Replaced By |
|---|---|
| GoTrue | Ory Kratos + Flint Gate shim |
| Kong gateway | Flint Gate routing layer |
| Oathkeeper | Flint Gate auth resolution + JWT minting |
| PostgREST | pgforge (GraphQL) |
| postgres-meta | pgforge `/meta` REST API |
| Realtime | Flint Realtime (LISTEN/NOTIFY + channels) |

---

## Why This Stack Exists

Supabase was built for traditional web apps and bolted AI on afterward. This stack inverts that:
the UAR (Universal Agent Runtime) is the execution substrate, and everything else serves it.

**Fundamental difference:**
- Supabase: Database → API → Client. AI = bolt-on.
- Flint: Agent Runtime → everything else is infrastructure for agents. Humans AND agents are
  first-class API consumers.

Supabase's realtime pushes row changes. Flint Realtime pushes **agent events** — thinking tokens,
tool invocations, state transitions, partial results. That is an entirely different primitive.
