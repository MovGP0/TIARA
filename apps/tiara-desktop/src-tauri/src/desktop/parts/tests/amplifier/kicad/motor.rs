use tiara_parts::drawing::Geometry;

#[test]
fn kicad_motor_connections_survive_style_changes() -> Result<(), String> {
    super::check_libraries([("Motor", 23)], |part, name, style| {
        let labels: &[&str] = match name {
            "Fan" | "Fan_ALT" | "Fan_IEC-60617" | "Fan_ISO-14617" | "Motor_DC" | "Motor_DC_ALT" => {
                &["+", "-"]
            }
            "Fan_Tacho" | "Fan_PC_Chassis" | "Fan_3pin" => &["-", "+", "Tacho"],
            "Fan_Tacho_PWM" | "Fan_CPU_4pin" | "Fan_4pin" => &["-", "+", "Tacho", "PWM"],
            "Motor_AC" => &["", ""],
            "Motor_Servo_AirTronics" => &["+", "-", "PWM"],
            _ if name.starts_with("Motor_Servo") => &["PWM", "+", "-"],
            "Stepper_Motor_bipolar" => &["A1", "A2", "B1", "B2"],
            "Stepper_Motor_unipolar_5pin" => &["COM", "A1", "A2", "B1", "B2"],
            "Stepper_Motor_unipolar_6pin" => &["A1", "CT_A", "A2", "B1", "CT_B", "B2"],
            _ => panic!("missing connection table for {name}"),
        };
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        assert_eq!(pins.len(), labels.len(), "{name}");
        for (i, &label) in labels.iter().enumerate() {
            let number = (i + 1).to_string();
            let role = match label {
                "PWM" => "input",
                "Tacho" => "output",
                _ => "passive",
            };
            assert!(
                pins.iter().any(|p| p.number == number
                    && p.name == label
                    && p.electrical == role
                    && !p.hidden),
                "{name} pad {number} should be {label} ({role})"
            );
        }
        if name.starts_with("Stepper_") && style == 2 {
            check_windings(part, labels.len());
        }
    })
}

fn check_windings(part: &tiara_parts::Component, leads: usize) {
    let mut turns = 0;
    let mut bridge = false;
    let mut junction = false;
    for g in part.artwork.graphics.iter().filter(|g| g.style == 2) {
        match &g.geometry {
            Geometry::Arc {
                start: [-5_715_000, 2_540_000],
                mid: [-5_080_000, 3_175_000],
                end: [-4_445_000, 2_540_000],
            } => bridge = true,
            Geometry::Arc { .. } => turns += 1,
            Geometry::Circle {
                center: [-5_080_000, 5_080_000],
                ..
            } => junction = true,
            _ => {}
        }
    }
    // Only the five-wire winding joins the taps. B1 crosses the common lead.
    assert_eq!(turns, 8);
    assert_eq!(bridge, leads == 5);
    assert_eq!(junction, leads == 5);
}

#[test]
fn kicad_motor_open_collector_tachometer() -> Result<(), String> {
    const TACH: &[(&str, &str, &str)] = &[("3", "FG_OC", "open_collector")];
    super::check_functions(
        "Motor",
        &[
            ("Fan_3pin", TACH),
            ("Fan_Tacho", TACH),
            ("Fan_PC_Chassis", TACH),
            ("Fan_4pin", TACH),
            ("Fan_CPU_4pin", TACH),
            ("Fan_Tacho_PWM", TACH),
        ],
    )
}
