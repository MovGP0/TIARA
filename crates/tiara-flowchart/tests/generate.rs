//! Decode the emitted HEX independently and execute the relevant PIC
//! instructions. Timing and branch tests check effects, not text snapshots.
use tiara_flowchart::{
    Block, Connection, Drawing, Expression, Graph, Operation, Target, TimeUnit, generate,
    generate_for,
};
use tiara_format_intel_hex::{Record, decode};

const fn drawing() -> Drawing {
    Drawing {
        paths: vec![],
        captions: vec![],
    }
}

const fn edge(source: u32, branch: u32, destination: u32) -> Connection {
    Connection {
        id: None,
        source,
        branch,
        destination,
        input: 0,
        drawing: drawing(),
    }
}

fn chain(ops: Vec<Operation>) -> Graph {
    let start = Operation::Start {
        mode: 0,
        name: String::new(),
    };
    let stop = Operation::Stop {
        mode: 0,
        name: String::new(),
    };
    let blocks: Vec<_> = (0u32..)
        .zip(std::iter::once(start).chain(ops).chain([stop]))
        .map(|(id, operation)| Block {
            id,
            label: format!("label{id}"),
            user_label: String::new(),
            drawing: drawing(),
            operation,
        })
        .collect();
    let connections = blocks
        .windows(2)
        .map(|p| edge(p[0].id, 0, p[1].id))
        .collect();
    Graph {
        blocks,
        connections,
    }
}

fn expression(kind: Expression, mode: u8, argument: u32) -> Operation {
    let modifier = matches!(kind, Expression::Arithmetic | Expression::Assign).then_some(1);
    Operation::Expression {
        kind,
        left: "x".into(),
        right: String::new(),
        argument,
        mode,
        modifier,
        bit_option: None,
        flag: 1,
    }
}

fn words(graph: &Graph) -> Result<Vec<u16>, String> {
    words_for(graph, Target::Pic16F84A)
}

fn words_for(graph: &Graph, target: Target) -> Result<Vec<u16>, String> {
    let output = generate_for(graph, target)?;
    let records = decode(output.hex.as_bytes()).map_err(|e| e.to_string())?;
    let mut image = vec![];
    let mut config = false;
    for rec in records.records() {
        match rec {
            Record::Data {
                offset: 0x400e,
                bytes,
            } => {
                assert_eq!(bytes, &[0xf1, 0x3f]);
                config = true;
            }
            Record::Data { offset, bytes } => {
                assert_eq!(usize::from(*offset), image.len() * 2);
                for pair in bytes.as_chunks::<2>().0 {
                    let word = u16::from_le_bytes([pair[0], pair[1]]);
                    assert!(
                        output
                            .lst
                            .contains(&format!("{:04X}  {word:04X} ", image.len()))
                    );
                    image.push(word);
                }
            }
            Record::End => assert!(config),
            _ => panic!("Unexpected HEX record"),
        }
    }
    Ok(image)
}

#[test]
fn reset_and_loop_addresses_use_program_words() -> Result<(), String> {
    // Reset clears the two port latches, then jumps to Start. Stop loops
    // on itself. Independently assembled with gpasm -a inhx8m.
    let mut graph = chain(vec![]);
    let encoded = words(&graph)?;
    assert_eq!(encoded, [0x018c, 0x018d, 0x2803, 0x2804, 0x2804]);
    graph.blocks.swap(0, 1);
    assert_eq!(words(&graph)?, [0x018c, 0x018d, 0x2804, 0x2803, 0x2803]);
    Ok(())
}

#[test]
fn delay_cycles_cover_counter_boundaries() -> Result<(), String> {
    for micros in [
        0, 1, 2, 3, 4, 5, 8, 768, 769, 770, 772, 773, 774, 10_000, 205_000,
    ] {
        let (duration, unit) = if micros % 1000 == 0 {
            (micros / 1000, TimeUnit::Milliseconds)
        } else {
            (micros, TimeUnit::Microseconds)
        };
        let image = words(&chain(vec![Operation::Delay { duration, unit }]))?;
        // Skip reset and Start. The final two GOTOs belong to the exit
        // and Stop, outside the delay body.
        let (mut pc, mut w, mut ticks) = (4, 0, 0);
        let mut ram = [0u8; 128];
        while pc < image.len() - 2 {
            assert!(ticks < micros);
            let word = image[pc];
            let f = usize::from(word & 0x7f);
            pc += 1;
            ticks += 1;
            match word {
                0 => {}
                0x3000..=0x30ff => w = word.to_le_bytes()[0],
                0x0080..=0x00ff => ram[f] = w,
                0x0b80..=0x0bff => {
                    ram[f] = ram[f].wrapping_sub(1);
                    if ram[f] == 0 {
                        pc += 1;
                        ticks += 1;
                    }
                }
                0x2800..=0x2bff => {
                    pc = usize::from(word & 0x3ff);
                    ticks += 1;
                }
                _ => panic!("Unexpected delay instruction {word:04X}"),
            }
        }
        assert_eq!(ticks, micros);
    }
    Ok(())
}

