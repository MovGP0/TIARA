mod multisim_live;
mod reconciliation;

fn count(n: usize, label: &str) -> String {
    let suffix = if n == 1 { "" } else { "s" };
    format!("{n} {label}{suffix}")
}
