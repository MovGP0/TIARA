use super::{Fields, Panel, Reply, Stream, error, same_target, target};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

fn same_mode(a: &JsValue, b: &JsValue) -> bool {
    a.field("type") == b.field("type")
        && (a.field("type") != "digital"
            || (a.field("endSeconds") == b.field("endSeconds")
                && a.field("ideal") == b.field("ideal")))
}

impl Stream {
    pub(super) async fn configure(self: Rc<Self>) {
        loop {
            let version = self.generation.get();
            let next = self.state.borrow_mut().queue.pop_front();
            let outcome = if let Some(press) = next {
                self.apply(&press).await;
                Ok(())
            } else {
                self.reconcile(version).await
            };
            if let Err(reason) = outcome {
                let pending = std::mem::take(&mut self.state.borrow_mut().queue);
                for key in pending {
                    let _ = key.reject.call1(&JsValue::UNDEFINED, &reason);
                }
                self.recover(version, &reason).await;
                if version == self.generation.get() {
                    break;
                }
            } else if version == self.generation.get() && self.state.borrow().queue.is_empty() {
                if !self.state.borrow().panels.is_empty() {
                    let stream = self.clone();
                    spawn_local(async move {
                        stream.read(version).await;
                    });
                }
                break;
            }
        }
        self.configuring.set(false);
        if self.state.borrow().panels.is_empty() {
            let _ = self.released.call0(&JsValue::UNDEFINED);
        }
    }

    async fn stop(&self) -> Reply<()> {
        let status = self.status();
        if status.field("session").is_truthy() {
            self.command(&record!("type": "stop", "target": target(&status)?))
                .await?;
        }
        let mut state = self.state.borrow_mut();
        state.status = JsValue::NULL;
        state.bindings.clear();
        Ok(())
    }

    async fn start(&self, mode: JsValue) -> Reply<()> {
        let result = self
            .command(&record!("type": "status", "owner": &self.owner))
            .await?;
        let status = result.field("status");
        if status.field("session").is_truthy() {
            self.state.borrow_mut().status = JsValue::NULL;
            return Err(error(
                "A different instrument session is already running on this circuit.",
            ));
        }
        self.command(&record!("type":"start", "owner": &self.owner, "mode":mode,
            "revision":status.field("revision")))
            .await?;
        Ok(())
    }

    async fn refresh(&self) -> Reply<()> {
        let result = JsFuture::from(self.query()?).await?;
        let status = result.field("status");
        let session = status.field("session");
        if result.field("type") != "status"
            || status.field("owner") != self.owner
            || (session.is_truthy() && session != self.status().field("session"))
        {
            return Err(error("The instrument owner changed."));
        }
        let mut state = self.state.borrow_mut();
        state.status = status;
        if session.is_falsy() {
            state.bindings.clear();
        }
        Ok(())
    }

    async fn reconcile(&self, version: u32) -> Reply<()> {
        let panels = self.state.borrow().panels.clone();
        let Some(first) = panels.first() else {
            return self.stop().await;
        };
        let dc = panels
            .iter()
            .any(|panel| panel.settings.field("power").is_truthy());
        if !dc {
            self.paused.set(false);
        }
        for panel in &panels {
            let initial = panel.settings.field("meter").field("initial");
            if matches!(initial.text("mode").as_str(), "dcVolts" | "dcAmperes") {
                panel
                    .settings
                    .put("mode", record!("type":if dc {"dc"} else {"waveform"}));
            }
        }
        if self.status().field("session").is_truthy() && self.check_revision.replace(false) {
            self.refresh().await?;
        }
        let status = self.status();
        if status.field("session").is_truthy()
            && !panels
                .iter()
                .any(|p| same_mode(&status.field("mode"), &p.settings.field("mode")))
        {
            self.stop().await?;
        }
        if version != self.generation.get() {
            return Ok(());
        }
        if self.status().field("session").is_falsy() {
            self.start(first.settings.field("mode")).await?;
        }
        let previous = self.state.borrow().bindings.clone();
        for binding in previous {
            if version != self.generation.get() {
                return Ok(());
            }
            let status = self.status();
            if !self
                .panel(&binding.key)
                .is_some_and(|p| same_mode(&status.field("mode"), &p.settings.field("mode")))
            {
                self.command(&record!("type":"remove", "target":target(&status)?, "instance":binding.instance)).await?;
                self.state
                    .borrow_mut()
                    .bindings
                    .retain(|b| b.key != binding.key);
            }
        }
        for panel in &panels {
            if version != self.generation.get() {
                break;
            }
            self.rebind(panel, &panels, version).await?;
        }
        Ok(())
    }