fn taken(value: u8, test: Operation) -> Result<bool, String> {
    let mut g = chain(vec![
        expression(Expression::Assign, 0, u32::from(value)),
        test,
    ]);
    // Yes exits to Stop. No repeats the comparison.
    g.connections.push(edge(2, 1, 2));
    let image = words(&g)?;
    let mut ram = [0u8; 128];
    let (mut pc, mut w) = (0, 0u8);
    for _ in 0..40 {
        if pc + 1 == image.len() {
            return Ok(true);
        }
        let word = image[pc];
        let f = usize::from(word & 0x7f);
        pc += 1;
        match word {
            0x0180..=0x01ff => ram[f] = 0,
            0x0080..=0x00ff => ram[f] = w,
            0x3000..=0x30ff => w = word.to_le_bytes()[0],
            0x0200..=0x027f => {
                let (difference, borrow) = ram[f].overflowing_sub(w);
                ram[3] = u8::from(!borrow) | (u8::from(difference == 0) << 2);
                w = difference;
            }
            0x1800..=0x1fff => {
                let set = ram[f] & (1 << ((word >> 7) & 7)) != 0;
                if set == (word & 0x400 != 0) {
                    pc += 1;
                }
            }
            0x2800..=0x2bff => pc = usize::from(word & 0x3ff),
            _ => panic!("Unexpected comparison instruction {word:04X}"),
        }
    }
    Ok(false)
}

#[test]
fn branches_distinguish_zero_carry_and_bit_polarity() -> Result<(), String> {
    for n in [0, 1, 127, 128, 129, 255] {
        for (mode, yes) in [(0, n == 128), (1, n > 128), (5, n != 128)] {
            assert_eq!(taken(n, expression(Expression::Compare, mode, 128))?, yes);
        }
        let mut bit = expression(Expression::TestBit, 0, 7);
        assert_eq!(taken(n, bit.clone())?, n >= 128);
        if let Operation::Expression { bit_option, .. } = &mut bit {
            *bit_option = Some(1);
        }
        assert_eq!(taken(n, bit)?, n < 128);
    }
    Ok(())
}

fn output(port: &str, mask: u32, value: u32) -> Operation {
    Operation::Port {
        output: true,
        left: port.into(),
        right: String::new(),
        mode: 1,
        mask,
        argument: value,
    }
}

#[test]
fn port_masks_use_a_shadow_and_correct_direction_bank() -> Result<(), String> {
    let input = Operation::Port {
        output: false,
        left: "x".into(),
        right: "PORTA".into(),
        mode: 0,
        mask: 6,
        argument: 0,
    };
    let image = words(&chain(vec![input, output("PORTB", 0xf0, 0x35)]))?;
    // Select bank 1 to set TRISA, return to bank 0, read PORTA, mask.
    assert!(
        image
            .windows(6)
            .any(|s| s == [0x3006, 0x1683, 0x0485, 0x1283, 0x0805, 0x3906])
    );
    // Clear selected shadow bits, add only masked output, write PORTB.
    assert!(
        image
            .windows(7)
            .any(|s| s == [0x300f, 0x058d, 0x3035, 0x39f0, 0x048d, 0x080d, 0x0086])
    );
    assert!(
        image
            .windows(4)
            .any(|s| s == [0x300f, 0x1683, 0x0586, 0x1283])
    );
    Ok(())
}

#[test]
fn unsupported_graphs_and_operands_produce_no_artifacts() {
    for (op, why) in [
        (output("PORTC", 255, 1), "PORTC"),
        (output("PORTA", 32, 1), "mask"),
        (output("PORTB", 255, 256), "eight bits"),
        (
            Operation::Delay {
                duration: 1,
                unit: TimeUnit::Unknown,
            },
            "delay",
        ),
        (
            Operation::Code {
                lines: vec!["NOP".into(), "CALL somewhere".into()],
            },
            "line 2",
        ),
        (
            Operation::Code {
                lines: vec!["NOP".into(); 1024],
            },
            "memory",
        ),
        (
            Operation::Interrupt {
                name: "timer".into(),
                parameter: 1,
            },
            "interrupt",
        ),
    ] {
        assert!(
            generate(&chain(vec![op])).is_err_and(|e| e.contains(why)),
            "{why}"
        );
    }
    let mut incomplete = chain(vec![]);
    incomplete.connections.clear();
    assert!(generate(&incomplete).is_err_and(|e| e.contains("output")));
    incomplete.connections.push(edge(0, 0, 0));
    assert!(generate(&incomplete).is_err_and(|e| e.contains("unreachable")));
    incomplete.connections.push(edge(0, 0, 1));
    assert!(generate(&incomplete).is_err_and(|e| e.contains("repeated")));
}

