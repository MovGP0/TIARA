use super::{
    Recorder,
    controller::{Action, Adjustment},
    projection::Trace,
};
use crate::instruments::controls::inputs::{Dial, DialCommand, RotaryDial, Scale};
use dioxus::prelude::*;

pub(super) struct Dials<'a> {
    pub view: &'a Recorder,
    pub trace: Trace,
    pub send: Callback<Action>,
}

const fn logarithmic(value: f64, min: f64, max: f64) -> Scale {
    Scale {
        value,
        min,
        max,
        coarse: 2.,
        fine: 1.01,
        logarithmic: true,
    }
}

const fn offset(value: f64, coarse: f64) -> Scale {
    Scale {
        value,
        min: -1e12,
        max: 1e12,
        coarse,
        fine: coarse / 20.,
        logarithmic: false,
    }
}

impl Dials<'_> {
    const fn x_unit(&self) -> &'static str {
        if self.view.time { "s" } else { "V" }
    }

    fn dial(&self, label: &str, unit: &str, scale: Scale, field: Adjustment) -> Element {
        let send = self.send;
        let view = Dial {
            id: format!("{}-{}", self.view.id, label.replace(' ', "-")),
            label: label.into(),
            unit: unit.into(),
            scale,
            linked: false,
            disabled: self.view.paused.is_none(),
        };
        rsx! {
            RotaryDial {
                view,
                send:move |cmd:DialCommand| {
                    if Some(scale.value) != Some(cmd.value) {
                        send.call(Action::Adjust(field,cmd.value));
                    }
                },
            }
        }
    }

    pub fn scales(&self) -> Element {
        use Adjustment::{OffsetX, OffsetY, Rate, ScaleX, ScaleY};
        let rate = self.view.settings.sample_rate_hz;
        let x = self.x_unit();
        let trace = self.trace;
        rsx! {
            {self.dial("Sample rate","Hz",logarithmic(rate,1.,5e8),Rate)}
            {self.dial("X scale/div",x,logarithmic(trace.x_per_div,1e-18,1e12),ScaleX)}
            {self.dial("X offset",x,offset(trace.x_offset,trace.x_per_div),OffsetX)}
            {self.dial("Y scale/div","V",logarithmic(trace.y_per_div,1e-18,1e12),ScaleY)}
            {self.dial("Y offset","V",offset(trace.y_offset,trace.y_per_div),OffsetY)}
        }
    }

    pub fn cursors(&self) -> Element {
        rsx! {
            for (horizontal,index,label) in [(true,0,"X A"),(false,0,"Y A"),(true,1,"X B"),(false,1,"Y B")] {
                {self.cursor(horizontal,index,label)}
            }
        }
    }

    fn cursor(&self, horizontal: bool, index: usize, label: &str) -> Element {
        let axis = self.trace.axis(horizontal);
        self.dial(
            label,
            if horizontal { self.x_unit() } else { "V" },
            Scale {
                value: axis.values[index],
                min: axis.min,
                max: axis.max,
                coarse: axis.scale / 4.,
                fine: axis.scale / 40.,
                logarithmic: false,
            },
            Adjustment::Cursor { horizontal, index },
        )
    }
}
