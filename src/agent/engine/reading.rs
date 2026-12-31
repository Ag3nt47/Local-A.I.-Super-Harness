//! From a reply to a call: a block of code, or a tool call as JSON.
use super::{attempt::Form, Engine};
use crate::agent::{
    backend::{Backend, Reply},
    format::{self, Call, Fields},
    tools::CUT_OFF,
};
use serde_json::json;

impl Engine<'_> {
    /// The call a reply asks for, or a hint for the model on what was wrong.
    pub(super) fn parse(
        &mut self,
        reply: &Reply,
        fields: &[(&str, Fields)],
        form: &Form,
        focus: &[String],
        backend: &Backend,
    ) -> std::result::Result<Call, String> {
        if form.code {
            let known = |path: &str| self.kit.file(path, focus, &form.new).is_some();
            let (blocks, open) = format::parts_and_end(&reply.text, &known);
            let done = form.may_finish && blocks.is_empty() && reply.text.contains("DONE");
            let call = if done {
                Ok(Call {
                    tool: "done".into(),
                    args: serde_json::Map::new(),
                })
            } else if blocks.is_empty()
                && format::value(&reply.text).is_ok_and(|v| format::call(&v, fields).is_ok())
            {
                format::value(&reply.text)
                    .and_then(|v| format::call(&v, fields))
                    .map(|c| c.0)
                    .and_then(|call| {
                        let half = reply.cut && writes(&call);
                        (!half).then_some(call).ok_or(CUT_OFF.to_owned())
                    })
            } else if reply.cut && blocks.is_empty() {
                Err(CUT_OFF.into())
            } else if reply.cut && open {
                self.kit.from_cut(&blocks, focus, &form.new)
            } else {
                self.kit.from_blocks(&blocks, focus, &form.new)
            };
            return call.inspect_err(|hint| self.record.event("misread", json!({"hint":hint})));
        }
        let read = if reply.cut && format::value(&reply.text).is_err() {
            Err("The reply was too long and was cut off.\nMake a smaller edit.".to_owned())
        } else {
            format::value(&reply.text).and_then(|v| format::call(&v, fields))
        };
        match read {
            Ok((call, renamed)) => {
                if let Some((wrong, right)) = renamed {
                    let _ = self.memory.slip(
                        &backend.model,
                        &call.tool,
                        &format!("The field is {right}, not {wrong}."),
                    );
                }
                if reply.cut && writes(&call) {
                    return Err(
                        "The reply was too long and was cut off.\nMake a smaller edit.".into(),
                    );
                }
                Ok(call)
            }
            Err(hint) => {
                self.record.event("misread", json!({"hint":hint}));
                Err(hint)
            }
        }
    }
}

/// Whether a call writes text that may have lost its end.
fn writes(call: &Call) -> bool {
    matches!(call.tool.as_str(), "write_file" | "edit_file")
}
