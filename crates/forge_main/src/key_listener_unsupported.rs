use forge_domain::MessageQueue;

/// Messages while the agent works need a Unix terminal, so there is never a
/// listener on this system.
pub enum KeyListener {}

impl KeyListener {
    /// Returns whether the user can write in the terminal of this program.
    pub fn is_supported() -> bool {
        false
    }

    /// Returns nothing.
    pub fn new(_messages: MessageQueue, _is_any_key: bool) -> Option<Self> {
        None
    }

    /// Never called, because there is no listener.
    pub async fn next_key(&mut self) -> char {
        match *self {}
    }

    /// Never called, because there is no listener.
    pub fn close_input(&self, _text: Option<String>) {
        match *self {}
    }
}
