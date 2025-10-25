use anyhow::anyhow;

use crate::string::StringIs;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Slice {
    pub start: Option<usize>,
    pub end: Option<usize>,
}

impl Slice {
    fn new(text: &str, len: usize) -> anyhow::Result<Self> {
        parse_slice(text, len)
    }
}

/// Convert a str of format "START..END" into Slice type with usize numbers..
///
/// Input format is something like a `"1..-2"` string . Result is a Slice object with `0` based
/// index numbers for use with Rusts object slices, such as `list[1..-2]`
///
/// Input `text` has a START and END part, separated by `".."`. Both parts are optional and will
/// default to `None`. If the separateor `".."` is missing, then END becomes the same as START.
///
/// A leading minus sign `"-"` for each side are optional to indicate a negative number. In that
/// case the total length from `len` is used to calculate position counting backwards. `-1` would
/// point to last element in a slice. `len` must the the number of all or last element of whatever
/// the Slice is associated with. `len` is responsible for counting negative numbers correctly.
///
/// Due to the resulting START and END values being optional, some custom logic to apply this on an
/// actual Rust slice is needed. In example a `None` value should be interpreted as "omitted"
/// value, so the Rust slice `list[3..]` can be used as such to read rest of a list.
///
/// # Errors
///
/// Returns an error if:
/// - START or END are not considered to be a number according to the function `string.is_number()`,
///   which means besides the optional leading minus sign `"-"` every character must be a digit.
/// - if START or END with len added would exceed the variables max capacity of `i64`-format,
///   or can't be converted into `usize`.
pub fn parse_slice<T: AsRef<str>>(text: T, len: usize) -> anyhow::Result<Slice> {
    let text = text.as_ref();
    let (start_str, end_str) = if text.contains("..") {
        let mut parts = text.splitn(2, "..");
        let s = parts.next().unwrap_or("");
        let e = parts.next().unwrap_or("");
        (s, e)
    } else {
        (text, text)
    };
    if !start_str.is_empty() && !start_str.is_number() {
        return Err(anyhow!("Slice start index not a number: '{start_str}'"));
    } else if !end_str.is_empty() && !end_str.is_number() {
        return Err(anyhow!("Slice end index not a number: '{end_str}'"));
    }

    let start = if start_str.is_empty() {
        None
    } else if start_str.starts_with('-') {
        let s: i64 = start_str.parse()?;
        let l: i64 = len.try_into()?;
        Some((l + s + 1).try_into()?)
    } else {
        Some(start_str.parse::<usize>()?)
    };

    let end = if end_str.is_empty() {
        None
    } else if end_str.starts_with('-') {
        let s: i64 = end_str.parse()?;
        let l: i64 = len.try_into()?;
        Some((l + s + 1).try_into()?)
    } else {
        Some(end_str.parse::<usize>()?)
    };

    Ok(Slice { start, end })
}

/// Convert a list of str of format "START..END" into Slice type.
///
/// A helper function that calls `string.parse_slice()`.
///
/// # Errors
///
/// Same errors as in standalone function `string.parse_slice()`.
pub fn parse_slices<T: AsRef<str>>(slices: &[T], len: usize) -> anyhow::Result<Vec<Slice>> {
    slices.iter().map(|s| Slice::new(s.as_ref(), len)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_slice_empty_list() {
        let list: [&'static str; 0] = [];
        let input = "0..";
        let output: [&'static str; 0] = [];
        let slice = Slice::new(input, list.len()).unwrap();
        assert!(slice.start.is_some());
        assert!(slice.end.is_none());
        let start = slice.start.unwrap();
        assert_eq!(list[start..], output)
    }

    #[test]
    fn test_parse_slice_third() {
        let list = ["a", "b", "c", "d", "e"];
        let input = "2..3";
        let output = ["c"];
        let slice = Slice::new(input, list.len()).unwrap();
        let start = slice.start.unwrap();
        let end = slice.end.unwrap();
        assert_eq!(list[start..end], output)
    }

    #[test]
    fn test_parse_slice_negative_end() {
        let list = ["a", "b", "c", "d", "e"];
        let input = "0..-2";
        let output = ["a", "b", "c", "d"];
        let slice = Slice::new(input, list.len()).unwrap();
        let start = slice.start.unwrap();
        let end = slice.end.unwrap();
        assert_eq!(list[start..end], output)
    }
}
