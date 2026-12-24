use suds_model::{
    Block, Docleaf, Inline, Links, Page, PageLink, SchemaVersion, Symbol, Symbols, Xref,
    XrefAnchor, XrefPage, XrefSymbol, plain_text,
};

pub(crate) struct Index {
    pub(crate) xref: Xref,
    pub(crate) symbols: Symbols,
    pub(crate) links: Links,
}

pub(super) fn read(docleaf: &Docleaf, pages: &[Page]) -> Index {
    let mut symbols = Vec::new();
    let mut links = Vec::new();
    let mut xref_pages = Vec::new();
    for page in pages {
        let mut found =
            Found { page, anchors: Vec::new(), symbols: &mut symbols, links: &mut links };
        found.blocks(&page.content);
        xref_pages.push(XrefPage {
            id: page.id.clone(),
            title: page.title.clone(),
            aliases: Vec::new(),
            anchors: found.anchors,
        });
    }
    let xref_symbols = symbols
        .iter()
        .map(|symbol| XrefSymbol {
            name: symbol.name.clone(),
            kind: symbol.kind,
            page: symbol.page.clone(),
            anchor: symbol.anchor.clone(),
            chip: symbol.chip.clone(),
        })
        .collect();
    Index {
        xref: Xref {
            schema: SchemaVersion,
            id: docleaf.id.clone(),
            version: docleaf.version.clone(),
            pages: xref_pages,
            symbols: xref_symbols,
        },
        symbols: Symbols { schema: SchemaVersion, symbols },
        links: Links { schema: SchemaVersion, links },
    }
}

struct Found<'a> {
    page: &'a Page,
    anchors: Vec<XrefAnchor>,
    symbols: &'a mut Vec<Symbol>,
    links: &'a mut Vec<PageLink>,
}

impl Found<'_> {
    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            self.block(block);
        }
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Heading { level: _, anchor, children } => {
                self.anchor(anchor, plain_text(children).trim());
                self.inlines(children);
            }
            Block::Paragraph { children } => self.inlines(children),
            Block::List { ordered: _, items } => {
                items.iter().for_each(|item| self.blocks(&item.children));
            }
            Block::Table { rows } => {
                rows.iter().flatten().for_each(|cell| self.blocks(&cell.children));
            }
            Block::Note { kind: _, children } => self.blocks(children),
            Block::Tabs { tabs } => tabs.iter().for_each(|tab| self.blocks(&tab.children)),
            Block::Symbol { name, kind, anchor, signature, chip, children } => {
                self.anchor(anchor, name);
                self.symbols.push(Symbol {
                    name: name.clone(),
                    kind: *kind,
                    signature: signature.clone(),
                    page: self.page.id.clone(),
                    anchor: anchor.clone(),
                    chip: chip.clone(),
                });
                self.blocks(children);
            }
            Block::Code { .. } | Block::Image { .. } | Block::Html { .. } => {}
        }
    }

    fn inlines(&mut self, inlines: &[Inline]) {
        for inline in inlines {
            match inline {
                Inline::Link { target, children, source } => {
                    self.links.push(PageLink {
                        page: self.page.id.clone(),
                        target: target.clone(),
                        source: source.clone(),
                    });
                    self.inlines(children);
                }
                Inline::Emphasis { children } | Inline::Strong { children } => {
                    self.inlines(children);
                }
                Inline::Text { .. }
                | Inline::Code { .. }
                | Inline::Image { .. }
                | Inline::Break {}
                | Inline::Html { .. } => {}
            }
        }
    }

    fn anchor(&mut self, id: &str, title: &str) {
        self.anchors.push(XrefAnchor {
            id: id.to_owned(),
            title: title.to_owned(),
            aliases: Vec::new(),
        });
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn link(line: u32) -> Value {
        json!({
            "type": "link", "children": [],
            "ref": { "kind": "leaf", "leaf": "other" },
            "source": { "file": "a.h", "line": line }
        })
    }

    fn paragraph(line: u32) -> Value {
        json!({ "type": "paragraph", "children": [link(line)] })
    }

    fn index(content: Value) -> Index {
        let docleaf = Docleaf::from_yaml(
            "{ schema: 1, id: api, version: '1', title: A, owner: t, sources: [] }",
        )
        .unwrap();
        let page = json!({ "schema": 1, "id": "clock", "title": "Clock", "content": content });
        read(&docleaf, &[serde_json::from_value(page).unwrap()])
    }

    #[test]
    fn symbols_are_listed_with_their_page_and_anchor() {
        let index = index(json!([{
            "type": "symbol", "name": "clock_on", "kind": "function", "anchor": "clock-on",
            "signature": "void clock_on(void)", "chip": "efr32mg24", "children": [paragraph(1)]
        }]));
        assert_eq!(
            serde_json::to_value(&index.symbols.symbols).unwrap(),
            json!([{
                "name": "clock_on", "kind": "function", "signature": "void clock_on(void)",
                "page": "clock", "anchor": "clock-on", "chip": "efr32mg24"
            }])
        );
        assert_eq!(
            serde_json::to_value(&index.xref).unwrap(),
            json!({
                "schema": 1, "id": "api", "version": "1",
                "pages": [{ "id": "clock", "title": "Clock", "anchors": [
                    { "id": "clock-on", "title": "clock_on" }
                ] }],
                "symbols": [{
                    "name": "clock_on", "kind": "function", "page": "clock",
                    "anchor": "clock-on", "chip": "efr32mg24"
                }]
            })
        );
        assert_eq!(index.links.links.len(), 1);
    }

    #[test]
    fn links_are_found_in_every_kind_of_content() {
        let index = index(json!([
            { "type": "heading", "level": 1, "anchor": "a", "children": [link(1)] },
            paragraph(2),
            { "type": "list", "ordered": false, "items": [{ "children": [paragraph(3)] }] },
            { "type": "table", "rows": [[{ "header": false, "children": [paragraph(4)] }]] },
            { "type": "note", "kind": "note", "children": [paragraph(5)] },
            { "type": "tabs", "tabs": [{ "title": "t", "children": [paragraph(6)] }] },
            { "type": "paragraph", "children": [
                { "type": "emphasis", "children": [
                    { "type": "strong", "children": [link(7)] }
                ] }
            ] }
        ]));
        let lines: Vec<_> = index.links.links.iter().map(|link| link.source.line).collect();
        assert_eq!(lines, [1, 2, 3, 4, 5, 6, 7]);
    }
}
