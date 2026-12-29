# ADR: Memphis Agora spaces vs. merchant applications

Status: proposed product boundary, aligned with Marcin's 2026-12-29 direction. This is a design decision, not a claim that federation or commerce rooms currently work.

## Decision

Memphis is the participant in the Agora network. A participant may discover or enter public spaces, join private spaces by their authorized membership, and exchange appropriately scoped artifacts or commercial information. A business can run its own isolated store locally alongside Memphis. The store and its worker are optional applications, not a mandatory part of the Memphis runtime.

| Repository | Owns | Does not own |
| --- | --- | --- |
| Memphis (upstreamable core) | Existing identity and verified principal, app/tool registry, sessions, shared/public vs private boundary, federation/room capability when supported, policy and audit; neutral app communication contract | Inventory, price rules, customer records, bookings, marketplace provider credentials, industry-specific workflows |
| Memphis-Agora | Empty merchant application: offers, availability, pricing, orders, receipts, private ledger, consent-aware projections, optional industry extensions | New federation protocol, DID issuer, global reputation, duplicate identity/membership or scheduler |
| Memphis-Agora-Worker | Explicitly selected, bounded domain job handlers and receipts | Room administration, network discovery, arbitrary execution, automatic authorization from collective decisions |

A public or private Agora is a logical space, not another database containing every business's private records. The public Agora may hold intentional, minimized publication projections (e.g. product descriptions or artifact listings); private spaces may exchange permitted negotiation or collaboration messages. A room message or a DID label by itself never grants permission to access the merchant database or make a transaction. The merchant owns its order record; external visibility is a separate operator-controlled decision. Membership, actor identity, and merchant access are distinct.

## Existing source evidence (2026-12-29)

Reviewed `memphis-fork` local HEAD `004f6efb` and tested upstream integration candidate `0a67155b`. No active runtime was modified.

- `docs/roadmap/ROADMAP_2026_2030.md`, sections 8 and 13: federation precedes Agora; private peer synchronization and a future public marketplace for Memphis artifacts. The roadmap states that the same transport is reused. The expanded public/private commerce-room vision extends the current roadmap rather than claiming implemented room commerce.
- `src/sync/transport.ts`, `src/sync/protocol.ts`: existing transport abstraction describes a WebSocket and Matrix room model. `src/sync/websocket-transport.ts` is present. `src/federation/mp/envelope.ts` retains a signed peer-message model; `crates/memphis-vault/src/did.rs` owns canonical Memphis DID. These are source boundaries, not proof of working federation.
- `compose/matrix.yaml` is present (Synapse service). History contains the explicit Matrix federation removal commits `1a112765` and `5f9e9731`; neither reviewed tree contains a current tracked Matrix room transport implementation. Comments and compose files alone do not prove room connectivity, membership or encryption. Matrix is a **candidate**, not a decided/new live connection. Inspect the old design and current upstream constraints before a generic core contribution; do not restore obsolete code blindly.
- `src/infra/cli/handlers/kartograf.handler.ts`: recognizes `--source agora` but defers it. Agora artifact discovery is not currently an implemented public marketplace.
- `src/infra/http/routes/model-d.ts` provides a Model D proposal route. The current fork has seven untracked `src/cognitive/collective/` files covering agent registry, collective memory, voting, consensus, reputation and types. They are active work, not an accepted release. Collaboration/consensus does not confer business authority.
- `src/modules/apps/manifest.ts`, `registry.ts`, `step-validator.ts`, ADR 012: established managed-app and shared tool contract. Existing compiled managed-app functions have already run Agora's two fixed synthetic read actions in an isolated environment. This is the first actual local integration evidence, not proof of room federation or verified principal delivery.

## Intended architecture

A merchant's Memphis instance participates in an authorized space via the core's supported transport. Agora supplies business-domain views and intentional publication proposals through the existing local app/tool boundary. Worker receives selected local domain work and returns evidence. No merchant app opens its own Matrix session or implements peer trust. If an upstream room capability is missing, describe the generic gap in Memphis first; keep shop-specific logic out of public upstream.

## Acceptance order

1. Empty local merchant starter, neutral offers and fulfillment, no data/provisioning on install.
2. Verify existing app boundary can deliver the correct authorized principal and read permitted synthetic commerce views; no additional connection.
3. Independently establish whether the current upstream supports an appropriate private/public space mechanism and documented transport, using authorized non-live fixtures; assess Matrix as a candidate, including room isolation and operator consent. No external room access, credentials, or deployment in this stage.
4. If a generic communication gap exists, propose a small upstreamable core change after its contract and tests are reviewed; preserve identity, private data isolation, and current application mechanisms.
5. Test explicit publication of synthetic public information separately from private merchant records; keep real transactions and operation rights independently reviewed. Do not equate public room membership with store ownership or payment approval.
