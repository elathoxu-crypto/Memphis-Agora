# Universal Memphis-Agora starter

Decision (2026-12-29): Agora is a reusable, initially empty commerce application for a business running Memphis on its own computer. DSMX is a reference use case, not the product specification. A merchant starts with Memphis + Agora + Agora Worker, no sample inventory, identities, external services, payment providers or business-specific workflows enabled. The examples below are acceptance scenarios, not preinstalled data or features that are already implemented.

## Separation of responsibilities

- **Memphis:** existing operator identity and verified DID, session and memory, policy, app registry, tool contract, scheduling and audit. Do not introduce a second identity system, transport, global agent or public ledger for customer records.
- **Agora core:** private tenant/configuration, catalogue and variants, currency and quotation, order lifecycle and audit, inventory/capacity reservation abstraction, fulfillment intent, reconciliation and receipts. One authoritative record of each order. Data starts empty.
- **Worker:** bounded, versioned domain jobs selected by an explicit installed business adapter; no assumed manufacturing step, no autonomous payment or production permission. The existing v1 `prepare_production` job is a synthetic reference fixture, not a required business process. Do not silently repurpose that existing contract; define and validate generic fulfillment semantics before using them.
- **Extensions/templates:** narrowly scoped industry rules, fields, validations and adapters. Default is no extension. DSMX fitment lives behind the optional `dsmx-example` Rust feature, not in the default domain. A future onboarding template may suggest extension choices but must not populate a store with sample products or activate providers.

## Cross-industry acceptance cases (future)

| Example business | Common functions | Optional domain capability to validate |
| --- | --- | --- |
| Chess shop | Product, variant, price, order | Piece/set SKUs, stock reservation, shipment/collection |
| Hotel | Offer, period-specific quote, booking/order | Dated availability, capacity held for nonoverlapping stay, cancellation/no-show |
| Software shop | Offer, edition, quote, order | License/entitlement or digital delivery, term/renewal, operator-approved revoke |
| Food shop | Catalogue, price, order | Unit/weight, lot/expiry, stock and safe handling, collection/delivery |
| DSMX | Catalogue, variants, quote, order | Vehicle fitment, pattern revision, geometry evidence, custom manufacturing |

Uniform lifecycle semantics must not assume these are interchangeable inventory units. Shared prices use integer minor currency units, quantity representations are explicit, quotes pin revisions, and each extension supplies its own availability and fulfillment constraints. Hotels need dates and capacity, food needs expiry and measures, software needs entitlement, and made-to-order goods need production rules. Do not implement all as one hard-coded SKU stock counter.

## First implementation gate: empty starter (implemented)

`memphis-agora init-empty /path/to/new.sqlite` initializes a new compatible local database with no records; an existing file is never reinitialized. `memphis-agora inspect-store /path/to/existing.sqlite` is read-only and refuses missing or unrelated files. These commands do not make a working production store. Installation packaging, configuration UI, and verified principal handoff remain open.

```sh
cargo test --locked --offline
cargo test --locked --offline --all-features
cargo build --locked --offline
DB=$(mktemp -d)/store.sqlite
memphis-agora init-empty "$DB"
memphis-agora inspect-store "$DB"
```

A new store reports zero for every count, including `fixture_night_holds`, with `empty=true` and `live_ready=false`. Synthetic `prepare-demo` and `catalogue-demo` are explicit demonstrations, not part of initialization. Never run them on the new application database intended for real work. The managed-app catalogue demo uses only ephemeral in-memory data. The optional example can be tested using `--features dsmx-example`; no domain data are installed by the feature.

## Release order

1. Empty bootstrap and neutral core; keep existing fixture behavior and existing Memphis-managed app contract.
2. Industry-neutral product/offer/variant model and explicit quantity/capacity semantics, with independent cases for each business above.
3. Generic fulfillment intent and Worker handoff (stable versioned contract, no implicit provider); lifecycle and restart tests on each case. No live integrations.
4. Clean-machine package and initial setup for Memphis + Agora + Worker: empty data, local-only until operator configures supported existing connectors. Actual verified DID handoff and explicit merchant membership; operator-controlled actions only.
5. Independently validate read-only operations and approved workflows; add business templates only after cross-industry acceptance. DSMX-specific compatibility matrix remains useful as a reference, never a gate for unrelated stores.
6. Production readiness requires real authorized environment, integration acceptance, recovery and release tests. No production deployment by default.

The public/private Agora network and merchant/application boundary, including the actual Matrix source evidence and remaining gaps, are recorded in [AGORA-BOUNDARY.md](AGORA-BOUNDARY.md). A merchant starter does not implement its own room connection.

## Neutral offer preview (first refactor step)