#[test]
fn pic16f73_adder_configures_digital_io_and_adds_all_input_pairs() -> Result<(), String> {
    let read = |var: &str, port: &str| Operation::Port {
        output: false,
        left: var.into(),
        right: port.into(),
        mode: 0,
        mask: 255,
        argument: 0,
    };
    let calculate = |kind, right: &str| Operation::Expression {
        kind,
        left: "result".into(),
        right: right.into(),
        argument: 0,
        mode: 0,
        modifier: Some(1),
        flag: 0,
        bit_option: None,
    };
    let mut g = chain(vec![
        read("low", "PORTA"),
        read("high", "PORTB"),
        calculate(Expression::Assign, "low"),
        calculate(Expression::Arithmetic, "high"),
        Operation::Port {
            output: true,
            left: "PORTC".into(),
            right: "result".into(),
            mode: 0,
            mask: 255,
            argument: 0,
        },
    ]);
    g.blocks.pop();
    g.connections.pop();
    g.connections.push(edge(5, 0, 1));
    assert!(generate(&g).is_err_and(|e| e.contains("PORTC")));
    let image = words_for(&g, Target::Pic16F73)?;
    for a in 0u8..64 {
        for b in 0u8..=255 {
            let mut file = [0u8; 256];
            file[5] = a;
            file[6] = b;
            file[0x87] = 0xff;
            let (mut pc, mut w) = (0, 0u8);
            for _ in 0..image.len() {
                let op = image[pc];
                let r = usize::from(op & 127) + if file[3] & 0x20 != 0 { 128 } else { 0 };
                pc += 1;
                match op {
                    0x1683 => file[3] |= 0x20,
                    0x1283 => file[3] &= !0x20,
                    0x0080..=0x00ff => file[r] = w,
                    0x0180..=0x01ff => file[r] = 0,
                    0x0480..=0x04ff => file[r] |= w,
                    0x0580..=0x05ff => file[r] &= w,
                    0x0780..=0x07ff => file[r] = file[r].wrapping_add(w),
                    0x0800..=0x087f => w = file[r],
                    0x2800..=0x2fff => pc = usize::from(op & 0x7ff),
                    0x3000..=0x30ff => w = op.to_le_bytes()[0],
                    0x3900..=0x39ff => w &= op.to_le_bytes()[0],
                    _ => panic!("Unexpected adder instruction {op:04X}"),
                }
            }
            assert_eq!(file[0x9f], 6); // ADCON1 selects digital inputs
            assert_eq!(&file[0x85..=0x87], &[0x3f, 0xff, 0]); // TRISA/B/C
            assert_eq!(file[7], a.wrapping_add(b));
            assert_eq!(image[pc], 0x303f); // next sample begins at PORTA
        }
    }
    Ok(())
}

#[test]
fn explicit_clock_scales_delays_and_sets_the_oscillator_in_all_formats() -> Result<(), String> {
    use tiara_flowchart::generate_at;
    let delay = |duration| {
        chain(vec![Operation::Delay {
            duration,
            unit: TimeUnit::Microseconds,
        }])
    };
    for target in [Target::Pic16F73, Target::Pic16F84A] {
        for (freq, cycles, config, mode) in [
            (1_000_000, 10, 0x3ff1_u16, "XT 1 MHz"),
            (4_000_000, 40, 0x3ff1, "XT 4 MHz"),
            (16_000_000, 160, 0x3ff2, "HS 16 MHz"),
        ] {
            let code = generate_at(&delay(40), target, freq)?;
            assert!(code.asm.contains(mode));
            assert!(code.asm.contains(&format!("__CONFIG 0x{config:04X}")));
            assert!(code.lst.contains(&format!("2007  {config:04X}")));
            let image = decode(code.hex.as_bytes()).map_err(|why| why.to_string())?;
            let reference = generate_for(&delay(cycles), target)?;
            let baseline = decode(reference.hex.as_bytes()).map_err(|why| why.to_string())?;
            assert_eq!(image.records().count(), baseline.records().count());
            for (record, expected) in image.records().zip(baseline.records()) {
                if let Record::Data {
                    offset: 0x400e,
                    bytes,
                } = record
                {
                    assert_eq!(bytes, &config.to_le_bytes());
                } else {
                    assert_eq!(record, expected);
                }
            }
        }
        assert!(
            generate_at(&delay(1), target, 1_000_000)
                .is_err_and(|e| e.contains("whole instruction"))
        );
        assert!(generate_at(&delay(1), target, 0).is_err());
    }
    Ok(())
}
