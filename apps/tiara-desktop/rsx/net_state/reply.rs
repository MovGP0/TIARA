use super::{
    NetlistSession,
    command::{Kind, NetlistCommand},
    field, flag, num, put, same, selected, tables,
};
use js_sys::{Function, Object};
use wasm_bindgen::prelude::*;

pub(super) fn revision(reply: &JsValue, info: &JsValue) -> bool {
    reply.is_object()
        && same(reply, info, &["fileName", "session", "generation"])
        && field(reply, "revision") == JsValue::from_f64(num(info, "revision") + 1.0)
}

impl NetlistCommand {
    fn validate(&self, editor: &NetlistSession, reply: &JsValue) -> Result<(), JsError> {
        let current = || self.sequence == editor.sequence && revision(reply, &editor.info());
        if self.kind == Kind::BeginParameters {
            let parameters = field(reply, "parameters");
            if !current()
                || !flag(&parameters, "session")
                || field(&field(&parameters, "rows"), "length") != JsValue::from_f64(45.0)
                || field(reply, "text") != field(&editor.info(), "text")
            {
                return Err(JsError::new(
                    "The Set Parameters dialog does not belong to this editor revision.",
                ));
            }
        }
        if self.kind.validates()
            && (!current()
                || !flag(reply, "compilation")
                || !same(reply, &self.command, &["text", "generation"]))
        {
            let name = match self.kind {
                Kind::Erc => "ERC",
                Kind::Compile => "compile",
                kind => kind.mode(),
            };
            return Err(JsError::new(&format!(
                "The {name} result does not belong to this editor revision."
            )));
        }
        Ok(())
    }

    fn range(&self, reply: &JsValue, failed: bool) -> JsValue {
        if failed {
            return field(reply, "selection");
        }
        if self.kind.keeps_selection() {
            return if same(&self.preserved, reply, &["text", "generation"]) {
                field(&self.preserved, "selection")
            } else {
                JsValue::NULL
            };
        }
        if self.kind == Kind::Copy
            || (self.kind == Kind::Paste && field(reply, "pasteAvailable").as_bool() == Some(false))
            || (self.kind == Kind::SearchAgain
                && field(&field(reply, "search"), "outcome").is_null())
        {
            return field(&field(&self.command, "source"), "selection");
        }
        match self.kind {
            Kind::Undo
            | Kind::Cut
            | Kind::Paste
            | Kind::Delete
            | Kind::SelectAll
            | Kind::Find
            | Kind::SearchAgain
            | Kind::FindReplacement
            | Kind::Replace => field(reply, "selection"),
            _ => JsValue::NULL,
        }
    }

    fn reports(
        &self,
        change: &Object,
        reply: &JsValue,
        failed: bool,
        locate: &Function,
    ) -> Result<(), JsValue> {
        let compilation = field(reply, "compilation");
        let voltages = field(&compilation, "voltages");
        let ac = field(&compilation, "ac");
        let transfer = field(&compilation, "transfer");
        if !failed && self.kind == Kind::Erc {
            if transfer.is_truthy()
                || voltages.is_truthy()
                || ac.is_truthy()
                || !flag(&compilation, "success")
                || !flag(&compilation, "message")
            {
                return Err(JsError::new("The ERC result is incomplete.").into());
            }
            let findings = locate.call2(
                &JsValue::UNDEFINED,
                &field(reply, "text"),
                &field(&compilation, "findings"),
            )?;
            put(change, "findings", findings);
        }
        if !failed && self.kind.sweep() {
            if voltages.is_truthy()
                || ac.is_truthy()
                || (self.kind == Kind::Analyze && !flag(&compilation, "success"))
                || !tables::sweep(self, &transfer)
            {
                let error = match self.kind {
                    Kind::Transient => "The transient result is incomplete.",
                    Kind::Temperature => "The temperature sweep response is incomplete.",
                    Kind::AcTransfer => "The AC sweep response is incomplete.",
                    Kind::DcTransfer => "The DC sweep response is incomplete.",
                    Kind::Noise => "The noise analysis result is incomplete.",
                    _ => "The result does not match the selected analysis.",
                };
                return Err(JsError::new(error).into());
            }
            put(change, "transfer", transfer);
        } else if self.kind == Kind::Analyze {
            put(change, "transfer", JsValue::NULL);
        }
        if self.kind.nodal() {
            if !failed && !tables::nodal(self, &ac, &voltages) {
                return Err(JsError::new(&format!(
                    "The {} solution is incomplete.",
                    self.kind.mode()
                ))
                .into());
            }
            put(
                change,
                "voltages",
                if failed { JsValue::NULL } else { voltages },
            );
            put(
                change,
                "ac",
                if failed || !ac.is_truthy() {
                    JsValue::NULL
                } else {
                    ac
                },
            );
        }
        Ok(())
    }
}

#[wasm_bindgen]
impl NetlistSession {
    pub fn accept(
        &mut self,
        job: &NetlistCommand,
        reply: &JsValue,
        locate: &Function,
    ) -> Result<(), JsValue> {
        job.validate(self, reply)?;
        if reply.is_null() {
            self.update("closed", true);
            return Ok(());
        }
        let change = Object::new();
        put(&change, "info", reply);
        let compilation = field(reply, "compilation");
        let failed =
            job.kind.validates() && field(&compilation, "success").as_bool() == Some(false);
        job.reports(&change, reply, failed, locate)?;
        // A previous edit advances the native revision but must never rewind a newer draft.
        if self.sequence == job.sequence {
            let text = field(reply, "text");
            let range = job.range(reply, failed);
            let previous = field(&self.snapshot, "selected");
            put(&change, "body", &text);
            if range.is_object() {
                put(&change, "restoredSelection", &range);
                put(&change, "selected", selected(&text, reply, &range));
            } else if !same(&previous, reply, &["text", "generation"]) {
                put(&change, "selected", JsValue::NULL);
            }
        }
        let error = if failed {
            field(&compilation, "message")
        } else {
            field(reply, "fileError")
        };
        put(
            &change,
            "error",
            if error.is_truthy() {
                error
            } else {
                JsValue::from_str("")
            },
        );
        let file = matches!(job.kind, Kind::Save | Kind::SaveAs | Kind::ReadOpen);
        let outcome = field(reply, "fileOutcome");
        if job.kind == Kind::CancelQuestion
            || (file && (outcome == "cancelled" || outcome == "failed"))
        {
            put(&change, "exitRequested", false);
        }
        self.publish(&change);
        Ok(())
    }
}
