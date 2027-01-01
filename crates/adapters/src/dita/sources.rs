use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use docbinder_model::SourcePos;
use percent_encoding::percent_decode_str;

use super::xml::Node;

pub(super) struct Sources<'a> {
    root: &'a Path,
    temporary: &'a Path,
    texts: RefCell<BTreeMap<String, Rc<str>>>,
}

impl<'a> Sources<'a> {
    pub(super) fn new(root: &'a Path, temporary: &'a Path) -> Self {
        Self { root, temporary, texts: RefCell::default() }
    }

    pub(super) fn path(&self, uri: &str) -> Option<String> {
        let file = file_of(uri)?;
        Some(file.strip_prefix(self.root).ok()?.to_str()?.to_owned())
    }

    pub(super) fn shown(&self, uri: &str) -> String {
        let Some(file) = file_of(uri) else { return uri.to_owned() };
        let root: Vec<Component> = self.root.components().collect();
        let parts: Vec<Component> = file.components().collect();
        let common = root.iter().zip(&parts).take_while(|(a, b)| a == b).count();
        let up = std::iter::repeat_n(Component::ParentDir, root.len() - common);
        let relative: PathBuf = up.chain(parts[common..].iter().copied()).collect();
        relative.display().to_string()
    }

    pub(super) fn place(&self, node: Node) -> Option<SourcePos> {
        let node = node.ancestors().find(|node| node.has_attribute("xtrc"))?;
        let (_, position) = node.attribute("xtrc")?.rsplit_once(';')?;
        let (line, column) = position.split_once(':')?;
        self.position(node.attribute("xtrf")?, line.parse().ok()?, column.parse().ok()?)
    }

    pub(super) fn position(&self, uri: &str, line: u32, column: u32) -> Option<SourcePos> {
        let file = self.path(uri)?;
        let line = tag_start(&self.text(&file), line, column).max(1);
        Some(SourcePos { file, line })
    }

    pub(super) fn without_directories(&self, text: &str) -> String {
        [self.root, self.temporary].iter().fold(text.to_owned(), |text, directory| {
            let directory = directory.display();
            text.replace(&format!("file:{directory}/"), "").replace(&format!("{directory}/"), "")
        })
    }

    fn text(&self, file: &str) -> Rc<str> {
        let read = || {
            let bytes = fs::read(self.root.join(file)).unwrap_or_default();
            String::from_utf8_lossy(&bytes).into()
        };
        Rc::clone(self.texts.borrow_mut().entry(file.to_owned()).or_insert_with(read))
    }
}

fn file_of(uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file:")?;
    let path = path.strip_prefix("//").unwrap_or(path);
    Some(PathBuf::from(percent_decode_str(path).decode_utf8().ok()?.as_ref()))
}

fn tag_start(text: &str, line: u32, column: u32) -> u32 {
    let mut number = line;
    let mut before = usize::try_from(column).unwrap_or(usize::MAX).saturating_sub(1);
    let lines: Vec<&str> = text.lines().take(usize::try_from(line).unwrap_or(0)).collect();
    if lines.len() != usize::try_from(line).unwrap_or(0) {
        return line;
    }
    for text in lines.iter().rev() {
        if text.chars().take(before).any(|c| c == '<') {
            return number;
        }
        number -= 1;
        before = usize::MAX;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_after_a_tag_becomes_the_line_where_the_tag_starts() {
        let text = "<a>\n<b\n  x='1'\n  y='2'>é<c/></b>\ntext\n</a>";
        for (line, column, start) in
            [(1, 4, 1), (4, 9, 2), (4, 14, 4), (6, 5, 6), (5, 3, 4), (9, 1, 9), (0, 0, 0)]
        {
            assert_eq!(tag_start(text, line, column), start, "{line}:{column}");
        }
    }

    #[test]
    fn messages_do_not_show_where_the_files_are() {
        let sources = Sources::new(Path::new("/docs/leaf"), Path::new("/tmp/x"));
        assert_eq!(
            sources.without_directories("file:/docs/leaf/a.dita /docs/leaf/b.c file:/tmp/x/c.md"),
            "a.dita b.c c.md"
        );
    }

    #[test]
    fn uris_become_paths() {
        let sources = Sources::new(Path::new("/docs/leaf"), Path::new("/tmp/x"));
        assert_eq!(sources.path("file:/docs/leaf/a%20b.dita").as_deref(), Some("a b.dita"));
        assert_eq!(sources.path("file:///docs/leaf/a.dita").as_deref(), Some("a.dita"));
        assert_eq!(sources.path("file:/docs/leaf2/a.dita"), None);
        assert_eq!(sources.path("https://example.com/a.dita"), None);
        assert_eq!(sources.shown("file:/docs/leaf2/a.dita"), "../leaf2/a.dita");
        assert_eq!(sources.shown("https://example.com/a.dita"), "https://example.com/a.dita");
    }
}
