# Delivery receipt lifecycle

The lifecycle is source-defined, not inferred from the model. Copy
cancellation removes the receipt during `commit_prepared_cancellation`;
Copy target acknowledgement removes every Claimed Copy receipt. Move
receipts remain until both acknowledgement flags are true, except that a
Cancelled Move receipt is removed by `cleanup_terminal_receipts` when the
source pid is cleaned up.

Therefore D3 MUST expose the receipt before any deletion that the model needs
to compare. It MUST NOT promise post-cleanup visibility for a record that the
live cleanup routine has deleted. A permanent terminal record requirement is
classified `BLOCKED-ON-D3-OBSERVATION-HOOK`, not silently treated as live
state. HandleDeliveryId is monotonic and consumed at allocation; retirement
means the mapping is removed at the source-defined deletion point and the id
is never reused.

The 11 exact state/ACK/cleanup rows are in
`DELIVERY-RECEIPT-LIFECYCLE.tsv`.
