use docbinder_model::{Block, Cell};

use super::Writer;
use super::inline::{Lines, protect_spaces};
use crate::html::spans;

impl Writer {
    pub(super) fn table(&self, rows: &[Vec<Cell>]) -> String {
        if rows.is_empty() {
            return String::new();
        }
        self.pipe_table(rows).unwrap_or_else(|| self.html_table(rows))
    }

    fn pipe_table(&self, rows: &[Vec<Cell>]) -> Option<String> {
        let columns = rows.first()?.len();
        let mut lines = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let is_header = index == 0;
            if columns == 0
                || row.len() != columns
                || row.iter().any(|cell| cell.header != is_header)
            {
                return None;
            }
            let cells: Option<Vec<_>> = row.iter().map(|cell| self.pipe_cell(cell)).collect();
            lines.push(format!("| {} |", cells?.join(" | ")));
            if is_header {
                lines.push(format!("|{}", " --- |".repeat(columns)));
            }
        }
        Some(lines.join("\n"))
    }

    fn pipe_cell(&self, cell: &Cell) -> Option<String> {
        if (cell.colspan, cell.rowspan) != (1, 1) {
            return None;
        }
        let content = match cell.children.as_slice() {
            [] => String::new(),
            [Block::Paragraph { children }] => protect_spaces(&self.inlines(children, Lines::One)),
            [Block::Image { src, alt }] => self.image(src, alt),
            _ => return None,
        };
        (!content.contains("\\|")).then(|| content.replace('|', "\\|"))
    }

    fn html_table(&self, rows: &[Vec<Cell>]) -> String {
        let mut table = "<table>\n".to_owned();
        for row in rows {
            table += "<tr>\n";
            for cell in row {
                let tag = if cell.header { "th" } else { "td" };
                let content = self.blocks(&cell.children);
                table += &format!("<{tag}{}>\n\n{content}\n\n</{tag}>\n", spans(cell));
            }
            table += "</tr>\n";
        }
        table + "</table>"
    }
}
