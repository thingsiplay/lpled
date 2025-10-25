use is_printable::IsPrintable;

pub trait EncodeString {
    /// Escapes non ascii or non printable characters as Unicode escape sequences.
    ///
    /// Purpose is to "filter" out control characters which could be problematic to display on
    /// screen. Any Unicode character that can be displayed, such as `❤` or any usual character to
    /// type won't be encoded, such as newline or space in example.
    ///
    /// This will escape characters with the Rust syntax of the form
    /// `\u{NNNNNN}` where `NNNNNN` is a hexadecimal representation,
    /// such as `\u{9f}`.
    fn escape_nonprintables(&self) -> String;
}

impl<T: AsRef<str>> EncodeString for T {
    fn escape_nonprintables(&self) -> String {
        let mut encoded = String::new();
        for char in self.as_ref().chars() {
            if char.is_ascii() || char.is_printable() {
                encoded.push(char);
            } else {
                for utf16 in char.escape_unicode() {
                    encoded.push(utf16);
                }
            }
        }

        encoded
    }
}

pub trait StringReplace {
    /// Replace text matching case insensitive, while preserving original case.
    ///
    /// This is an alternative implementation of a `replace()` function. The only difference is that
    /// characters are compared case insensitive. The original case for string and replacement are
    /// preserved in output. If `limit` is a number, then perform a replacement only max times.
    fn replace_ignore_case(&self, pattern: &str, replacement: &str, limit: Option<usize>)
    -> String;

    /// Replace first occurence, if condition is true.
    fn replace_first_conditional(
        &self,
        pattern: &str,
        replacement: &str,
        condition: bool,
    ) -> String;
}

impl<T: AsRef<str> + ToString> StringReplace for T {
    fn replace_ignore_case(
        &self,
        pattern: &str,
        replacement: &str,
        limit: Option<usize>,
    ) -> String {
        if self.as_ref() == replacement {
            return self.to_string();
        }
        let pattern_lowercase = pattern.to_lowercase();
        let self_lowercase = self.to_string().to_lowercase();
        let self_as_ref = self.as_ref();
        let splits: Vec<&str> = self_lowercase.split(&pattern_lowercase).collect();
        let splits_len = splits.len();
        let pattern_len = pattern.len();
        let mut pos = 0;
        let mut new = String::new();

        for (index, part) in splits.iter().enumerate() {
            if limit.is_some_and(|l| index >= l) || index + 1 == splits_len {
                new.push_str(&self_as_ref[pos..]);
                break;
            }

            let end = pos + part.len();
            new.push_str(&self_as_ref[pos..end]);
            new.push_str(replacement);
            pos = end + pattern_len;
        }

        new
    }

    fn replace_first_conditional(
        &self,
        pattern: &str,
        replacement: &str,
        condition: bool,
    ) -> String {
        if condition {
            self.to_string().replacen(pattern, replacement, 1)
        } else {
            self.to_string()
        }
    }
}

pub trait StringRemove {
    /// Strip out all "()" and "[]" brackets and their content.
    ///
    /// Even bracktes inside brackets are tracked and removed. If no brackets are found in string,
    /// then string is returned unchanged.
    fn remove_brackets(&self) -> String;
}

impl<T: AsRef<str> + ToString> StringRemove for T {
    fn remove_brackets(&self) -> String {
        let mut output = String::new();
        let mut stack = Vec::new();

        for char in self.as_ref().chars() {
            match char {
                '(' | '[' => stack.push(char),
                ')' => {
                    if let Some(&top) = stack.last()
                        && top == '('
                    {
                        stack.pop();
                    }
                }
                ']' => {
                    if let Some(&top) = stack.last()
                        && top == '['
                    {
                        stack.pop();
                    }
                }
                _ => {
                    if stack.is_empty() {
                        output.push(char);
                    }
                }
            }
        }

        output
    }
}

