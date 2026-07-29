# RB1 line-drift reconciliation

All 6/6 line-drift anchors pass exact owner, symbol, signature, pinned body-marker and semantic-role checks. Only target 7d459be spans and digests are active.

- `VfsServer::handle_offer_handle`: `4750` -> `4915-4956`; signature and behavior PASS.
- `VfsServer::handle_claim_handle`: `4830` -> `4958-4982`; signature and behavior PASS.
- `VfsServer::process_security`: `2192` -> `2220-2222`; signature and behavior PASS.
- `ProcessSecurityMap::context_table`: `862` -> `905-907`; signature and behavior PASS.
- `VfsServer::process_security_mut`: `2196` -> `2224-2226`; signature and behavior PASS.
- `ProcessSecurityMap::binding_table_mut`: `868` -> `917-919`; signature and behavior PASS.
