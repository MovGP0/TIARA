//! Independently constructed EDIF text shared by the codec and sheet mapper.
use std::fmt::Write as _;

pub const SIZES: [usize; 5] = [1, 3, 5, 9, 16];

/// A series resistor ladder with a capacitor at every tap. Route the
/// last tap through an enabled buffer. References and labels deliberately
/// differ from their EDIF identifiers.
pub fn ladder(stages: usize) -> Result<String, std::fmt::Error> {
    let mut text = String::from(
        r#"(edif Filter
(edifVersion 2 0 0) (edifLevel 0) (keywordMap (keywordLevel 0))
(library Parts (edifLevel 0) (technology (numberDefinition))
 (cell Passive (cellType GENERIC) (view V (viewType NETLIST)
  (interface (port P) (port N))))
 (cell Buffer (cellType GENERIC) (view V (viewType NETLIST)
  (interface (port Input) (port Output) (port (rename Enable "EN/OE"))
   (port Vss (property ImplicitPortClass (string "ground")))
   (port Vss (property ImplicitPortClass (string "ground")))))))
(library Sheet (edifLevel 0) (technology (numberDefinition))
 (cell Board (cellType GENERIC) (view V (viewType NETLIST)
  (interface (port Signal) (port Return) (port Control) (port Buffered))
  (contents (page Schematic
"#,
    );
    for stage in 1..=stages {
        for (prefix, value) in [("R", "2k"), ("C", "47nF")] {
            writeln!(
                text,
                r#"   (instance {prefix}{stage} (viewRef V (cellRef Passive (libraryRef Parts))) (property Value (string "{value}")))"#
            )?;
        }
    }
    text.push_str(
        r#"   (instance Driver (viewRef V (cellRef Buffer (libraryRef Parts))) (designator "U1"))
   (net Source (joined (portRef Signal) (portRef P (instanceRef R1))))
"#,
    );
    for stage in 1..=stages {
        write!(
            text,
            r#"   (net (rename Tap{stage} "{stage}") (joined (portRef N (instanceRef R{stage})) (portRef P (instanceRef C{stage}))"#
        )?;
        if stage == stages {
            text.push_str(" (portRef Input (instanceRef Driver))))\n");
        } else {
            writeln!(text, " (portRef P (instanceRef R{}))))", stage + 1)?;
        }
    }
    text.push_str("   (net Common (joined (portRef Return) (portRef Vss (instanceRef Driver))");
    for stage in 1..=stages {
        write!(text, " (portRef N (instanceRef C{stage}))")?;
    }
    text.push_str(
        "))
   (net ControlLine (joined (portRef Enable (instanceRef Driver)) (portRef Control)))
   (net OutputLine (joined (portRef Output (instanceRef Driver)) (portRef Buffered)))
 )))))
(design Filter (cellRef Board (libraryRef Sheet))))",
    );
    Ok(text)
}
