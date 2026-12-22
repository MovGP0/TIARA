use super::*;

#[derive(Debug, Default)]
struct Host {
    columns: Vec<ListColumn>,
    sorted: Vec<usize>,
}

impl ZipEntryListHost for Host {
    fn columns(&mut self) -> Vec<ListColumn> {
        self.columns.clone()
    }

    fn sort_by_column(&mut self, column_index: usize) {
        self.sorted.push(column_index);
    }
}

#[test]
fn clicking_a_header_sorts_by_that_columns_index() {
    let mut host = Host {
        columns: vec![ListColumn(10), ListColumn(20), ListColumn(30)],
        sorted: Vec::new(),
    };

    assert_eq!(sort_by_clicked_column(ListColumn(30), &mut host), Some(2));
    assert_eq!(sort_by_clicked_column(ListColumn(10), &mut host), Some(0));

    assert_eq!(host.sorted, [2, 0]);
}

#[test]
fn a_column_the_list_does_not_own_sorts_nothing() {
    let mut host = Host {
        columns: vec![ListColumn(10)],
        sorted: Vec::new(),
    };

    assert_eq!(sort_by_clicked_column(ListColumn(99), &mut host), None);

    assert!(host.sorted.is_empty());
}
