# Memphis-Agora (universal commerce starter, private prototype)

Standalone Rust universal commerce starter. DSMX is one reference use case, not the product definition. A new merchant must be able to start empty and add business-specific capability, e.g. chess goods, hotel capacity, software entitlements, food inventory or custom production. Memphis remains the standalone operator runtime; future public Agora discovery and Collective collaboration are kept separate from private commerce state. The prototype exports a typed, synthetic review projection for Collective; it does not implement a consensus engine, peer discovery or actual runtime integration. The financial/authorization boundary is not implemented. Do not run against real shop data.

## Start with an empty store

`memphis-agora init-empty /path/to/new.sqlite` creates an empty new fixture-compatible database. `inspect-store` reads the existing database without creating or changing it. No sample catalogue or providers are seeded; do not use demo commands on an intended real-store file. See [universal starter decisions and acceptance gates](docs/UNIVERSAL-STARTER.md). This is not a production installer.

## Demonstrated slice

Tenant-separated fixture catalogue and distinct synthetic Memphis DID references → pinned integer-minor-unit quote → one order per quote → simulated payment → atomically recorded local preparation job → independent worker receipt → persisted prepared status. Replay of the same payment/receipt does not add another job. All test data are invented, including DID fixture references from public RFC 8032 test keys through the existing Memphis codec (not real users). Actor and merchant are separate, and the fixture tests two actors in the same merchant. The embedded SQLite schema is for this prototype; an application/schema marker rejects unrelated existing databases. It is not a migration of DSMX data. The separate Memphis-Agora-Worker only produces a deterministic synthetic receipt.

```
cargo test --locked --offline
cargo build --locked --offline
```

Using the worker executable from its own checkout, in a disposable directory:

```
DB=$(mktemp -d)/demo.sqlite
memphis-agora prepare-demo "$DB" | memphis-agora-worker | memphis-agora accept-demo "$DB"
memphis-agora status "$DB" demo-a O-1
memphis-agora collective-review "$DB" demo-a O-1
```

Expected final state `prepared`; review is a private evidence proposal requiring operator review, not approval. The v1 local test fixture is documented in `contracts/worker-v1.md`. The actual existing Memphis interfaces and DID conventions to reuse are documented in `docs/MEMPHIS-INTEGRATION.md`. Neither binary accesses the Internet, the existing Memphis runtime, credentials, or the real shop. No production authorization or identity assertion should be inferred from caller-supplied tenant strings.

## Reference use case and migration plan

DSMX is one optional vertical reference. The reference DSMX Platform OpenAPI lists 193 paths; Worker lists nine. This slice is functional, not API parity. Future work: map real catalogue and fitment, configurable quoting and inventory, operator-approved changes, fulfillment/aftercare, accounting and customer data with review, and adapters; validate each against the original contracts on synthetic fixtures. A private application may use the established versioned Memphis tool manifest and Model D/Collective review interface only when supported and independently validated. Preserve one source of truth for orders; no second reputation or trust implementation. Do not publish business records to public chains. Before any service or live provider integration require separate operator authorization, reviewed contracts and independent acceptance.

The contract inventory and ordered acceptance gates are in [docs/REWRITE-MATRIX.md](docs/REWRITE-MATRIX.md). The optional `dsmx-example` feature contains the local fitment module; it separates evidence consistency from production approval and exposes only redacted check results, using invented fixtures.

The existing Memphis managed-app planner and execution functions were exercised against both fixed `doctor` and `catalogue-demo` actions in a disposable isolated directory with no provider credentials. Both exited 0; the catalogue output contains invented data only. This is native managed-app execution evidence, not live registration, verified actor forwarding, or production access.

Architecture decision: [Memphis Agora spaces vs. separate merchant applications](docs/AGORA-BOUNDARY.md). The core owns generic room communication when supported; the merchant app does not open a second connection. Matrix is a candidate, not a working integration yet.

## License

This project is licensed under the [Apache License 2.0](LICENSE). Third-party dependencies retain their respective licenses.
