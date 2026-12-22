use super::{Gate, Logic, of_class, output_pin};
use crate::ddb_device::Facing;

#[test]
fn the_classes_the_registry_names_are_read_as_the_gates_they_are() {
    // Every one of these is a line of the `gates` group, verbatim.
    for (class, logic, inputs) in [
        ("TBuffer", Logic::Buffer, 1),
        ("TNotGate", Logic::Not, 1),
        ("TSchNotGate", Logic::Not, 1),
        ("TAnd2Gate", Logic::And, 2),
        ("TAnd3Gate", Logic::And, 3),
        ("TAnd4Gate", Logic::And, 4),
        ("TOr2Gate", Logic::Or, 2),
        ("TOr3Gate", Logic::Or, 3),
        ("TOr4Gate", Logic::Or, 4),
        ("TNAnd2Gate", Logic::Nand, 2),
        ("TNAnd3Gate", Logic::Nand, 3),
        ("TNAnd4Gate", Logic::Nand, 4),
        ("TNOr2Gate", Logic::Nor, 2),
        ("TNOr3Gate", Logic::Nor, 3),
        ("TNOr4Gate", Logic::Nor, 4),
        ("TXOrGate", Logic::Xor, 2),
    ] {
        assert_eq!(
            of_class(class),
            Some(Gate { logic, inputs }),
            "{class} should be {logic:?} of {inputs}"
        );
    }
}

#[test]
fn a_class_that_is_not_a_gate_gives_nothing_rather_than_a_guess() {
    for class in [
        "TResistor",
        "",
        "TFlipFlop",
        "Gate",
        // These two end in BUFFER and are not plain buffers: the
        // tri-state one carries an enable, and TDBuffer is a latch
        // with D, E and Q. Measuring the gates against DEVICES.DDB
        // caught both - each had a pin more than a buffer has.
        "TTriStateBuffer",
        "TDBuffer",
    ] {
        assert_eq!(of_class(class), None, "{class} should not be a gate");
    }
}

#[test]
fn the_pin_facing_the_odd_way_is_the_one_that_carries_the_answer() {
    // These are the facings of real gate symbols, read out of
    // DEVICES.DDB under the codes the component bar gives them.
    // and2 (1002), drawn turned: two in from below, one out above.
    assert_eq!(
        output_pin(&[Facing::Down, Facing::Down, Facing::Up]),
        Some(2)
    );
    // or2 (1003): two in from the left, one out to the right.
    assert_eq!(
        output_pin(&[Facing::Left, Facing::Left, Facing::Right]),
        Some(2)
    );
    // and3 (1010): three in, one out.
    assert_eq!(
        output_pin(&[Facing::Left, Facing::Left, Facing::Left, Facing::Right]),
        Some(3)
    );
    // inverter (1001): one in, one out - and with two pins facing
    // differently there is no odd one, so nothing is claimed.
    assert_eq!(output_pin(&[Facing::Left, Facing::Right]), None);
}

#[test]
fn pins_that_do_not_look_like_a_gates_are_not_guessed_at() {
    // All facing the same way: no odd one out.
    assert_eq!(
        output_pin(&[Facing::Left, Facing::Left, Facing::Left]),
        None
    );
    // Two facing their own ways: not a gate either.
    assert_eq!(
        output_pin(&[Facing::Left, Facing::Left, Facing::Up, Facing::Right]),
        None
    );
    assert_eq!(output_pin(&[]), None);
    assert_eq!(output_pin(&[Facing::Left]), None);
}

#[test]
fn an_and_is_true_only_when_all_of_them_are() {
    let gate = Gate {
        logic: Logic::And,
        inputs: 2,
    };
    assert!(!gate.of(&[false, false]));
    assert!(!gate.of(&[true, false]));
    assert!(!gate.of(&[false, true]));
    assert!(gate.of(&[true, true]));
}

#[test]
fn a_nand_is_the_opposite_of_an_and_at_every_point() {
    let and = Gate {
        logic: Logic::And,
        inputs: 3,
    };
    let nand = Gate {
        logic: Logic::Nand,
        inputs: 3,
    };
    for at in 0..8 {
        let inputs = [at & 1 != 0, at & 2 != 0, at & 4 != 0];
        assert_eq!(and.of(&inputs), !nand.of(&inputs), "{inputs:?}");
    }
}

#[test]
fn an_or_is_the_opposite_of_a_nor_at_every_point() {
    let or = Gate {
        logic: Logic::Or,
        inputs: 3,
    };
    let nor = Gate {
        logic: Logic::Nor,
        inputs: 3,
    };
    for at in 0..8 {
        let inputs = [at & 1 != 0, at & 2 != 0, at & 4 != 0];
        assert_eq!(or.of(&inputs), !nor.of(&inputs), "{inputs:?}");
    }
}

#[test]
fn an_exclusive_or_counts_how_many_are_true() {
    let gate = Gate {
        logic: Logic::Xor,
        inputs: 2,
    };
    assert!(!gate.of(&[false, false]));
    assert!(gate.of(&[true, false]));
    assert!(gate.of(&[false, true]));
    assert!(!gate.of(&[true, true]));
}

#[test]
fn a_buffer_passes_and_an_inverter_turns_it_round() {
    let buffer = Gate {
        logic: Logic::Buffer,
        inputs: 1,
    };
    let inverter = Gate {
        logic: Logic::Not,
        inputs: 1,
    };
    assert!(buffer.of(&[true]));
    assert!(!buffer.of(&[false]));
    assert!(!inverter.of(&[true]));
    assert!(inverter.of(&[false]));
}

#[test]
fn a_gate_given_too_few_or_too_many_still_answers() {
    let gate = Gate {
        logic: Logic::And,
        inputs: 3,
    };
    // A missing input is low, so an AND of three cannot be true.
    assert!(!gate.of(&[true, true]));
    // And what it is not given room for is ignored.
    assert!(gate.of(&[true, true, true, false]));
}

#[test]
fn de_morgan_holds_which_is_what_says_the_logic_is_right() {
    // NOT(a AND b) is (NOT a) OR (NOT b), for every a and b.
    let nand = Gate {
        logic: Logic::Nand,
        inputs: 2,
    };
    let or = Gate {
        logic: Logic::Or,
        inputs: 2,
    };
    for at in 0..4 {
        let (a, b) = (at & 1 != 0, at & 2 != 0);
        assert_eq!(nand.of(&[a, b]), or.of(&[!a, !b]), "{a} {b}");
    }
}
