use super::super::super::{High, Low, PulseLevel, Recorder};
use super::super::{Driver, Network, Signal, Transition, hierarchy, run_network};
use crate::hdl::Language;
use tiara_circuit::{
    device_catalogue::Symbol,
    macro_interface::{Interface, PinBinding},
    schematic_document::{Document, Point, Sheet, WireKind},
};

const VHDL: &str = "library ieee; use ieee.std_logic_1164.all;
entity Shift is port(clk,rst,d:in std_logic; q:out std_logic_vector(1 downto 0)); end;
architecture rtl of Shift is begin
process(clk,rst) begin
if rst='1' then
  q <= \"00\";
elsif rising_edge(clk) then
  q <= q(0) & d;
end if;
end process; end;";

const VERILOG: &str = "module Shift(input clk,rst,d,output reg [1:0] q);
always @(posedge clk or posedge rst) begin
if (rst)
  q <= 2'b00;
else
  q <= {q[0],d};
end
endmodule";

fn pair(language: Language, source: &str) -> Result<Document, String> {
    let ports = language.compile(source)?.ports;
    let interface = Interface {
        name: "Shift".into(),
        source: language.embed("Shift".into(), source.into()),
        terminals: ports.into_iter().map(|p| p.name).collect(),
        pins: ["HighBit", "LowBit", "Clock", "Reset", "Data"]
            .into_iter()
            .zip([3, 4, 0, 1, 2])
            .map(|(name, terminal)| PinBinding {
                name: name.into(),
                terminal,
            })
            .collect(),
        layout: Some([0, 2, 0, 3]),
        library: None,
        device: None,
    };
    let Symbol::Block(block) = interface.symbol() else {
        return Err("Missing block".into());
    };
    let body = Document::default().with_macro_interface(interface)?;
    let mut sheet = Sheet::default();
    for y in [10, 40] {
        sheet.place_macro(body.clone(), block.drawing()?.pins, Point::new(30, y))?;
        let pins = sheet.document().parts().last().unwrap().joins();
        for at in pins {
            sheet.draw_wire(
                at,
                at.moved(if at.x < 30 { -4 } else { 4 }, 0),
                WireKind::Wire,
            );
        }
    }
    Ok(sheet.project_document())
}

fn driven(net: u32, edges: &[(u64, PulseLevel)]) -> Result<Driver, String> {
    Driver::new(
        Signal {
            net,
            edges: edges
                .iter()
                .map(|&(at_ps, level)| Transition { at_ps, level })
                .collect(),
        },
        0,
        None,
    )
}

#[test]
fn hdl_debug_two_shift_instances_sample_old_bits_and_keep_independent_state()
-> Result<(), Box<dyn std::error::Error>> {
    for (language, source) in [(Language::Verilog, VERILOG), (Language::Vhdl, VHDL)] {
        let doc = pair(language, source)?;
        let (scopes, last) = hierarchy::scopes(&doc)?;
        let mut network = Network::default();
        let mut recorder = Recorder::new(30, true);
        let outputs = super::instantiate(&mut network, &scopes, last, true, Some(&mut recorder))?;
        assert_eq!(outputs.labels.len(), 4);
        let mut pins = Vec::new();
        for (index, part) in doc.parts().iter().enumerate() {
            let net = |name| scopes[0].connections.net(part, name);
            let d = if index == 0 { High } else { Low };
            let second = if index == 0 { Low } else { High };
            network.sources.extend([
                driven(
                    net("Clock")?,
                    &[(0, Low), (10, High), (15, Low), (20, High)],
                )?,
                driven(net("Reset")?, &[(0, High), (5, Low), (25, High)])?,
                driven(net("Data")?, &[(0, d), (13, second)])?,
            ]);
            pins.push((net("HighBit")?, net("LowBit")?));
        }
        let (waves, _) = run_network(
            &network.gates,
            &network.registers,
            &network.counters,
            network.sources,
            30,
            None,
            Some(&mut recorder),
        )?;
        let wave = |net| {
            waves[&net]
                .iter()
                .map(|t| (t.at_ps, t.level))
                .collect::<Vec<_>>()
        };
        assert_eq!(wave(pins[0].0), [(0, Low), (20, High), (25, Low)]);
        assert_eq!(wave(pins[0].1), [(0, Low), (10, High), (20, Low)]);
        assert_eq!(wave(pins[1].0), [(0, Low)]);
        assert_eq!(wave(pins[1].1), [(0, Low), (20, High), (25, Low)]);
        let trace = serde_json::to_value(recorder.finish()?.ok_or("missing trace")?)?;
        let events = trace["events"].as_array().ok_or("events")?;
        assert_eq!(events.len(), 16);
        for batch in events.as_chunks::<4>().0 {
            for event in batch {
                assert_eq!(event["cursor"], batch[0]["cursor"]);
                let module = usize::try_from(event["module"].as_u64().ok_or("module")?)?;
                let statement = usize::try_from(event["statement"].as_u64().ok_or("statement")?)?;
                let line = usize::try_from(
                    trace["modules"][module]["statements"][statement]["line"]
                        .as_u64()
                        .ok_or("line")?,
                )?;
                let code = source.lines().nth(line - 1).unwrap();
                let reset = matches!(event["timePs"].as_u64(), Some(0 | 25));
                assert_eq!(code.contains("00"), reset, "{code}");
            }
        }
    }
    Ok(())
}
