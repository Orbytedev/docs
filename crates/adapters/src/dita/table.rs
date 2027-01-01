use docbinder_model::{Block, Cell};

use super::text::Reader;
use super::xml::{Node, element, elements};

const DITA_OT: &str = "http://dita-ot.sourceforge.net/ns/201007/dita-ot";

const PROPERTIES: &[[&str; 2]] =
    &[["proptypehd", "proptype"], ["propvaluehd", "propvalue"], ["propdeschd", "propdesc"]];

fn blank() -> Cell {
    Cell { header: false, colspan: 1, rowspan: 1, children: Vec::new() }
}

fn number(node: Node, name: &str) -> usize {
    node.attribute(name)
        .or_else(|| node.attribute((DITA_OT, name)))
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

fn span(more: usize) -> u32 {
    u32::try_from(more).unwrap_or(u32::MAX).saturating_add(1)
}

impl<'a> Reader<'a, '_> {
    pub(super) fn group(&mut self, group: Node<'a>, first_column_is_header: bool) -> Block {
        let columns = elements(group).filter(|node| node.has_tag_name("colspec")).count();
        let mut rows = Vec::new();
        for part in elements(group) {
            let is_head = part.has_tag_name("thead");
            match part.tag_name().name() {
                "colspec" => {}
                "thead" | "tbody" => {
                    let mut covered = vec![0; columns];
                    for row in elements(part) {
                        let row = self.row(row, &mut covered, |column| {
                            is_head || (first_column_is_header && column == 0)
                        });
                        rows.push(row);
                    }
                }
                _ => self.unsupported(part),
            }
        }
        Block::Table { rows }
    }

    fn row(
        &mut self,
        row: Node<'a>,
        covered: &mut [usize],
        is_header: impl Fn(usize) -> bool,
    ) -> Vec<Cell> {
        let mut cells = Vec::new();
        let mut column = 0;
        for entry in elements(row) {
            skip_covered(&mut column, covered);
            let more_columns = number(entry, "morecols");
            let more_rows = number(entry, "morerows");
            cells.push(Cell {
                header: is_header(column),
                colspan: span(more_columns),
                rowspan: span(more_rows),
                children: self.children(entry),
            });
            for _ in 0..=more_columns.min(covered.len()) {
                if let Some(rows) = covered.get_mut(column) {
                    *rows = more_rows;
                }
                column += 1;
            }
        }
        skip_covered(&mut column, covered);
        if column < covered.len() {
            self.warning(
                row,
                "the row has fewer cells than the table has columns, so a cell can be in the wrong column",
            );
        }
        while column < covered.len() {
            cells.push(blank());
            column += 1;
            skip_covered(&mut column, covered);
        }
        cells
    }

    pub(super) fn simple_table(&mut self, table: Node<'a>) -> Block {
        let key_column = number(table, "keycol");
        let mut rows = Vec::new();
        for row in rows_after_title(table) {
            let is_head = matches!(row.tag_name().name(), "sthead" | "chhead");
            if !is_head && !matches!(row.tag_name().name(), "strow" | "chrow") {
                self.unsupported(row);
                continue;
            }
            let cells = (1..).zip(elements(row)).map(|(column, entry)| Cell {
                header: is_head || column == key_column || entry.has_tag_name("choption"),
                children: self.children(entry),
                ..blank()
            });
            rows.push(cells.collect());
        }
        Block::Table { rows }
    }

    pub(super) fn properties(&mut self, table: Node<'a>) -> Block {
        let find = |row, names: &[&str; 2]| names.iter().find_map(|name| element(row, name));
        let is_used = |names: &&[&str; 2]| elements(table).any(|row| find(row, names).is_some());
        let columns: Vec<_> = PROPERTIES.iter().filter(is_used).collect();
        let mut rows = Vec::new();
        for row in rows_after_title(table) {
            let cells = columns.iter().map(|names| match find(row, names) {
                Some(entry) => Cell {
                    header: row.has_tag_name("prophead"),
                    children: self.children(entry),
                    ..blank()
                },
                None => blank(),
            });
            rows.push(cells.collect());
        }
        Block::Table { rows }
    }
}

fn rows_after_title<'a>(table: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    elements(table).filter(|node| !matches!(node.tag_name().name(), "title" | "desc"))
}

fn skip_covered(column: &mut usize, covered: &mut [usize]) {
    while let Some(rows) = covered.get_mut(*column).filter(|rows| **rows > 0) {
        *rows -= 1;
        *column += 1;
    }
}
