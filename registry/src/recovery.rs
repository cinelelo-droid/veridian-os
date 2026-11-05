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
    use super::next_request;
    use core::cell::Cell;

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
