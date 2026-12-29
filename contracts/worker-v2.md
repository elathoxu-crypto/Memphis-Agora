# Neutral fulfillment fixture contract v2

V2 is a typed, deterministic **validation fixture**, not a dispatch or real fulfilment protocol. V1 `prepare_production` remains supported for the old synthetic demo. Neither schema establishes a merchant's identity, payment, stock, booking, license or permission.

Job fields: `version=2`, merchant, job_id, order_id, offer_id, variant_id, offer_revision (positive), quantity (positive integer), unit (item/gram/night/seat), kind (shipment/pickup/reservation/digital_delivery/custom_preparation). Unknown fields and mismatched units/kinds are rejected. The version and complete content are bound in a receipt with outcome `validated_fixture`; the identical receipt only confirms validation of the invented input, never real-world completion. The fixture has no command, destination, credentials, personal information or external provider fields.

The contract module `src/fulfillment_v2.rs` is byte-identical across the two repos. Do not separately change either copy without updating both and testing. Before production, evaluate an explicitly versioned shared contract crate or reviewed generated schema; do not create a new network protocol.

```sh
cargo build --locked --offline --example neutral_worker_fixture
# Using a locally built worker from its separate checkout:
target/debug/examples/neutral_worker_fixture chess | memphis-agora-worker
```

Other invented cases: hotel, software, food, custom. Cross-binary acceptance: all five produced a receipt equal to the exact input and identical on replay. The Agora example stores the offer in its existing in-memory store, records a neutral quote and draft in the existing quote/orders ledger, and derives the fixture job from that exact revision. It does not enqueue a job or record Worker completion. Authorization, real stock/capacity reservation, settlement and receipt application remain subsequent gates. No second order ledger is introduced.