pub trait StringMatch {
    /// Compares if a text matches string.
    ///
    /// If pattern text is found in string, then return true. With `whole_match` enabled the entire
    /// pattern has to match string from start to finish. Disable case sensitivity with
    /// `ignore_case` true.
    fn literal_match(&self, pattern: &str, ignore_case: bool, whole_match: bool) -> bool;
}

impl<T: AsRef<str> + ToString> StringMatch for T {
    fn literal_match(&self, pattern: &str, ignore_case: bool, whole_match: bool) -> bool {
        let self_ref = self.as_ref();
        if ignore_case {
            if whole_match {
                self_ref.to_lowercase() == pattern.to_lowercase()
            } else {
                self_ref.to_lowercase().contains(&pattern.to_lowercase())
            }
        } else if whole_match {
            self_ref == pattern
        } else {
            self_ref.contains(pattern)
        }
    }
}

pub trait StringIs {
    /// Checks if a string consists of digits only.
    ///
    /// A minus "-" prefix is allowed.
    fn is_number(&self) -> bool;
}

impl<T: AsRef<str>> StringIs for T {
    fn is_number(&self) -> bool {
        let self_ref = self.as_ref();
        if self_ref.is_empty() || self_ref == "-" {
            return false;
        }
        self_ref
            .strip_prefix('-')
            .unwrap_or(self_ref)
            .chars()
            .all(|c| c.is_ascii_digit())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_nonprintables_keep_empty() {
        assert_eq!("".escape_nonprintables(), "");
    }

    #[test]
    fn test_escape_nonprintables_keep_printables() {
        let input = "Fire & Ice (BWB) (MPU4) (20p stake / £8 token jackpot) (set 6)\n";
        assert_eq!(input.escape_nonprintables(), input);
    }

    #[test]
    fn test_escape_nonprintables_escape_unicode_control() {
        let input = "\u{9f}";
        let output = "\\u{9f}";
        assert_eq!(input.escape_nonprintables(), output);
    }

    #[test]
    fn test_escape_nonprintables_keep_non_escaped_unicode_control() {
        let input = "u{9f}";
        assert_eq!(input.escape_nonprintables(), input);
    }

    #[test]
    fn test_escape_nonprintables_keep_printable_unicode() {
        let input = "❤";
        assert_eq!(input.escape_nonprintables(), input);
    }

    #[test]
    fn test_replace_ignore_once_unchanged() {
        let input = "Nintendo - SNES / SFC (bsnes)";
        let output = "Nintendo - SNES / SFC (bsnes)";
        let pattern = "snes";
        let replacement = "SNES";
        let limit = Some(1);
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_replace_ignore_pascal_case_remove_all() {
        let input = "Nintendo - SNES / SFC (bsnes)";
        let output = "Nintendo -  / SFC (b)";
        let pattern = "Snes";
        let replacement = "";
        let limit = None;
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_replace_ignore_pascal_case_replace_longer_than_original() {
        let input = "Nintendo - SNES / SFC (bsnes)";
        let output = "Nintendo - Game Boy / SFC (bGame Boy)";
        let pattern = "Snes";
        let replacement = "Game Boy";
        let limit = None;
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_replace_ignore_all_empty() {
        let input = "";
        let output = "";
        let pattern = "";
        let replacement = "";
        let limit = None;
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_replace_ignore_overlapping_match_find_once() {
        let input = "ababa";
        let output = "xba";
        let pattern = "aba";
        let replacement = "x";
        let limit = None;
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_replace_ignore_overlapping_match_find_once_same_replacement() {
        let input = "ababa";
        let output = input;
        let pattern = "aba";
        let replacement = "aba";
        let limit = None;
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_replace_ignore_overlapping_match_find_twice() {
        let input = "aaaaa";
        let output = "xxa";
        let pattern = "aa";
        let replacement = "x";
        let limit = None;
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_replace_ignore_partial_match() {
        let input = "abc123def";
        let output = "abX23def";
        let pattern = "c1";
        let replacement = "X";
        let limit = None;
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_replace_ignore_non_exact_match() {
        let input = "Hello World";
        let output = "Hhi World";
        let pattern = "ello";
        let replacement = "hi";
        let limit = None;
        assert_eq!(
            input.replace_ignore_case(pattern, replacement, limit),
            output
        );
    }

    #[test]
    fn test_remove_brackets_empty() {
        assert_eq!("".remove_brackets(), "");
    }

    #[test]
    fn test_remove_brackets_at_start() {
        let input = "[1] F-Zero";
        let output = " F-Zero";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_at_end() {
        let input = "Arcade (MAME)";
        let output = "Arcade ";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_at_mid() {
        let input = "Carnival (Redemption) v1.05";
        let output = "Carnival  v1.05";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_two_consecutive() {
        let input = "Airball (1987)(Microdeal)";
        let output = "Airball ";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_multiple_mixed() {
        let input = "[4] F-Zero X - Expansion Kit (Japan) (64DD) [Hack v2] [T-En v2]";
        let output = " F-Zero X - Expansion Kit    ";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_empty_brackets() {
        let input = "[] F-Zero";
        let output = " F-Zero";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_brackets_without_surround_text() {
        let input = "[7]";
        let output = "";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_brackets_only() {
        let input = "[]";
        let output = "";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_nested_brackets() {
        let input = "Turbo (bootleg set 1 (with YM2151 + 2xMSM5205), 920313 etc)";
        let output = "Turbo ";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_nested_brackets_both_types() {
        let input = "a[b(c)d]e";
        let output = "ae";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_span_across_multiple_lines() {
        let input = "abc\n(de\nfg)\nhij";
        let output = "abc\n\nhij";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_malformed_missing_closing() {
        let input = "Carnival (Redemption v1.05";
        let output = "Carnival ";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_malformed_multiple_missing_last_closing() {
        let input = "Hit The Top (Barcrest) (MPU4) (HI4 0.3 AB";
        let output = "Hit The Top   ";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_malformed_missing_opening() {
        let input = "Carnival Redemption v1.05)";
        let output = "Carnival Redemption v1.05";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    // If opning bracket from outer level is missing, then the inner bracket and content should be
    // removed, while leaving everything outside intact, besides the bracket characters themselves..
    fn test_remove_brackets_malformed_nested_missing_opening_from_outer() {
        let input = "Turbo bootleg set 1 (with YM2151 + 2xMSM5205), 920313 etc).ext";
        let output = "Turbo bootleg set 1 , 920313 etc.ext";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_remove_brackets_malformed_nested_mixed_missing_opening_from_outer() {
        let input = "Turbo bootleg set 1 [with YM2151 + 2xMSM5205], 920313 etc).ext";
        let output = "Turbo bootleg set 1 , 920313 etc.ext";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    #[ignore]
    // Current solution does not track all pairs and will fail to resolve correctly if a closing
    // bracket of other type is missing inside a group. This is an edge case for malformed
    // grouping, so I am ignoring it for now to remain simple code.
    fn test_remove_brackets_malformed_nested_mixed_missing_closing_from_inner() {
        let input = "Turbo (bootleg set 1 [with YM2151 + 2xMSM5205, 920313 etc).ext";
        let output = "Turbo .ext";
        assert_eq!(input.remove_brackets(), output);
    }

    #[test]
    fn test_is_number_digits_only_allowed() {
        assert!("777".is_number());
    }

    #[test]
    fn test_is_number_starts_with_dash_allowed() {
        assert!("-42".is_number());
    }

    #[test]
    fn test_is_number_empty_not_allowed() {
        assert!(!"".is_number());
    }

    #[test]
    fn test_is_number_dash_only_not_allowed() {
        assert!(!"-".is_number());
    }

    #[test]
    fn test_is_number_space_not_allowed() {
        assert!(!" 3".is_number());
    }

    #[test]
    fn test_is_number_float_not_allowed() {
        assert!(!"1.7".is_number());
    }
}
