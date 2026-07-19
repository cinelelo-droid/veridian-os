# V2C Dependency Audit

## Canonical Manifest Classification

**Classification: A** — Direct versioned serde/serde_json dependencies

## Decision

Preserve canonical manifest exactly. Cargo.lock may add closure.

## Lock Changes

New packages added (all trace-reachable):

| Package | Version | Relationship |
|---|---|---|
| veridian-trace | 0.1.0 | the crate itself |
| serde | 1.0.229 | direct dependency |
| serde_core | 1.0.229 | serde dependency |
| serde_derive | 1.0.229 | serde derive feature |
| serde_json | 1.0.150 | direct dependency |
| syn | 3.0.0 | serde_derive dependency |
| itoa | 1.0.18 | serde_json dependency |
| memchr | 2.8.3 | serde_json dependency |
| zmij | 1.0.23 | serde_core dependency |

## Verification

```
cargo tree -p veridian-trace
```

All packages confirmed transitively reachable from veridian-trace.

## No Unrelated Churn

No unrelated version/package changes in Cargo.lock.
