/// One command in the list of what somebody can type.
///
/// A hotel has two texts for each. The `description` is mostly how to type it, with a colon in
/// front, and then stands in the place of the bare word. The `help` says what it does. A description
/// that does so itself goes before that.
#[must_use]
pub fn describe(word: &str, description: &str, help: &str) -> String {
    let (typed, what) = if description.starts_with(':') {
        (description.to_owned(), help)
    } else if description.is_empty() {
        (format!(":{word}"), help)
    } else {
        (format!(":{word}"), description)
    };
    if what.is_empty() {
        format!("{typed}\r")
    } else {
        format!("{typed}\r{what}\r")
    }
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn a_description_is_how_to_type_it_or_what_it_does() {
        assert_eq!(describe("sit", "", ""), ":sit\r");
        assert_eq!(describe("sit", "", "Down."), ":sit\rDown.\r");
        assert_eq!(describe("sit", ":sit <where>", ""), ":sit <where>\r");
        assert_eq!(
            describe("sit", ":sit <where>", "Down."),
            ":sit <where>\rDown.\r"
        );
        assert_eq!(
            describe("sit", "Really down.", "Down."),
            ":sit\rReally down.\r"
        );
    }
}
