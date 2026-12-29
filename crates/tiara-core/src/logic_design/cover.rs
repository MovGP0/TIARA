use super::Rows;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Cube {
    fixed: u8,
    value: u8,
}

impl Cube {
    fn pattern(self, mask: u8) -> String {
        (0..mask.count_ones())
            .rev()
            .map(|bit| {
                if self.fixed & (1 << bit) == 0 {
                    '-'
                } else if self.value & (1 << bit) == 0 {
                    '0'
                } else {
                    '1'
                }
            })
            .collect()
    }
}

// Quine–McCluskey. For a cube to grow it needs a partner with exactly the
// same free inputs and one opposite fixed input. Only unpaired cubes are prime.
fn prime_implicants(minterms: &[u8], mask: u8) -> Vec<Cube> {
    let mut level: BTreeSet<_> = minterms
        .iter()
        .map(|&value| Cube { fixed: mask, value })
        .collect();
    let mut primes = Vec::new();
    while !level.is_empty() {
        let mut next = BTreeSet::new();
        for &cube in &level {
            let mut merged = false;
            let mut bits = cube.fixed;
            while bits != 0 {
                let bit = bits.isolate_lowest_one();
                bits &= !bit;
                if level.contains(&Cube {
                    value: cube.value ^ bit,
                    ..cube
                }) {
                    merged = true;
                    next.insert(Cube {
                        fixed: cube.fixed & !bit,
                        value: cube.value & !bit,
                    });
                }
            }
            if !merged {
                primes.push(cube);
            }
        }
        level = next;
    }
    primes.sort_unstable_by_key(|cube| (!cube.fixed, cube.value));
    primes
}

pub(super) fn minimize(minterms: &[u8], mask: u8) -> (Vec<String>, Vec<String>, bool) {
    let cubes = prime_implicants(minterms, mask);
    let coverage: Vec<_> = cubes
        .iter()
        .map(|cube| Rows::matching(|row| row & cube.fixed == cube.value))
        .collect();
    // Branch first on the most constrained minterm, including all essentials.
    let mut chart: Vec<_> = minterms
        .iter()
        .map(|&row| {
            let mut choices: Vec<_> = (0..cubes.len())
                .filter(|&i| coverage[i].contains(row))
                .collect();
            choices.sort_by_key(|&i| cubes[i].fixed.count_ones());
            (row, choices)
        })
        .collect();
    chart.sort_by_key(|(_, choices)| choices.len());

    let target = Rows::matching(|row| minterms.binary_search(&row).is_ok());
    let mut search = Search {
        cubes: &cubes,
        coverage,
        chart,
        seen: HashMap::new(),
        // Exhaust the small schematic charts. Larger charts can grow
        // exponentially, so bound their search and keep a valid cover.
        remaining: if mask.count_ones() <= 5 {
            usize::MAX
        } else {
            8192
        },
        best: Vec::new(),
        best_cost: (usize::MAX, 0),
    };
    search.visit(target, &mut Vec::new(), 0);
    search.best.sort_unstable();
    let primes: Vec<_> = cubes.iter().map(|cube| cube.pattern(mask)).collect();
    let cover = search.best.iter().map(|&i| primes[i].clone()).collect();
    (primes, cover, search.remaining > 0)
}

type Cost = (usize, u32);

struct Search<'a> {
    cubes: &'a [Cube],
    coverage: Vec<Rows>,
    chart: Vec<(u8, Vec<usize>)>,
    seen: HashMap<Rows, Cost>,
    remaining: usize,
    best: Vec<usize>,
    best_cost: Cost,
}

impl Search<'_> {
    // Every branch removes at least one of the 256 rows. A complete cover
    // is therefore found on the first descent, before the search limit.
    fn visit(&mut self, pending: Rows, chosen: &mut Vec<usize>, literals: u32) {
        if self.remaining == 0 {
            return;
        }
        self.remaining -= 1;
        let cost = (chosen.len(), literals);
        if pending == Rows::default() {
            if cost < self.best_cost {
                self.best.clone_from(chosen);
                self.best_cost = cost;
            }
            return;
        }
        if chosen.len() >= self.best_cost.0
            || self.seen.get(&pending).is_some_and(|&old| old <= cost)
        {
            return;
        }
        self.seen.insert(pending, cost);
        let Some(pivot) = self
            .chart
            .iter()
            .position(|(row, _)| pending.contains(*row))
        else {
            return;
        };
        for index in 0..self.chart[pivot].1.len() {
            let prime = self.chart[pivot].1[index];
            chosen.push(prime);
            self.visit(
                pending.without(self.coverage[prime]),
                chosen,
                literals + self.cubes[prime].fixed.count_ones(),
            );
            chosen.pop();
        }
    }
}
