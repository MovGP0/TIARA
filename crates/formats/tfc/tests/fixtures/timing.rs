use tiara_format_tfc::{Flowchart, new_chart};

/// A synthetic timing chain. Without separate connector records, touching
/// pins store reciprocal references and the last block has no outgoing pin.
pub fn chart() -> Flowchart {
    let mut chart = new_chart();
    chart.version = 111;
    chart.nodes.truncate(3);
    chart.nodes[0].links = [vec![[1, 0]], vec![[1, 1]]];
    chart.nodes[1].links = [vec![[2, 0], [0, 0]], vec![[2, 0], [0, 0]]];
    chart.nodes[2].links = [vec![[1, 0]], vec![[1, 0]]];
    chart
}
