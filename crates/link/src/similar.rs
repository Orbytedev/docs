const LETTERS_PER_MISTAKE: usize = 3;

pub(crate) fn closest<'a>(
    written: &str,
    names: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let lowercase = written.to_lowercase();
    let letters = written.chars().count();
    let mistakes_allowed = (letters / LETTERS_PER_MISTAKE).max(1);
    names
        .into_iter()
        .filter(|name| *name != written)
        .map(|name| (strsim::osa_distance(&lowercase, &name.to_lowercase()), name))
        .filter(|(mistakes, _)| *mistakes <= mistakes_allowed && *mistakes < letters)
        .min()
        .map(|(_, name)| name)
}

pub(crate) fn did_you_mean(names: &[&str]) -> Option<String> {
    let names: Vec<_> = names.iter().map(|name| format!("\"{name}\"")).collect();
    (!names.is_empty()).then(|| format!("did you mean {}?", join(&names, "or")))
}

pub(crate) fn join(items: &[String], conjunction: &str) -> String {
    match items {
        [rest @ .., last] if !rest.is_empty() => {
            format!("{} {conjunction} {last}", rest.join(", "))
        }
        _ => items.concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longer_names_may_have_more_mistakes() {
        for (written, name, is_close) in [
            ("ab", "ac", true),
            ("ab", "cd", false),
            ("a", "b", false),
            ("header", "haeder", true),
            ("header", "hdr", false),
            ("header", "HEADER", true),
            ("header", "header", false),
        ] {
            assert_eq!(closest(written, [name]).is_some(), is_close, "{written} {name}");
        }
    }

    #[test]
    fn the_name_with_the_fewest_mistakes_wins() {
        assert_eq!(closest("network", ["netwrks", "networks", "networkx"]), Some("networks"));
    }

    #[test]
    fn items_are_joined_like_in_a_sentence() {
        let join = |items: &[&str]| {
            join(&items.iter().map(|item| (*item).to_owned()).collect::<Vec<_>>(), "or")
        };
        assert_eq!(join(&["a"]), "a");
        assert_eq!(join(&["a", "b"]), "a or b");
        assert_eq!(join(&["a", "b", "c"]), "a, b or c");
    }
}
