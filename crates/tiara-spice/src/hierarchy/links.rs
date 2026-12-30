//! Remap every auxiliary node and controlling component in one place.
//! New element kinds must explicitly describe their references.
use crate::{Element, Error, Switch, SwitchControl, TransmissionLine};

pub(super) fn remap<'a: 'b, 'b>(
    element: &Element<'a>,
    mut node: impl FnMut(&'a str) -> Result<&'b str, Error>,
    branch: impl Fn(&'a str) -> Result<&'b str, Error>,
) -> Result<Element<'b>, Error> {
    use Element::{Bipolar, Cccs, Ccvs, DistributedLine, Jfet, Line, Mos1, Vccs, Vcvs};
    Ok(match *element {
        Element::Switch(sw) => {
            let control = match sw.control {
                SwitchControl::Voltage(p, n) => SwitchControl::Voltage(node(p)?, node(n)?),
                SwitchControl::Current(name) => SwitchControl::Current(branch(name)?),
            };
            Element::Switch(Switch { control, ..sw })
        }
        Bipolar(base, model) => Bipolar(node(base)?, model),
        Jfet(gate, model) => Jfet(node(gate)?, model),
        Mos1(gate, bulk, model) => Mos1(node(gate)?, node(bulk)?, model),
        Element::Mos2(gate, bulk, model) => Element::Mos2(node(gate)?, node(bulk)?, model),
        Element::Mos3(gate, bulk, model) => Element::Mos3(node(gate)?, node(bulk)?, model),
        Line(line) => Line(TransmissionLine {
            far: [node(line.far[0])?, node(line.far[1])?],
            ..line
        }),
        DistributedLine([p, n], model) => DistributedLine([node(p)?, node(n)?], model),
        Vcvs(p, n, gain) => Vcvs(node(p)?, node(n)?, gain),
        Element::Transformer(p, n, ratio) => Element::Transformer(node(p)?, node(n)?, ratio),
        Vccs(p, n, gain) => Vccs(node(p)?, node(n)?, gain),
        Cccs(name, gain) => Cccs(branch(name)?, gain),
        Ccvs(name, gain) => Ccvs(branch(name)?, gain),
        Element::Voltage(_)
        | Element::Current(_)
        | Element::Resistor(_)
        | Element::Capacitor(_)
        | Element::Inductor(_)
        | Element::Diode(_)
        | Element::Custom(_) => *element,
    })
}
