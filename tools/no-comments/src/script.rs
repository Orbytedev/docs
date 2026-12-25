use std::path::Path;

pub(crate) fn is_directive(comment: &str, path: &Path) -> bool {
    comment == "// prettier-ignore" && path.starts_with("ui")
}

pub(crate) fn is_doc(comment: &str) -> bool {
    comment.starts_with("/**") && comment != "/**/"
}
