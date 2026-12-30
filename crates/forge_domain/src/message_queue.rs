use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::Notify;

#[derive(Debug, Default)]
struct State {
    pending: VecDeque<String>,
    is_input_open: bool,
    is_closed: bool,
}

#[derive(Debug, Default)]
struct Shared {
    state: Mutex<State>,
    input_closed: Notify,
}

/// Messages that the user writes while the agent works. Clones share the same
/// messages.
///
/// The UI adds messages and the agent loop takes them. The queue is closed when
/// the turn ends. From then on no input can be opened, so that a key typed
/// later stays in the terminal for the next program.
#[derive(Debug, Clone, Default)]
pub struct MessageQueue(Arc<Shared>);

impl MessageQueue {
    /// Creates an empty queue
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Opens the input if the turn still takes messages and the user typed a
    /// key for it. The turn can't end between the read and the opening.
    ///
    /// # Arguments
    ///
    /// * `read` - Reads the key without waiting. It is not called when the
    ///   queue is closed.
    pub fn open_input<T>(&self, read: impl FnOnce() -> Option<T>) -> Option<T> {
        let mut state = self.state();
        if state.is_closed {
            return None;
        }
        let key = read()?;
        state.is_input_open = true;
        Some(key)
    }

    /// Closes the input and adds the text the user sent with it, if any.
    pub fn close_input(&self, text: Option<String>) {
        let mut state = self.state();
        state.pending.extend(text);
        state.is_input_open = false;
        drop(state);
        self.0.input_closed.notify_waiters();
    }

    /// Waits until no input is open.
    pub async fn wait_for_input(&self) {
        loop {
            // Created before the check, so that no notification is missed
            let closed = self.0.input_closed.notified();
            if !self.state().is_input_open {
                return;
            }
            closed.await;
        }
    }

    /// Returns the oldest message and keeps it in the queue.
    pub fn first(&self) -> Option<String> {
        self.state().pending.front().cloned()
    }

    /// Removes the oldest message, after it was delivered.
    pub fn remove_first(&self) {
        self.state().pending.pop_front();
    }

    /// Closes the queue if no message is pending and no input is open. Returns
    /// whether the queue is closed.
    pub fn close_if_empty(&self) -> bool {
        let mut state = self.state();
        state.is_closed |= state.pending.is_empty() && !state.is_input_open;
        state.is_closed
    }

    /// Closes the queue. Messages that were not delivered stay in it.
    pub fn close(&self) {
        self.state().is_closed = true;
    }

    /// Removes and returns all messages that were not delivered.
    pub fn take_all(&self) -> Vec<String> {
        self.state().pending.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_queue_with_a_message_or_an_open_input_does_not_close() {
        let fixture = MessageQueue::new();

        fixture.open_input(|| Some(':'));
        let with_input = fixture.close_if_empty();
        fixture.close_input(Some("first".to_string()));
        let with_message = fixture.close_if_empty();
        fixture.remove_first();
        let empty = fixture.close_if_empty();

        let actual = [with_input, with_message, empty];
        let expected = [false, false, true];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_closed_queue_does_not_read_a_key() {
        let fixture = MessageQueue::new();
        fixture.close();
        let mut is_read = false;

        let key = fixture.open_input(|| {
            is_read = true;
            Some(':')
        });

        let actual = (key, is_read);
        let expected = (None, false);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_messages_keep_their_order() {
        let fixture = MessageQueue::new();
        for text in ["first", "second", "third"] {
            fixture.close_input(Some(text.to_string()));
        }

        let first = fixture.first();
        fixture.remove_first();

        let actual = (first, fixture.take_all());
        let expected = (
            Some("first".to_string()),
            vec!["second".to_string(), "third".to_string()],
        );
        assert_eq!(actual, expected);
    }

    #[tokio::test(start_paused = true)]
    async fn test_wait_ends_when_the_input_closes() {
        let fixture = MessageQueue::new();
        fixture.open_input(|| Some(':'));
        let waiting = tokio::spawn({
            let queue = fixture.clone();
            async move { queue.wait_for_input().await }
        });

        tokio::time::sleep(Duration::from_secs(1)).await;
        let before = waiting.is_finished();
        fixture.close_input(None);
        waiting.await.unwrap();

        let actual = before;
        let expected = false;
        assert_eq!(actual, expected);
    }
}
