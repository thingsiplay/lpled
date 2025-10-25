#![allow(clippy::struct_excessive_bools)]

use regex::{Regex, RegexBuilder};

pub enum Pattern {
    LiteralText(String),
    Regex(Regex),
}

pub struct Filter {
    pub key: String,
    pub pattern: Pattern,
    pub replacement: Option<String>,
}

pub struct RetainItemGroup {
    pub filters: Vec<Filter>,
    pub options: RetainItemGroupOptions,
}

pub struct EditValueGroup {
    pub filters: Vec<Filter>,
    pub options: EditValueGroupOptions,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetainItemGroupOptions {
    pub invert_match: bool,
    pub literal_text: bool,
    pub ignore_case: bool,
    pub whole_match: bool,
    pub any_match: bool,
    pub ignore_brackets: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditValueGroupOptions {
    pub ignore_case: bool,
    pub literal_text: bool,
    pub whole_match: bool,
    pub edit_first: bool,
}

pub struct StripFilter {
    pub key: String,
}

pub struct StripValueGroup {
    pub filters: Vec<StripFilter>,
}

impl RetainItemGroup {
    /// Create a new set of filters with predefined options.
    #[must_use]
    pub fn new(options: RetainItemGroupOptions) -> Self {
        Self {
            filters: vec![],
            options,
        }
    }

    /// Add a single filter to the list of filters.
    ///
    /// `pattern` will be compiled as a Regex if the current active filter option `literal_text` is
    /// `false`. The Regex compilation is done based on the other available options. If
    /// `literal_text` is `true` then the string is taken as it without Regex compilation.
    ///
    /// # Errors
    ///
    /// Returns a `regex::Error` if the Regex pattern is not valid and can't be compiled.
    pub fn add_filter(&mut self, key: &str, pattern: &str) -> Result<(), regex::Error> {
        let pattern_type = if self.options.literal_text {
            Pattern::LiteralText(pattern.to_string())
        } else {
            Pattern::Regex(compile_regex(
                pattern,
                self.options.whole_match,
                self.options.ignore_case,
            )?)
        };
        self.filters.push(Filter {
            key: key.to_owned(),
            pattern: pattern_type,
            replacement: None,
        });

        Ok(())
    }
}

impl EditValueGroup {
    /// Create a new set of filters with predefined options.
    #[must_use]
    pub fn new(options: EditValueGroupOptions) -> Self {
        Self {
            filters: vec![],
            options,
        }
    }

    /// Add a single filter to the list of filters.
    ///
    /// `pattern` will be compiled as a Regex if the current active filter option `literal_text` is
    /// `false`. The Regex compilation is done based on the other available options. If
    /// `literal_text` is `true` then the string is taken as it without Regex compilation.
    ///
    /// # Errors
    ///
    /// Returns a `regex::Error` if the Regex pattern is not valid and can't be compiled.
    pub fn add_filter(
        &mut self,
        key: &str,
        pattern: &str,
        replacement: String,
    ) -> Result<(), regex::Error> {
        let pattern_type = if self.options.literal_text {
            Pattern::LiteralText(pattern.to_string())
        } else {
            Pattern::Regex(compile_regex(
                pattern,
                self.options.whole_match,
                self.options.ignore_case,
            )?)
        };
        self.filters.push(Filter {
            key: key.to_owned(),
            pattern: pattern_type,
            replacement: Some(replacement),
        });

        Ok(())
    }

    /// Add a single filter to the list of filters.
    ///
    /// Helper function to `add_filter()`, with a `pair` instead individual arguments. `pair`
    /// contains `pattern` and `replacement` and is split by the `separator`. An example `pair`
    /// would look like "key=replacement".
    ///
    /// # Errors
    ///
    /// Returns a `regex::Error` if the Regex pattern is not valid and can't be compiled.
    pub fn add_filter_pair(
        &mut self,
        key: &str,
        pair: &str,
        separator: &str,
    ) -> Result<(), regex::Error> {
        let (pattern, replacement) = pair.split_once(separator).unwrap_or((pair, ""));
        self.add_filter(key, pattern, replacement.to_string())?;

        Ok(())
    }
}

impl Default for StripValueGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl StripValueGroup {
    /// Create a new set of filters.
    #[must_use]
    pub fn new() -> Self {
        Self { filters: vec![] }
    }

    /// Add a single filter to the list of filters.
    pub fn add_filter(&mut self, key: &str) {
        self.filters.push(StripFilter {
            key: key.to_owned(),
        });
    }
}

/// Compile a pattern string into Regex object.
///
/// If `whole_match` is `true`, then add "^" to the beginning and "$" to the end of pattern before
/// compilation. If `ignore_case` is true, then use the `case_insensitive` option when compiling.
fn compile_regex(
    pattern: &str,
    whole_match: bool,
    ignore_case: bool,
) -> Result<Regex, regex::Error> {
    let pattern = if whole_match {
        format!(r"^{pattern}$")
    } else {
        pattern.to_string()
    };

    RegexBuilder::new(&pattern)
        .case_insensitive(ignore_case)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_retain_item_group_new() {
        let options = RetainItemGroupOptions {
            invert_match: false,
            literal_text: true,
            ignore_case: false,
            whole_match: true,
            any_match: false,
            ignore_brackets: false,
        };
        let group = RetainItemGroup::new(options.clone());

        assert_eq!(group.filters.len(), 0);
        assert_eq!(group.options, options);
    }

    #[test]
    fn test_retain_item_group_add_filter_literal_text() {
        let mut group = RetainItemGroup::new(RetainItemGroupOptions {
            literal_text: true,
            ignore_case: false,
            whole_match: false,
            invert_match: false,
            any_match: false,
            ignore_brackets: false,
        });
        let key = "key1";
        let pattern = "hello";
        group.add_filter(key, pattern).unwrap();

        assert_eq!(group.filters.len(), 1);
        match &group.filters[0].pattern {
            Pattern::LiteralText(s) => assert_eq!(s, pattern),
            _ => panic!("Expected LiteralText"),
        }
        assert_eq!(group.filters[0].key, key);
    }

    #[test]
    fn test_retain_item_group_add_filter_regex() {
        let mut group = RetainItemGroup::new(RetainItemGroupOptions {
            literal_text: false,
            ignore_case: false,
            whole_match: true,
            invert_match: false,
            any_match: false,
            ignore_brackets: false,
        });
        let key = "key1";
        let pattern = r"\d+";
        group.add_filter(key, pattern).unwrap();

        assert_eq!(group.filters.len(), 1);
        match &group.filters[0].pattern {
            Pattern::Regex(regex) => {
                let re = regex.as_str();
                assert!(re.starts_with("^"));
                assert!(re.ends_with("$"));
            }
            _ => panic!("Expected Regex"),
        }
    }

    #[test]
    fn test_retain_item_group_add_filter_regex_ignore_case() {
        let mut group = RetainItemGroup::new(RetainItemGroupOptions {
            literal_text: false,
            ignore_case: true,
            whole_match: false,
            invert_match: false,
            any_match: false,
            ignore_brackets: false,
        });
        let key = "key1";
        let pattern = "hello";
        group.add_filter(key, pattern).unwrap();

        match &group.filters[0].pattern {
            Pattern::Regex(regex) => {
                assert_eq!(regex.as_str(), pattern);
            }
            _ => panic!("Expected Regex"),
        }
    }

    #[test]
    fn test_retain_item_group_add_filter_invalid_regex() {
        let mut group = RetainItemGroup::new(RetainItemGroupOptions {
            literal_text: false,
            ignore_case: false,
            whole_match: false,
            invert_match: false,
            any_match: false,
            ignore_brackets: false,
        });
        let result = group.add_filter("key1", "[");

        assert!(result.is_err());
    }

    #[test]
    fn test_retain_item_group_add_filter_empty_pattern() {
        let mut group = RetainItemGroup::new(RetainItemGroupOptions {
            literal_text: false,
            ignore_case: false,
            whole_match: false,
            invert_match: false,
            any_match: false,
            ignore_brackets: false,
        });

        let key = "key1";
        let pattern = "";
        group.add_filter(key, pattern).unwrap();

        match &group.filters[0].pattern {
            Pattern::Regex(regex) => {
                assert_eq!(regex.as_str(), pattern);
            }
            _ => panic!("Expected Regex"),
        }
    }

    #[test]
    fn test_retain_item_group_add_multiple_filters() {
        let mut group = RetainItemGroup::new(RetainItemGroupOptions {
            literal_text: true,
            ignore_case: false,
            whole_match: false,
            invert_match: false,
            any_match: false,
            ignore_brackets: false,
        });
        let key1 = "key1";
        let key2 = "key2";
        group.add_filter(key1, "hello").unwrap();
        group.add_filter(key2, "world").unwrap();

        assert_eq!(group.filters.len(), 2);
        assert_eq!(group.filters[0].key, key1);
        assert_eq!(group.filters[1].key, key2);
    }

    #[test]
    fn test_edit_value_group_new() {
        let options = EditValueGroupOptions {
            ignore_case: true,
            literal_text: false,
            whole_match: true,
            edit_first: false,
        };
        let group = EditValueGroup::new(options.clone());

        assert_eq!(group.filters.len(), 0);
        assert_eq!(group.options, options);
    }

    #[test]
    fn test_edit_value_group_add_filter() {
        let mut group = EditValueGroup::new(EditValueGroupOptions {
            ignore_case: false,
            literal_text: false,
            whole_match: false,
            edit_first: false,
        });
        let key1 = "key1";
        let pattern1 = "pattern1";
        let replacement1 = "replaecement1";
        let result = group.add_filter(key1, pattern1, replacement1.to_string());

        assert!(result.is_ok());
        assert_eq!(group.filters.len(), 1);
        assert_eq!(group.filters[0].key, key1);
        assert_eq!(group.filters[0].replacement, Some(replacement1.to_string()));

        match &group.filters[0].pattern {
            Pattern::Regex(regex) => {
                assert_eq!(regex.as_str(), pattern1);
            }
            Pattern::LiteralText(_) => panic!("Expected Regex pattern"),
        }
    }

    #[test]
    fn test_edit_value_group_add_filter_literal_text() {
        let mut group = EditValueGroup::new(EditValueGroupOptions {
            ignore_case: false,
            literal_text: true,
            whole_match: false,
            edit_first: false,
        });
        let key1 = "key1";
        let pattern1 = "pattern1";
        let replacement1 = "replaecement1";
        let result = group.add_filter(key1, pattern1, replacement1.to_string());

        assert!(result.is_ok());
        assert_eq!(group.filters.len(), 1);
        assert_eq!(group.filters[0].key, key1);
        assert_eq!(group.filters[0].replacement, Some(replacement1.to_string()));

        match &group.filters[0].pattern {
            Pattern::LiteralText(pattern) => assert_eq!(pattern, pattern1),
            Pattern::Regex(_) => panic!("Expected LiteralText pattern"),
        }
    }

    #[test]
    fn test_edit_value_group_add_filter_pair() {
        let mut group = EditValueGroup::new(EditValueGroupOptions {
            ignore_case: false,
            literal_text: false,
            whole_match: false,
            edit_first: false,
        });
        let key1 = "key1";
        let pair1 = "pattern1=replacement1";
        let result = group.add_filter_pair(key1, pair1, "=");

        assert!(result.is_ok());
        assert_eq!(group.filters.len(), 1);
        assert_eq!(group.filters[0].key, key1);
        assert_eq!(
            group.filters[0].replacement,
            Some("replacement1".to_string())
        );
    }

    #[test]
    fn test_edit_value_group_add_filter_pair_no_separator() {
        let mut group = EditValueGroup::new(EditValueGroupOptions {
            ignore_case: false,
            literal_text: false,
            whole_match: false,
            edit_first: false,
        });
        let key1 = "key1";
        let pair1 = "pattern1";
        let result = group.add_filter_pair(key1, pair1, "=");

        assert!(result.is_ok());
        assert_eq!(group.filters.len(), 1);
        assert_eq!(group.filters[0].key, key1);
        assert_eq!(group.filters[0].replacement, Some("".to_string()));
    }

    #[test]
    fn test_strip_value_group_new() {
        let group = StripValueGroup::new();

        assert_eq!(group.filters.len(), 0);
    }

    #[test]
    fn test_strip_value_group_default() {
        let group = StripValueGroup::default();

        assert_eq!(group.filters.len(), 0);
    }

    #[test]
    fn test_strip_value_group_add_filter() {
        let mut group = StripValueGroup::new();

        let key1 = "key1";
        group.add_filter(key1);

        assert_eq!(group.filters.len(), 1);
        assert_eq!(group.filters[0].key, key1);
    }

    #[test]
    fn test_strip_value_group_add_multiple_filters() {
        let mut group = StripValueGroup::new();

        let key1 = "key1";
        let key2 = "key2";
        let key3 = "key3";
        group.add_filter(key1);
        group.add_filter(key2);
        group.add_filter(key3);

        assert_eq!(group.filters.len(), 3);
        assert_eq!(group.filters[0].key, key1);
        assert_eq!(group.filters[1].key, key2);
        assert_eq!(group.filters[2].key, key3);
    }
}
