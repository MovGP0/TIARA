use super::analyze;

#[test]
fn majority_votes() -> Result<(), String> {
    let result = analyze(3, "AB + AC + BC")?;
    assert_eq!(result.minterms, [3, 5, 6, 7]);
    assert_eq!(result.maxterms, [0, 1, 2, 4]);
    assert_eq!(result.primes, ["11-", "1-1", "-11"]);
    assert_eq!(result.cover, result.primes);
    assert_eq!(result.simplified, "AB + AC + BC");
    assert!(result.exact);
    Ok(())
}

#[test]
fn operator_precedence_and_complement_styles() -> Result<(), String> {
    for expression in ["a * /B + /a B", "a'b + ab\"", "(a+B)(AB)'", "A ^ B"] {
        let result = analyze(2, expression)?;
        assert_eq!(result.minterms, [1, 2]);
        assert_eq!(result.cover, ["01", "10"]);
        assert_eq!(result.simplified, "A'B + AB'");
    }
    let inputs = analyze(4, "a + b ^ c * /d")?;
    for row in 0..16 {
        let [a, b, c, d] = [8, 4, 2, 1].map(|mask| row & mask != 0);
        assert_eq!(inputs.minterms.contains(&row), a || (b ^ (c && !d)));
    }
    Ok(())
}

#[test]
fn constant_outputs_and_unused_inputs() -> Result<(), String> {
    let low = analyze(2, "A A' + 0")?;
    assert!(low.primes.is_empty());
    assert!(low.cover.is_empty());
    assert_eq!(low.simplified, "0");
    let high = analyze(8, "h + H'")?;
    assert_eq!(high.minterms.len(), 256);
    assert_eq!(high.cover, ["--------"]);
    assert_eq!(high.simplified, "1");
    assert_eq!(analyze(8, "AH + A/H")?.cover, ["1-------"]);
    Ok(())
}

#[test]
fn errors_identify_out_of_range_variables_and_malformed_terms() {
    for count in [0, 1, 9, 255] {
        assert!(analyze(count, "1").is_err_and(|e| e.contains("2 to 8")));
    }
    assert!(analyze(2, "A + C").is_err_and(|e| e.contains("Variable C at position 5")));
    for malformed in [
        "", " ", "A*", "B**A", "A+^B", "A + /", "2", "A)", "(A", "A ! B", "()", "B×A", "'B",
    ] {
        assert!(analyze(2, malformed).is_err(), "{malformed}");
    }
    assert!(analyze(2, &"A".repeat(8193)).is_err());
    assert!(analyze(2, &"(".repeat(33)).is_err());
}

fn expression_for(count: u8, rows: &[u8]) -> String {
    if rows.is_empty() {
        return "0".into();
    }
    rows.iter()
        .map(|row| {
            let mut term = String::new();
            for index in 0..count {
                term.push(char::from(b'A' + index));
                if row & (1 << (count - index - 1)) == 0 {
                    term.push('\'');
                }
            }
            term
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

// Build an independent minimum-cost table by adding all possible three-input
// products (including non-primes) to every function they can extend.
fn optimal_costs() -> [(usize, usize); 256] {
    let mut costs = [(usize::MAX, usize::MAX); 256];
    costs[0] = (0, 0);
    for a in [0xf0, 0x0f, 0xff] {
        for b in [0xcc, 0x33, 0xff] {
            for c in [0xaa, 0x55, 0xff] {
                let literals = [a, b, c].into_iter().filter(|&bits| bits != 0xff).count();
                for function in 0..256 {
                    let (products, old_literals) = costs[function];
                    if products != usize::MAX {
                        let next = &mut costs[function | (a & b & c)];
                        *next = (*next).min((products + 1, old_literals + literals));
                    }
                }
            }
        }
    }
    costs
}

#[test]
fn all_three_input_functions_have_an_equivalent_minimum_cover() -> Result<(), String> {
    for (function, expected) in optimal_costs().into_iter().enumerate() {
        let rows: Vec<_> = (0..8).filter(|i| function & (1 << i) != 0).collect();
        let expression = expression_for(3, &rows);
        let result = analyze(3, &expression)?;
        super::verified_draft(3, &expression)?;
        assert!(result.exact);
        assert_eq!(result.minterms, rows);
        assert_eq!(analyze(3, &result.simplified)?.minterms, rows);
        let literals = result
            .cover
            .iter()
            .flat_map(|term| term.bytes())
            .filter(|&b| b != b'-')
            .count();
        assert_eq!((result.cover.len(), literals), expected, "{result:?}");
    }
    Ok(())
}

#[test]
fn five_input_cover_drops_consensus_products() -> Result<(), String> {
    let result = analyze(5, "(AB + /AC + BC)(D + E)")?;
    assert!(result.exact);
    assert_eq!(result.primes.len(), 6);
    assert_eq!(result.simplified, "ABD + ABE + A'CD + A'CE");
    for row in 0..32 {
        let selected = if row & 16 == 0 { row & 4 } else { row & 8 };
        assert_eq!(
            result.minterms.contains(&row),
            selected != 0 && row & 3 != 0
        );
    }
    Ok(())
}

#[test]
fn large_charts_keep_all_rows_even_when_cover_search_is_bounded() -> Result<(), String> {
    let parity = analyze(8, "A^B^C^D^E^F^G^H")?;
    assert_eq!(parity.cover.len(), 128);
    assert!(parity.exact);
    let rows: Vec<_> = (0..=u8::MAX)
        .filter(|row| (3..=5).contains(&row.count_ones()))
        .collect();
    let result = analyze(8, &expression_for(8, &rows))?;
    assert!(!result.exact);
    assert_eq!(result.minterms, rows);
    assert_eq!(analyze(8, &result.simplified)?.minterms, rows);
    Ok(())
}