    async fn rebind(&self, panel: &Panel, panels: &[Rc<Panel>], version: u32) -> Reply<()> {
        let settings = &panel.settings;
        let mode = settings.field("mode");
        let status = self.status();
        if !same_mode(&status.field("mode"), &mode) {
            let message = if status.field("mode").field("type") == "impedance" && panel.quick() {
                "Close or stop the impedance and LCR panels to measure voltage or current."
            } else if mode.field("type") == "impedance" && panels.iter().any(|p| p.quick()) {
                "Close the voltage and current panels before an impedance test."
            } else {
                "Close instruments using another simulation mode on this circuit."
            };
            return panel.publish(&record!("state":"error","message":message));
        }
        let passive = settings.field("meter").is_truthy() && mode.field("type") == "impedance";
        let ports = status.items("ports");
        let channels = settings.items("channels");
        let unsupported = channels.iter().any(|channel| {
            let mut kind = channel.field("port").field("type");
            if passive && kind == "voltage" {
                kind = "impedance".into();
            }
            !ports.includes(&kind, 0)
        });
        let active = if unsupported || settings.field("paused").is_truthy() {
            js_sys::Array::new()
        } else {
            channels
        };
        if let Err(reason) = self.bind(panel, &active, &status).await {
            if version != self.generation.get() {
                return Ok(());
            }
            if panels.len() == 1 {
                return Err(reason);
            }
            // Conflicting drives do not interrupt another accepted panel.
            let current = JsFuture::from(self.query()?).await?;
            if version != self.generation.get() {
                return Ok(());
            }
            if current.field("type") != "status"
                || !same_target(&current.field("status"), &self.status())
            {
                return Err(reason);
            }
            panel.rejected.set(true);
            return panel.publish(&record!("state":"error","message":self.message(&reason)));
        }
        panel.rejected.set(unsupported);
        if unsupported && version == self.generation.get() {
            panel.publish(&record!("state":"error","message":"Unsupported instrument channel or simulation mode."))?;
        }
        Ok(())
    }

    pub(super) async fn recover(self: &Rc<Self>, version: u32, reason: &JsValue) {
        if version != self.generation.get() || self.state.borrow().panels.is_empty() {
            return;
        }
        let status = self.status();
        if status.field("session").is_truthy()
            && let Ok(query) = self.query()
        {
            let reply = JsFuture::from(query).await.unwrap_or_default();
            if version != self.generation.get() {
                return;
            }
            let current = reply.field("status");
            if reply.field("type") == "status"
                && current.field("owner") == self.owner
                && current.field("session").is_null()
                && current.field("revision") != status.field("revision")
            {
                self.state.borrow_mut().status = JsValue::NULL;
                self.state.borrow_mut().bindings.clear();
                self.broadcast(&record!("state":"connecting"));
                self.changed();
                return;
            }
        }
        self.broadcast(&record!("state":"error","message":self.message(reason)));
    }

    fn broadcast(&self, view: &JsValue) {
        let panels = self.state.borrow().panels.clone();
        for panel in panels.iter().filter(|p| p.connected()) {
            let _ = panel.publish(view);
        }
    }
}
