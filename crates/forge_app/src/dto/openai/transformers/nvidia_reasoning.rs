use forge_domain::Transformer;

use super::set_reasoning_effort::is_reasoning_off;
use crate::dto::openai::{ChatTemplateKwargs, Request};

/// Transformer that turns thinking off for models of NVIDIA that read the
/// switch from the arguments of the chat template.
///
/// If the reasoning config turns thinking off, `chat_template_kwargs` is set
/// and the reasoning config is removed, so that no effort is sent. Other
/// configs are left as they are.
pub struct SetNvidiaThinkingOff;

impl Transformer for SetNvidiaThinkingOff {
    type Value = Request;

    fn transform(&mut self, mut request: Self::Value) -> Self::Value {
        if is_reasoning_off(&request) {
            request.reasoning = None;
            request.chat_template_kwargs = Some(ChatTemplateKwargs { enable_thinking: false });
        }

        request
    }
}