The `offers` module now describes a fixed revision/variant, measure, price basis, integer minor-unit price, availability semantic and fulfillment intent. The pure preview refuses incompatible units and fulfillment types, overflow and fractional minor amounts lacking an explicit rounding policy. Nine tests cover chess goods, hotel nights, software seats, weighted food, custom production, mismatched semantics, revision pinning, invalid inputs and strict data conversion. This is a pricing preview only: no dates, real stock, reservations, license issuance, payment or dispatch. The existing synthetic order/Worker domain is retained until a deliberate compatibility migration; no duplicate live order store is introduced. The broader public vision is [Memphis + Agora ecosystem](https://github.com/elathoxu-crypto/memphis-fork/blob/docs/agora-ecosystem-vision-20261229/docs/plans/MEMPHIS-AGORA-ECOSYSTEM-VISION-2026-12-29.md).

## Durable neutral catalogue (schema v2)

The prototype now appends immutable typed offer revisions in the same SQLite application database. Each merchant/offer/variant has its own sequential revisions; an exact replay is accepted, a conflicting or skipped revision is refused. Reopening retains earlier prices and variants. The additive v1 fixture migration retains existing legacy rows and creates an empty neutral catalogue; it does not guess legacy offer semantics, activate a second live order ledger, or migrate real customer data. Read-only inspection refuses incompatible schema versions and now counts `offer_revisions` when assessing emptiness. The old demo order and worker path is explicitly legacy until the neutral order contract is integrated. Four new tests cover durable reopen, conflict/gap, merchant/variant separation, and synthetic v1 compatibility.

## Neutral Worker fixture v2

See [contracts/worker-v2.md](contracts/worker-v2.md). Five independent synthetic offer → Worker validation cases have passed across the two real local binaries. V1 remains supported. No second order ledger or live fulfillment.

## Neutral draft order (schema v3)

The same `quote` and `orders` ledger is used for neutral draft orders. An additive `quote_neutral_ref` binds the quote to an immutable offer revision via relational references; it is not a second order ledger. The draft stays `quoted` and does not reserve anything, charge money, enqueue a job or mark a result. The old demonstration payment API explicitly refuses neutral drafts. V1/V2 fixture migrations preserve legacy orders and do not infer missing semantics. Tests cover persistent draft/revision pinning, actor and tenant fixture separation, idempotency, legacy collision, and compatibility. The Worker validation fixture can be derived from an existing draft but is not a fulfillment receipt; production remains out of scope.

## Calendar-night availability preview

The [availability module](../src/availability.rs) models one synthetic resource per merchant, offer and variant. Supply its unavailable ranges to `NightCalendar::for_variant`. Each `NightRange` uses Gregorian dates in `YYYY-MM-DD` format and counts calendar nights from arrival (inclusive) to departure (exclusive). A stay from 2028-02-28 to 2028-03-02 spans three nights. Another stay can begin on 2028-03-02. Invalid dates, empty or reversed stays and overlapping fixture ranges are rejected.

`NightCalendar::preview` checks the requested dates against that snapshot and uses the supplied offer revision for exact pricing. A price revision shares the same calendar. The caller supplies all occupancy data. Previews leave the calendar unchanged and create no holds. Schema v3 still stores only the quantity of nights in a quote. Neither the draft nor a Worker v2 `validated_fixture` receipt establishes availability or confirms a booking.

## Durable synthetic night holds (schema v4)

`Store::open` upgrades compatible v1–v3 fixture databases in one transaction. It adds an empty `fixture_night_hold` table and a variant lookup index. Older drafts keep their quoted prices and have no inferred dates. Read-only `inspect-store` requires the current schema and performs no migration.

`Store::hold_fixture_nights` takes the merchant, demo actor, hold ID, draft order ID, arrival and departure. The draft must belong to that actor and quote exactly the requested number of calendar nights. The table references the same tenant and quote in both `orders` and `quote_neutral_ref`. The latter pins pricing to the original offer revision. One merchant, offer and variant share a single resource across all revisions.

The write transaction begins with `BEGIN IMMEDIATE` before checking the draft, replay key and overlapping dates. A checkout and another arrival may share a date. An exact retry returns the prior result, while changing dates or reusing the hold ID or draft for another stay fails. `Store::fixture_night_hold` reads the result after reopening. The pure preview still uses only the snapshot supplied by its caller.

## Releasing and expiring synthetic holds (schema v5)

`Store::open` adds creation, expiry and end times to the existing hold row. Migrated v4 holds keep their dates and have unknown creation times. They remain active until explicitly released, as do new holds created through `hold_fixture_nights`.

- Stay dates identify calendar nights from arrival up to, but excluding, departure.
- `Store::hold_fixture_nights_until` takes an additional absolute deadline in Unix seconds. A new deadline must be in the future. At or after that instant the room is available again, even if the database was closed. There is no default duration or cleanup job.
- `Store::release_fixture_night_hold` takes the merchant, demo actor and hold ID. Release before the deadline records `released` at the release time. At the deadline or later, expiry wins and records `expired` at the original deadline.
- Quote validity has no time limit in this prototype. Neither transition changes the pinned price or the `quoted` draft. No customer booking, payment, job or Worker action occurs.

Both terminal states are final. Repeating a release or replaying the exact original request returns the current state. Changing the deadline conflicts. A fresh attempt requires a new hold ID and draft. A successor records any overlapping expiries for that resource in the same transaction that claims the nights.

Read-only `inspect-store` counts all holds, including history, and reports active, released and expired counts as of the inspection time. Reads account for elapsed deadlines without writing. Run `cargo test --locked --offline --all-features --test night_holds` for restart, replay, migration, concurrency, rollback and CLI checks on synthetic databases.
