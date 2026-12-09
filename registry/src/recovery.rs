use super::{SYS_ERR_IPC_COPYOUT, SYS_ERR_IPC_TIMEOUT};

pub(crate) fn ipc_result(word: u64) -> Result<(), u64> {
    match word {
        u64::MAX | SYS_ERR_IPC_TIMEOUT | SYS_ERR_IPC_COPYOUT => Err(word),
        _ => Ok(()),
    }
}

pub(crate) fn next_request<T, E>(
    reply_result: Result<T, E>,
    receive: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    match reply_result {
        Ok(result) => Ok(result),
        Err(_) => receive(),
    }
}

#[cfg(test)]
mod tests {
    use super::{SYS_ERR_IPC_COPYOUT, SYS_ERR_IPC_TIMEOUT, ipc_result, next_request};
    use core::cell::Cell;

    #[test]
    fn receive_classifies_every_solo_ipc_error() {
        for error in [u64::MAX, SYS_ERR_IPC_TIMEOUT, SYS_ERR_IPC_COPYOUT] {
            assert_eq!(ipc_result(error), Err(error));
        }
        for request in [0, 1, 2, u64::MAX - 3] {
            assert_eq!(ipc_result(request), Ok(()));
        }
    }

    #[test]
    fn typed_reply_errors_rearm_once_and_typed_receive_errors_propagate() {
        for error in [u64::MAX, SYS_ERR_IPC_TIMEOUT, SYS_ERR_IPC_COPYOUT] {
            let calls = Cell::new(0);
            assert_eq!(
                next_request(ipc_result(error), || {
                    calls.set(calls.get() + 1);
                    ipc_result(0)
                }),
                Ok(())
            );
            assert_eq!(calls.get(), 1);
            assert_eq!(
                next_request(ipc_result(error), || ipc_result(error)),
                Err(error)
            );
        }
    }

    #[test]
    fn successful_reply_does_not_receive_again() {
        let called = Cell::new(false);
        assert_eq!(
            next_request(Ok(7), || {
                called.set(true);
                Err("unexpected receive")
            }),
            Ok(7)
        );
        assert!(!called.get());
    }

    #[test]
    fn failed_reply_rearms_and_returns_received_request() {
        let called = Cell::new(false);
        assert_eq!(
            next_request(Err("stale reply"), || {
                called.set(true);
                Ok(9)
            }),
            Ok(9)
        );
        assert!(called.get());
    }

    #[test]
    fn failed_rearm_receive_propagates_error() {
        let result = next_request::<(), _>(Err("stale reply"), || Err("receive failed"));
        assert_eq!(result, Err("receive failed"));
    }
}
