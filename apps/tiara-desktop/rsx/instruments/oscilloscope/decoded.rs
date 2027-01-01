use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decoded {
    pub(crate) start_seconds: f64,
    pub(crate) end_seconds: f64,
    kind: String,
    id: Option<u64>,
    extended: bool,
    value: Option<u64>,
    bytes: Vec<u64>,
    ack: Option<bool>,
    pub(crate) error: Option<String>,
}

impl Decoded {
    pub(crate) fn describe(&self, radix: &str) -> String {
        let show = |n: u64| match radix {
            "hex" => format!("{n:X}"),
            "binary" => format!("{n:b}"),
            _ => n.to_string(),
        };
        let mut words = Vec::new();
        if !self.kind.is_empty() {
            words.push(self.kind.clone());
        }
        if let Some(id) = self.id {
            words.push(if self.extended {
                "Ext".to_owned()
            } else {
                "ID".to_owned()
            });
            words.push(show(id));
        }
        if self.bytes.is_empty() {
            words.extend(self.value.map(show));
        } else {
            words.extend(self.bytes.iter().copied().map(show));
        }
        if let Some(ack) = self.ack {
            words.push(if ack {
                "ACK".to_owned()
            } else {
                "NACK".to_owned()
            });
        }
        if let Some(error) = self.error.as_ref().filter(|s| !s.is_empty()) {
            words.push(error.clone());
        }
        words.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::Decoded;

    #[test]
    fn description_prefers_bytes_and_preserves_flags() {
        let mut event = Decoded {
            start_seconds: 0.0,
            end_seconds: 1.0,
            kind: "Data".into(),
            id: Some(26),
            extended: true,
            value: Some(7),
            bytes: vec![10, 255],
            ack: Some(false),
            error: Some("Parity".into()),
        };
        assert!(event.start_seconds < event.end_seconds);
        assert_eq!(event.describe("hex"), "Data Ext 1A A FF NACK Parity");
        event.bytes.clear();
        event.extended = false;
        event.ack = Some(true);
        event.error = None;
        assert_eq!(event.describe("binary"), "Data ID 11010 111 ACK");
        event.id = None;
        event.ack = None;
        assert_eq!(event.describe("decimal"), "Data 7");
    }
}
