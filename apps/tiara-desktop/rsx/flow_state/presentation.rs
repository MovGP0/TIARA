use super::{Action, Block, Chart, FlowSession, Kind, PALETTE};
use serde_json::{Value, json};

impl Chart {
    fn component(&self) -> String {
        self.link.as_ref().map_or_else(String::new, |link| {
            if link.component.is_empty() {
                format!("MCU #{}", link.id)
            } else {
                link.component.clone()
            }
        })
    }

    pub(super) fn reselect(&self) -> String {
        format!(
            "Select {} in its schematic to apply changes, or save a copy.",
            self.component()
        )
    }

    fn prompt(&self, action: &Action, can_apply: bool) -> String {
        if !can_apply {
            return format!(
                "Cancel to return to the chart and save a copy, or discard the changes to {}.",
                self.component()
            );
        }
        let next = match action {
            Action::Open { .. } => "opening another file",
            Action::OpenMcu { .. } => "opening the selected MCU chart",
            Action::New { .. } => "creating a new chart",
            _ => "closing",
        };
        if self.link.is_some() {
            format!(
                "Apply changes to {} before {next}? Save the schematic afterward to keep your changes.",
                self.component()
            )
        } else {
            format!("Save changes to {} before {next}?", self.name)
        }
    }

    fn inspector(&self, block: &Block, state: &FlowSession) -> Value {
        let options: Vec<_> = self
            .blocks
            .iter()
            .map(|b| {
                json!({
                    "id":b.id,"kind":b.kind,"description":b.description()
                })
            })
            .collect();
        let outputs: Vec<_> = self
            .connections
            .iter()
            .filter(|edge| edge["source"].as_u64() == Some(block.id))
            .map(|edge| json!({"branch":edge["branch"],"destination":edge["destination"]}))
            .collect();
        json!({
            "id":block.id,"kind":block.kind,"label":block.label,
            "title":block.kind.name(),"spec":block.spec.as_ref().map(|spec|spec.kind),
            "saved":block.fields(),"draft":state.draft,
            "busy":!state.queue.is_empty(),"propertiesOnly":self.version==Some(111),
            "target":self.target,"blocks":options,"outputs":outputs,
        })
    }
}

impl FlowSession {
    pub(super) fn presentation(&self, can_apply: bool) -> Value {
        let chart = &self.chart;
        let properties_only = chart.version == Some(111);
        let busy = !self.queue.is_empty();
        let draft = self.draft.is_some();
        let component = chart.component();
        let label = if chart.link.is_none() {
            "Save".to_owned()
        } else {
            format!("Apply to {component}")
        };
        let reselect = if can_apply {
            String::new()
        } else {
            chart.reselect()
        };
        let blocks:Vec<_>=chart.blocks.iter().map(|block|json!({
            "id":block.id,"kind":block.kind,"x":block.x,"y":block.y,
            "paths":block.paths,"caption":block.caption(),"description":block.description(),"label":block.user_label,
        })).collect();
        json!({
            "editor":{
                "busy":busy,"draft":draft,"propertiesOnly":properties_only,"canApply":can_apply,
                "canUndo":chart.can_undo,"canRedo":chart.can_redo,"notice":chart.notice,"problem":chart.problem,
                "saveLabel":label,"reselect":reselect,"component":component,"link":chart.link,
                "blockCount":chart.blocks.len(),"connectionCount":chart.connections.len(),
                "target":chart.target,"place":self.place,"blocks":PALETTE.map(Kind::placement),"error":self.error,
            },
            "diagram":{
                "selected":self.selected,"locked":busy||draft,"movable":!properties_only,
                "place":self.place.filter(|_|!properties_only).map(Kind::placement),
                "connections":chart.connections,"blocks":blocks,
            },
            "inspector":self.selected().map(|b|chart.inspector(b,self)),
            "code":{"block":self.selected,"disabled":busy||draft,"generated":chart.generated,"problem":chart.problem},
            "prompt":self.prompt.as_ref().map(|action|chart.prompt(action,can_apply)),
        })
    }
}
