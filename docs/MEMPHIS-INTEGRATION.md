# Existing Memphis interfaces — integration constraints

Reviewed exact upstream integration candidate `0a67155b` plus the current fork's uncommitted Collective work on 2026-12-29. This is a source inventory, not evidence that a particular deployment or transport is enabled.

## Reuse, don't create another connection

| Existing Memphis component | Role for Agora commerce | Status |
| --- | --- | --- |
| `crates/memphis-vault/src/did.rs` (`MemphisDid`) | Canonical `did:memphis:z…` operator/actor identity | Existing source and tests; use verified principal from Memphis, never generate/send credentials here |
| `src/federation/mp/envelope.ts`, `src/sync/protocol.ts`, `src/sync/transport.ts` | Existing signed peer envelope and transport boundary where applicable | Source present; transport acceptance and trusted peer policy must be checked independently, no new protocol or listener |
| `src/infra/cli/handlers/identity.handler.ts` | Existing CLI identity lifecycle | Stores a separate legacy `did:key:ed25519:…` representation; no alias, implicit conversion, seed access, or key rotation in the commerce app |
| `docs/adr/012-one-tool-contract-across-the-bridge.md`, `src/gateway/tool-registry.ts` | Existing single tool contract across native Rust and TS/MCP service surfaces | Adopt the registry-owned contract for later integration; no second tool catalog or independent command gateway |
| `src/cognitive/model-d.ts`, `src/infra/http/routes/model-d.ts`, `src/memory/chain-catalog.ts` | Existing Model D/Collective decision and shared-memory mechanism | Use proposals and evidence via established interfaces; consensus is not authorization for orders or payments |
| Current fork `src/cognitive/collective/` | Agent registry, collective memory, voting, consensus, reputation | Seven untracked files restored/modified at 12:32 CET; not assumed integrated, released or tested. Do not copy/rewrite or interfere with active work |
| `src/sync/trade.ts` | Existing block-offer semantic reference | Not a merchant payment or product-order system; avoid assuming artifact trade is checkout |
| `docs/roadmap/ROADMAP_2026_2030.md` §13, `src/infra/cli/handlers/kartograf.handler.ts` | Agora public market vision | Public artifact discovery/stake/reputation deferred; existing CLI source flag not implementation. Store is a private commerce app in the ecosystem, not a second public market |
| `src/infra/http/public-chain-context.ts`, `docs/runbooks/PUBLIC-CHAT.md` | Private/public information boundary | Private merchant/customer data and order history must stay outside public contexts |

## Distinguish actor from merchant

- An actor is identified by the **existing, verified Memphis DID**, not by a display name, a shop ID, or a string supplied by the LLM.
- A merchant/tenant owns its own catalog and orders; multiple actors may belong to a tenant under its existing operator-controlled memberships. DID is an actor reference, not automatic membership or permission.
- The isolated prototype uses synthetic identity references only. The real adapter must receive the authenticated principal through the existing Memphis boundary and must refuse unverified identity or unknown membership; no new DID issuer, verification implementation, vault, keys or payment approval mechanism inside Agora.
- Collective proposals reference private evidence and do not authorize a live order/payment/action. Publication and external effects are separate and must reuse the supported existing policy and consent.
- Reuse the existing connection/session/registry and existing federation when its capabilities are confirmed. If no compatible endpoint exists, document the gap in the core ADR/contract; do not silently create another connection from the store.

The local stdin/stdout demo and synthetic Worker receipt are **test fixtures only** to verify domain behavior across two binaries. They are not a new network protocol, API, production authority, registration scheme or replacement for the existing tool/worker contracts. No production runtime/configuration was changed.

## Managed-app contract found in the candidate

The existing `src/modules/apps/manifest.ts`, `registry.ts`, `step-validator.ts`, CLI `src/infra/cli/commands/apps.ts`, and the `managed-apps.*` tests already provide a versioned managed application manifest, validation, describe/plan, and operator-controlled actions. The included `memphis/managed-app.manifest.json` uses that existing shape. Its two actions are fixed version and synthetic in-memory catalogue checks; no capability, credentials, listener or live installation is enabled. Both were planned and executed successfully through the existing compiled `planManagedAppAction` and `executeManagedAppAction` functions in candidate `0a67155b`, with a temporary HOME/data directory and empty environment except fixture paths. Both returned exit 0; the catalogue contained exactly two invented entries and no entry from the other fixture tenant. Do not import/run/apply against the operator's current runtime. Full registered operations await the shared tool contract and authorization review.

## Canonical identity fixtures from existing code

`memphis/did-fixtures.json` was produced and round-trip checked by the existing candidate's `didMemphisFromPubkey` and `pubkeyFromDidMemphis` functions on two published RFC 8032 Ed25519 test public keys. No seed, operator vault, key generation, signing, network or identity enrollment was used. The Rust fixture consumes the exact resulting DIDs and verifies two users of one merchant remain distinguishable. These are public test vectors, never real identities or authorization. Actual authentication remains owned by Memphis.
