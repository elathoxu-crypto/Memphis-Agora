# Synthetic worker contract v1

One UTF-8 JSON object (max 64 KiB). Accept only fields below, `version=1`, ASCII identifiers up to 64 characters. `kind=prepare_production` is a synthetic fixed operation, never a command. Worker returns an equivalent receipt with `outcome=prepared` (not real-world evidence or production authorization).

Job:
```json
{"version":1,"tenant":"demo-a","job_id":"O-1","order_id":"O-1","kind":"prepare_production"}
```

Receipt:
```json
{"version":1,"tenant":"demo-a","job_id":"O-1","order_id":"O-1","kind":"prepare_production","outcome":"prepared"}
```

Platform persists a matching receipt once for an existing paid synthetic order; repeats return the persisted state. Future authenticated transport, lease, provenance and approval are explicitly deferred. For Collective integration the read-only projection is `version`, `application`, `tenant`, `subject_id`, `kind`, `evidence_state`, `requires_operator_review`; it is intended only for the private tenant/operator, not the public marketplace. This is a proposed adapter contract, not an installed Memphis capability.
