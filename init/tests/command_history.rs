#[path = "../src/command_history.rs"]
mod command_history;

use command_history::{CommandHistory, HISTORY_COMMAND_CAPACITY, HISTORY_SLOTS};

#[test]
fn history_ignores_empty_and_consecutive_duplicates() {
    let mut history = CommandHistory::new();
    history.push(b" \t\r\n");
    assert!(history.is_empty());
    history.push(b" help ");
    history.push(b"help");
    assert_eq!(history.len(), 1);
    assert_eq!(history.get(0), Some(b"help".as_slice()));
}

#[test]
fn history_returns_newest_first_and_wraps() {
    let mut history = CommandHistory::new();
    for index in 0..HISTORY_SLOTS + 3 {
        history.push(format!("cmd{index}").as_bytes());
    }
    assert_eq!(history.len(), HISTORY_SLOTS);
    for reverse_index in 0..HISTORY_SLOTS {
        let expected = format!("cmd{}", HISTORY_SLOTS + 2 - reverse_index);
        assert_eq!(history.get(reverse_index), Some(expected.as_bytes()));
    }
    assert!(history.get(HISTORY_SLOTS).is_none());
}

#[test]
fn history_truncates_oversized_commands_without_corrupting_order() {
    let mut history = CommandHistory::new();
    history.push(&[b'x'; HISTORY_COMMAND_CAPACITY + 20]);
    history.push(b"ps");
    assert_eq!(history.get(0), Some(b"ps".as_slice()));
    assert_eq!(history.get(1).unwrap().len(), HISTORY_COMMAND_CAPACITY);
    assert!(history.get(1).unwrap().iter().all(|byte| *byte == b'x'));
}
