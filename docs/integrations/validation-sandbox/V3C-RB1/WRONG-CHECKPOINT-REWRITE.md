# RB1 wrong-checkpoint rewrite

All 6/6 behaviorally material anchors discard the stale checkpoint and rederive target signatures, visibility, errors, replay branches, ordered writes and transaction boundaries from 7d459be. No old anchor is normative.

- `VfsServer::offer_delegated_handle_with_request`: old `1690` discarded; new `2660-2823` `fn offer_delegated_handle_with_request( &mut self, source_pid: ProcessId, source_handle: VfsHandle, target_pid: ProcessId, requested_rights: VfsRights, offer_request_id: u64, ) -> VfsResult<crate::security::HandleDeliveryId>`.
- `VfsServer::offer_moved_handle_with_request`: old `1690` discarded; new `2848-2959` `fn offer_moved_handle_with_request( &mut self, source_pid: ProcessId, source_handle: VfsHandle, target_pid: ProcessId, requested_rights: VfsRights, offer_request_id: u64, ) -> VfsResult<crate::security::HandleDeliveryId>`.
- `VfsServer::claim_handle_delivery`: old `1901` discarded; new `3266-3293` `pub(crate) fn claim_handle_delivery( &mut self, target_pid: ProcessId, delivery_id: crate::security::HandleDeliveryId, ) -> VfsResult<ClaimedHandleInfo>`.
- `VfsServer::replay_claimed_handle`: old `1850` discarded; new `3295-3366` `fn replay_claimed_handle( &self, target_pid: ProcessId, delivery_id: crate::security::HandleDeliveryId, ) -> VfsResult<ClaimedHandleInfo>`.
- `VfsServer::claim_copied_handle`: old `1901` discarded; new `3368-3490` `fn claim_copied_handle( &mut self, target_pid: ProcessId, delivery_id: crate::security::HandleDeliveryId, ) -> VfsResult<ClaimedHandleInfo>`.
- `VfsServer::claim_moved_handle`: old `1901` discarded; new `3492-3610` `fn claim_moved_handle( &mut self, target_pid: ProcessId, delivery_id: crate::security::HandleDeliveryId, ) -> VfsResult<ClaimedHandleInfo>`.
