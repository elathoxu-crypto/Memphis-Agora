# DSMX reference use case: migration inventory and acceptance

DSMX is an optional vertical reference, **not** the specification for Agora core. The generic empty application, industry extensions, and cross-industry rollout are defined in [UNIVERSAL-STARTER.md](UNIVERSAL-STARTER.md). Do not require all DSMX-specific functions for other merchants.

Reference: provided DSMX Engine archive dated 2026-11-30, Platform and Worker OpenAPI. The archive is not copied into this repository. Counts are contract paths, not implemented endpoints or progress percentages. Platform: 193 paths (211 GET/POST operations). The separate Worker contract's nine paths overlap the worker/health portion of Platform; do not count them as extra Platform features.

| Area | Platform paths | Target and current evidence |
| --- | ---: | --- |
| Commerce | 26 | Rust catalogue, pinned quotes, synthetic checkout/order; fitment evidence projection. Real configuration, referral and payment handling not implemented. |
| Orders and fulfillment | 29 | Rust domain, one synthetic preparation job; lifecycle, assignment, design, checks, aftercare, returns, shipment and delivery contracts pending. |
| Owner controls and business review | 27 | Existing Memphis operator-controlled proposal/review lifecycle must be mapped. No automatic financial, production or publication permission. |
| Worker and health | 9 | Separate deterministic Worker fixture returns a matching receipt. Existing supported Memphis job mechanism to be reviewed; no duplicate remote connection. |
| Community | 16 | Existing Collective/Model D and Agora concepts; distinguish public artefacts from private shop evidence. Moderation workflow pending. |
| CRM and support | 13 | Private application only, authorized and reviewable workflows pending. |
| Assets and video | 17 | Keep private assets and consent boundaries; rendering/media job contracts pending. |
| Accounting | 8 | Read-only, reconciled actual ledger and export requirements pending; no invented balances. |
| Account, auth, consent, privacy, session, resource metadata, preferences, portal | 29 | Use existing verified Memphis actor identity; no separate login, DID issuer or credential scheme. Data lifecycle mappings pending. |
| Workspace/team/communications/calendar/marketplaces/analytics | 17 | Reuse existing supported application and connector facilities; no new provider connectivity until reviewed. |
| Webhook and MCP | 2 | Review existing Memphis tool/registry/provider contracts rather than duplicate listeners. No live webhook or MCP server implemented. |
| **Total** | **193** | **Not yet API parity.** |

## Next functional gates, in order

1. Local catalogue/fitment/configuration: prove deterministic, versioned products, physical fitment evidence bound to exact model and pattern, price/quantity calculations and redacted read views. No real catalogue imported yet. The optional typed `extensions::dsmx_fitment` module tests evidence consistency, not authenticity. A real DSMX compatibility adapter must preserve the original canonical subject digest, timestamp and finishing/specification checks; it is not implemented by this projection.
2. Quote, checkout and fulfillment lifecycle on invented data, including cancellation, duplicate operation handling, worker receipt reconciliation, durable restart and complete state transitions. No actual provider requests.
3. Existing Memphis managed-app integration: first isolated read-only operation with independently verified existing identity context, then explicit operator-controlled actions only under the supported tool contract. The version and fixed synthetic catalogue manifest actions have run successfully through the actual existing managed-app execution functions in an isolated test directory. Not installed or invoked by the live runtime; no real actor context. Keep actor DID and merchant membership distinct.
4. Review the existing app/task/Collective contracts for proposal and evidence references. Do not equate group consensus with authority to charge money, publish records or modify production.
5. Migrate ordinary commerce features from the reference contracts group by group with regression fixtures and contract acceptance. Add customer and accounting data only after appropriate authorization, purpose and access rules are established. Real integrations, installation, recovery and release require separate acceptance.

Each completed gate requires actual tests and a corresponding commit. Local prototypes and manifest validation are not deployment readiness.
