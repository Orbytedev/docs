use docbinder_model::{Block, Inline};
use roxmltree::Node;

#[derive(Default)]
pub(crate) struct Flow {
    pub(crate) blocks: Vec<Block>,
    pub(crate) line: Line,
}

impl Flow {
    pub(crate) fn end_paragraph(&mut self) {
        let children = std::mem::take(&mut self.line).finish();
        if !children.is_empty() {
            self.blocks.push(Block::Paragraph { children });
        }
    }

    pub(crate) fn finish(mut self) -> Vec<Block> {
        self.end_paragraph();
        self.blocks
    }
}

#[derive(Default)]
pub(crate) struct Line(pub(crate) Vec<Inline>);

impl Line {
    pub(crate) fn push_text(&mut self, text: &str) {
        let mut ends_with_space = match self.0.last() {
            Some(Inline::Text { value }) => value.ends_with(' '),
            Some(Inline::Break {}) | None => true,
            Some(_) => false,
        };
        let mut value = String::new();
        for c in text.chars() {
            let is_space = c.is_ascii_whitespace();
            if !is_space {
                value.push(c);
            } else if !ends_with_space {
                value.push(' ');
            }
            ends_with_space = is_space;
        }
        if value.is_empty() {
            return;
        }
        match self.0.last_mut() {
            Some(Inline::Text { value: last }) => last.push_str(&value),
            _ => self.0.push(Inline::Text { value }),
        }
    }

    pub(crate) fn push(&mut self, inline: Inline) {
        match inline {
            Inline::Text { value } => self.push_text(&value),
            other => self.0.push(other),
        }
    }

    pub(crate) fn finish(mut self) -> Vec<Inline> {
        if let Some(Inline::Text { value }) = self.0.last_mut() {
            value.truncate(value.trim_end_matches(' ').len());
            if value.is_empty() {
                self.0.pop();
            }
        }
        self.0
    }
}

pub(crate) fn label(text: &str) -> Block {
    let children = vec![Inline::Text { value: text.to_owned() }];
    Block::Paragraph { children: vec![Inline::Strong { children }] }
}

pub(crate) fn as_code(inlines: Vec<Inline>) -> Vec<Inline> {
    inlines
        .into_iter()
        .map(|inline| match inline {
            Inline::Text { value } => Inline::Code { value },
            Inline::Link { target, children, source } => {
                Inline::Link { target, children: as_code(children), source }
            }
            other => other,
        })
        .collect()
}

pub(crate) fn is_deeper_than(limit: usize, node: Node) -> bool {
    node.children().any(|child| limit == 0 || is_deeper_than(limit - 1, child))
}
