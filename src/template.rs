use crate::playlist::RetroArchPlaylist;

use regex::Regex;
use serde_json::{Map, Value};
use tinytemplate::TinyTemplate;

/// Convert a `template` into custom format by applying `RetroArchPlaylist` `data` onto it.
///
/// `template` is the user string with tags such as `"{items}{label}{/items}"` to be replaced by
/// the `playlist` `data`.
///
/// `total` is the number of all `items` elements in `playlist` when program started, before any
/// filters were applied. This is needed as a separate argument, because the program will use
/// filters to decimate entries, in which point it would be impossible to know how many original
/// entries were in the list.
///
/// For `escape_html`, look in description at function `create_tinytemplate()`.
///
/// For `comment_token`, look in description at function `remove_comments()`.
///
/// # Errors
///
/// For the Errors, look in description at function `create_tinytemplate()`.
pub fn process_template(
    playlist: &RetroArchPlaylist,
    template: &str,
    escape_html: bool,
    comment_token: &str,
    total: usize,
) -> anyhow::Result<String> {
    let mut haystack = remove_comments(template, comment_token);
    haystack = process_escape_sequences(&haystack);
    haystack = normalize_structure(&haystack);
    let (before, inner, after) = split_structure(&haystack);
    let first_line = haystack.lines().next().unwrap_or_default();
    let tiny = create_tinytemplate(&before, &inner, &after, first_line, escape_html)?;
    let (context, all_extracted_keys) =
        build_tinytemplate_context(&before, &inner, &after, playlist, total);
    let output = render_template_parts(&tiny, &context, &all_extracted_keys, playlist, total);

    Ok(output.trim_matches('\n').to_string())
}

// Removes all comments from input.
//
// A comment is detected as such by the `comment_token` string. Any text after and including the
// token is removed until end of line. If token starts at the line, then the entire line is removed
// with the line ending inclusive as well.
//
// The token requires a space on its left and right side to be recognizable. If its the first
// character of the line, then it only requires a space on its right.
//
// An empty `comment_token` will leave `haystack` unchanged.
fn remove_comments(haystack: &str, comment_token: &str) -> String {
    if !comment_token.is_empty() && haystack.contains(comment_token) {
        let space_token_space = format!(" {comment_token} ");
        let token_space = format!("{comment_token} ");
        haystack
            .lines()
            .filter_map(|line| {
                if line.starts_with(&token_space) {
                    None
                } else if let Some(pos) = line.find(&space_token_space) {
                    Some(&line[..pos])
                } else {
                    Some(line)
                }
            })
            .collect::<Vec<&str>>()
            .join("\n")
    } else {
        haystack.to_string()
    }
}

/// Replace escape sequences to characters.
///
/// `"\n"` is replaced by a real newline character, and `"\t"` by a tab character.
/// The `TinyTemplate` engine already covers standalone `"\\"`.
fn process_escape_sequences(haystack: &str) -> String {
    haystack
        .replace(r"\r\n", "\n")
        .replace(r"\n", "\n")
        .replace(r"\t", "\t")
}

/// Makes sure `"{items}"` tag and newline characters are normalized.
///
/// Adds missing `"{items}"` and `"{/items}"` and makes sure that newline characters are found at
/// the beginning or end of them. That way the extraction of all three parts should be straight
/// forward.
fn normalize_structure(haystack: &str) -> String {
    let mut output = haystack.to_string();

    // This dance with newlines is for making the "inner" part be very flexible on various file
    // formats and in the terminal. Note that in the end of the function all newline are
    // trimmed before and end of final string to output.
    if output.ends_with('\n') {
        output = output[..output.len() - 1].to_string();
    }
    if !output.contains("{items}") {
        output = format!("{}{output}", "{items}\n");
    }
    if !output.contains("{items}\n") {
        output = output.replacen("{items}", "{items}\n", 1);
    }
    if !output.contains("\n{items}\n") {
        output = output.replacen("{items}\n", "\n{items}\n", 1);
    }
    if !output.contains("{/items}") {
        output = format!("{output}{}", "\n{/items}");
    }
    if !output.contains("\n{/items}") {
        output = output.replacen("{/items}", "\n{/items}", 1);
    }
    if !output.contains("\n{/items}\n") {
        output = output.replacen("\n{/items}", "\n{/items}\n", 1);
    }

    output
}

/// Split structure into `before`, `inner` and `after`.
///
/// Returns a tuple of 3 Strings for the `before`, `inner` and `after` part of
/// `"before{items}inner{/items}after"`.
///
/// WORKAROUND: If the last character of a segment is a backslash, then a space
/// is added, as otherwise the underlying `TinyTemplate` engine seem to fail.
fn split_structure(haystack: &str) -> (String, String, String) {
    if haystack.contains("{items}") {
        let (before, rest) = haystack.split_once("\n{items}").unwrap_or_default();
        let (inner, after) = rest.split_once("\n{/items}").unwrap_or_default();

        // (before.to_string(), inner.to_string(), after.to_string())
        (
            add_space_if_last_backslash(before),
            add_space_if_last_backslash(inner),
            add_space_if_last_backslash(after),
        )
    } else {
        (
            add_space_if_last_backslash(haystack),
            String::new(),
            String::new(),
        )
    }
}

fn add_space_if_last_backslash(text: &str) -> String {
    if text.ends_with('\\') {
        format!("{text} ")
    } else {
        text.to_string()
    }
}

/// Find all custom key names in a text.
///
/// Key names in a template are formatted as `"{key}"`. This searches the string for all occurences
/// of such a pattern and creates a list out of it.
///
/// # Important
///
/// Nested braces are not supported, such as `{key1{key2}}`, which would produce wrong results
/// without failing. The calling program should make sure that extracted key names do not contain
/// unwanted characters such as braces.
fn collect_keynames(text: &str) -> Vec<&str> {
    let re =
        Regex::new(r"\{([^}]+)\}").expect("Error! Failed to compile regex for collect_keynames.");
    re.captures_iter(text)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str()))
        .collect()
}

/// Create tiny template engine with template names based on `before`, `inner` and `after` seqments
///
/// Each segment gets its own template name configuration.
///
/// If option `escape_html` is `true`, then the characters will be escaped for use with HTML and
/// XML. Alternatively if `escape_html` is `false`, the HTML mode can be still forced by two
/// requirements:
///     - `first_line` needs to start with character `'<'`,
///     - `first_line` must contain either `"html"` or `"xml"`
///
/// # Errors
///
/// Can fail parsing the `template` in `before`, `inner` or `after` due to malformed user input
/// string. This can happen in example if no closing `'}'` brace for its opening tag is found.
fn create_tinytemplate<'a>(
    before: &'a str,
    inner: &'a str,
    after: &'a str,
    first_line: &'a str,
    escape_html: bool,
) -> anyhow::Result<TinyTemplate<'a>> {
    let mut tiny = TinyTemplate::new();

    if escape_html
        || first_line.starts_with('<')
            && (first_line.to_lowercase().contains("html")
                || first_line.to_lowercase().contains("xml"))
    {
        tiny.set_default_formatter(&tinytemplate::format);
    } else {
        tiny.set_default_formatter(&tinytemplate::format_unescaped);
    }
    tiny.add_template("before", before)?;
    tiny.add_template("inner", inner)?;
    tiny.add_template("after", after)?;

    Ok(tiny)
}

/// Create tinytemplate context with custom `keys` and `values`.
///
/// All `key` and `value` data are extracted from available `data` and added to `context.`
/// Alongside with empty `value` for `keys` that are not found in `data`. Afterwards some
/// predefined fixed `key` value `value` pairs are added automatically too.
///
/// Returns a tuple of `context` and a list of all extracted `keys` from template segments.
fn build_tinytemplate_context<'a>(
    before: &'a str,
    inner: &'a str,
    after: &'a str,
    playlist: &RetroArchPlaylist,
    total: usize,
) -> (Map<String, Value>, Vec<&'a str>) {
    let mut usable_key_names: Vec<&str> = vec![];
    let mut context = Map::new();
    for (key, value) in &playlist.data {
        if key != "items" {
            context.insert(key.to_string(), value.clone());
            usable_key_names.push(key);
        }
    }

    // Add non existent keys with default value, so context continues parsing without panic.
    let mut all_extracted_keys: Vec<&str> = vec![];
    all_extracted_keys.extend(collect_keynames(before));
    all_extracted_keys.extend(collect_keynames(inner));
    all_extracted_keys.extend(collect_keynames(after));
    for key in &all_extracted_keys {
        if !usable_key_names.contains(key) {
            context.insert((*key).to_string(), "".into());
        }
    }

    let count = playlist.len();
    context.insert("count".to_string(), count.into());
    context.insert("total".to_string(), total.into());

    (context, all_extracted_keys)
}

/// Apply template to the context and build output string.
///
/// All `keys` and `values` for all template parts are evaluated and rendered into final converted
/// String form.
///
/// `context` is previously created adding all `keys` and `values` that should be known and usable
/// in the template.
///
/// `all_extracted_keys` is a list of `key` names as strings previously extracted from `before`,
/// `inner` and `after`. They are either added ffffffinto the `output` if they appear in `data`,
/// otherwise they are added with an empty string as default `value`.
fn render_template_parts(
    tiny: &TinyTemplate,
    context: &Map<String, Value>,
    all_extracted_keys: &[&str],
    playlist: &RetroArchPlaylist,
    total: usize,
) -> String {
    let mut output = String::new();
    output.push_str(&tiny.render("before", &context).unwrap_or_default());
    if let Some(Value::Array(items)) = playlist.data.get("items") {
        let count = playlist.len();
        for (pos, item) in items.iter().enumerate() {
            if let Some(object) = item.as_object() {
                let mut cloned_object = object.clone();
                for key in all_extracted_keys {
                    let key = (*key).to_string();
                    if !cloned_object.contains_key(&key) {
                        cloned_object.insert(key.clone(), "".into());
                    }
                    cloned_object.insert("pos".to_string(), (pos + 1).to_string().into());
                }
                cloned_object.insert("count".to_string(), count.into());
                cloned_object.insert("total".to_string(), total.to_string().into());
                output.push_str(&tiny.render("inner", &cloned_object).unwrap_or_default());
            }
        }
    }
    output.push_str(&tiny.render("after", &context).unwrap_or_default());

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::playlist::RetroArchPlaylist;

    #[test]
    fn test_remove_comments_basic_comment_removal() {
        let input = "code here // comment\nmore code";
        let result = remove_comments(input, "//");
        assert_eq!(result, "code here\nmore code");
    }

    #[test]
    fn test_remove_comments_full_line_comment() {
        let input = "code here\n// comment\nmore code";
        let result = remove_comments(input, "//");
        assert_eq!(result, "code here\nmore code");
    }

    #[test]
    fn test_remove_comments_no_comments() {
        let input = "code here\nmore code";
        let result = remove_comments(input, "//");
        assert_eq!(result, "code here\nmore code");
    }

    #[test]
    fn test_remove_comments_token_at_line_start() {
        let input = "code here\n//comment\nmore code";
        let result = remove_comments(input, "//");
        assert_eq!(result, "code here\n//comment\nmore code");
    }

    #[test]
    fn test_remove_comments_token_not_surrounded_by_spaces() {
        let input = "code//comment\nmore code";
        let result = remove_comments(input, "//");
        assert_eq!(result, "code//comment\nmore code");
    }

    #[test]
    fn test_remove_comments_multiple_comments() {
        let input = "code // first\n// second\nthird // third";
        let result = remove_comments(input, "//");
        assert_eq!(result, "code\nthird");
    }

    #[test]
    fn test_process_escape_sequences_newline() {
        let input = "line1\\nline2";
        let result = process_escape_sequences(input);
        assert_eq!(result, "line1\nline2");
    }

    #[test]
    fn test_process_escape_sequences_tab() {
        let input = "col1\\tcol2";
        let result = process_escape_sequences(input);
        assert_eq!(result, "col1\tcol2");
    }

    #[test]
    fn test_process_escape_sequences_multiple() {
        let input = "line1\\n\\tline2";
        let result = process_escape_sequences(input);
        assert_eq!(result, "line1\n\tline2");
    }

    #[test]
    fn test_process_escape_sequences_last_backslash() {
        let input = "line1\\nline2\\";
        let result = process_escape_sequences(input);
        assert_eq!(result, "line1\nline2\\");
    }

    #[test]
    fn test_process_escape_sequences_no_escapes() {
        let input = "normal text without escapes";
        let result = process_escape_sequences(input);
        assert_eq!(result, "normal text without escapes");
    }

    #[test]
    fn test_process_escape_sequences_empty_string() {
        let input = "";
        let result = process_escape_sequences(input);
        assert_eq!(result, "");
    }

    #[test]
    fn test_normalize_structure_no_items_tag() {
        let input = "some content";
        let result = normalize_structure(input);
        assert_eq!(result, "\n{items}\nsome content\n{/items}\n");
    }

    #[test]
    fn test_normalize_structure_has_items_tag() {
        let input = "{items}\nsome content";
        let result = normalize_structure(input);
        assert_eq!(result, "\n{items}\nsome content\n{/items}\n");
    }

    #[test]
    fn test_normalize_structure_has_closing_tag() {
        let input = "some content\n{/items}";
        let result = normalize_structure(input);
        assert_eq!(result, "\n{items}\nsome content\n{/items}\n");
    }

    #[test]
    fn test_normalize_structure_complete_structure() {
        let input = "{items}\nsome content\n{/items}";
        let result = normalize_structure(input);
        assert_eq!(result, "\n{items}\nsome content\n{/items}\n");
    }

    #[test]
    fn test_normalize_structure_trailing_newline() {
        let input = "some content\n";
        let result = normalize_structure(input);
        assert_eq!(result, "\n{items}\nsome content\n{/items}\n");
    }

    #[test]
    fn test_split_structure_complete() {
        let input = "before\n{items}\ninner\n{/items}after";
        let (before, inner, after) = split_structure(input);
        assert_eq!(before, "before");
        assert_eq!(inner, "\ninner");
        assert_eq!(after, "after");
    }

    #[test]
    fn test_split_structure_no_items() {
        let input = "before\nafter";
        let (before, inner, after) = split_structure(input);
        assert_eq!(before, "before\nafter");
        assert_eq!(inner, "");
        assert_eq!(after, "");
    }

    #[test]
    fn test_split_structure_only_before_and_inner() {
        let input = "before\n{items}\ninner\n{/items}";
        let (before, inner, after) = split_structure(input);
        assert_eq!(before, "before");
        assert_eq!(inner, "\ninner");
        assert_eq!(after, "");
    }

    #[test]
    fn test_collect_keynames_basic() {
        let text = "Hello {name}, welcome to {place}!";
        let result = collect_keynames(text);
        assert_eq!(result, vec!["name", "place"]);
    }

    #[test]
    fn test_collect_keynames_no_keys() {
        let text = "Hello world, this is a test";
        let result = collect_keynames(text);
        assert_eq!(result, Vec::<&str>::new());
    }

    #[test]
    fn test_collect_keynames_single_key() {
        let text = "{single}";
        let result = collect_keynames(text);
        assert_eq!(result, vec!["single"]);
    }

    #[test]
    fn test_collect_keynames_empty_braces() {
        let text = "Hello {} world";
        let result = collect_keynames(text);
        assert!(result.is_empty());
    }

    #[test]
    #[ignore]
    // Nested braces are not supported.
    fn test_collect_keynames_nested_braces() {
        let text = "Hello {user{name}} world";
        let result = collect_keynames(text);
        assert_eq!(result, vec!["user{name}"]);
    }

    #[test]
    fn test_collect_keynames_duplicate_keys() {
        let text = "{name} and {name} are friends";
        let result = collect_keynames(text);
        assert_eq!(result, vec!["name", "name"]);
    }

    #[test]
    fn test_collect_keynames_special_characters() {
        let text = "{user_name} and {user-name} and {user.name}";
        let result = collect_keynames(text);
        assert_eq!(result, vec!["user_name", "user-name", "user.name"]);
    }

    #[test]
    fn test_collect_keynames_complex_pattern() {
        let text = "Hello {first_name}, your {user_id} is {active_status}";
        let result = collect_keynames(text);
        assert_eq!(result, vec!["first_name", "user_id", "active_status"]);
    }

    #[test]
    fn test_process_template_empty_playlist() -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": []
                }"#,
            )?,
        };
        let template = "{label}";
        let total = playlist.data["items"].as_array().unwrap().len();
        assert_eq!(total, 0);
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(result, "");

        Ok(())
    }

    #[test]
    fn test_process_template_single_entry_without_items_tag() -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/atarist/atarist_tosec_stx/Airball (1987)(Microdeal).stx",
    "label": "Airball (1987)(Microdeal)",
    "core_path": "/home/tuncay/.config/retroarch/cores/hatari_libretro.so",
    "core_name": "Atari - ST/STE/TT/Falcon (Hatari)",
    "crc32": "00000000|crc",
    "db_name": "Atari - ST - TOSEC - Disk Protected.lpl"
}
                    ]
                }"#,
            )?,
        };
        let template = "{label}";
        let output = "Airball (1987)(Microdeal)";
        let total = playlist.data["items"].as_array().unwrap().len();
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(total, 1);
        assert_eq!(result, output);

        Ok(())
    }

    #[test]
    fn test_process_template_multiple_entries_without_items_tag() -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/atarist/atarist_tosec_stx/Airball (1987)(Microdeal).stx",
    "label": "Airball (1987)(Microdeal)",
    "core_path": "/home/tuncay/.config/retroarch/cores/hatari_libretro.so",
    "core_name": "Atari - ST/STE/TT/Falcon (Hatari)",
    "crc32": "00000000|crc",
    "db_name": "Atari - ST - TOSEC - Disk Protected.lpl"
},
{
    "path": "/home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64",
    "label": "Conker's Bad Fur Day (USA)",
    "core_path": "/home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so",
    "core_name": "Nintendo - Nintendo 64 (Mupen64Plus-Next)",
    "crc32": "CE8CC172|crc",
    "db_name": "Nintendo - Nintendo 64.lpl"
}
                    ]
                }"#,
            )?,
        };
        let template = "{label}";
        let output = "Airball (1987)(Microdeal)\nConker's Bad Fur Day (USA)";
        let total = playlist.data["items"].as_array().unwrap().len();
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(total, 2);
        assert_eq!(result, output);

        Ok(())
    }

    #[test]
    fn test_process_template_multiple_entries_with_opening_items_tag_with_before()
    -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/atarist/atarist_tosec_stx/Airball (1987)(Microdeal).stx",
    "label": "Airball (1987)(Microdeal)",
    "core_path": "/home/tuncay/.config/retroarch/cores/hatari_libretro.so",
    "core_name": "Atari - ST/STE/TT/Falcon (Hatari)",
    "crc32": "00000000|crc",
    "db_name": "Atari - ST - TOSEC - Disk Protected.lpl"
},
{
    "path": "/home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64",
    "label": "Conker's Bad Fur Day (USA)",
    "core_path": "/home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so",
    "core_name": "Nintendo - Nintendo 64 (Mupen64Plus-Next)",
    "crc32": "CE8CC172|crc",
    "db_name": "Nintendo - Nintendo 64.lpl"
}
                    ]
                }"#,
            )?,
        };
        let template = "HEADER{items}{label}";
        let output = "HEADER\nAirball (1987)(Microdeal)\nConker's Bad Fur Day (USA)";
        let total = playlist.data["items"].as_array().unwrap().len();
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(total, 2);
        assert_eq!(result, output);

        Ok(())
    }

    #[test]
    fn test_process_template_single_entry_without_items_tag_escape_html()
    -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64",
    "label": "Conker's Bad Fur Day (USA)",
    "core_path": "/home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so",
    "core_name": "Nintendo - Nintendo 64 (Mupen64Plus-Next)",
    "crc32": "CE8CC172|crc",
    "db_name": "Nintendo - Nintendo 64.lpl"
}
                    ]
                }"#,
            )?,
        };
        let template = "{label}";
        let output = "Conker&#39;s Bad Fur Day (USA)";
        let total = playlist.data["items"].as_array().unwrap().len();
        let result = process_template(&playlist, template, true, "#", total)?;
        assert_eq!(total, 1);
        assert_eq!(result, output);

        Ok(())
    }

    #[test]
    fn test_process_template_single_entry_empty_template() -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64",
    "label": "Conker's Bad Fur Day (USA)",
    "core_path": "/home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so",
    "core_name": "Nintendo - Nintendo 64 (Mupen64Plus-Next)",
    "crc32": "CE8CC172|crc",
    "db_name": "Nintendo - Nintendo 64.lpl"
}
                    ]
                }"#,
            )?,
        };
        let template = "";
        let output = "";
        let total = playlist.data["items"].as_array().unwrap().len();
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(total, 1);
        assert_eq!(result, output);

        Ok(())
    }

    #[test]
    fn test_process_template_single_entry_without_items_tag_text_only() -> Result<(), anyhow::Error>
    {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64",
    "label": "Conker's Bad Fur Day (USA)",
    "core_path": "/home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so",
    "core_name": "Nintendo - Nintendo 64 (Mupen64Plus-Next)",
    "crc32": "CE8CC172|crc",
    "db_name": "Nintendo - Nintendo 64.lpl"
}
                    ]
                }"#,
            )?,
        };
        let template = "Static text only";
        let output = "Static text only";
        let total = playlist.data["items"].as_array().unwrap().len();
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(total, 1);
        assert_eq!(result, output);

        Ok(())
    }

    #[test]
    fn test_process_template_multiple_entries_format_ini() -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/atarist/atarist_tosec_stx/Airball (1987)(Microdeal).stx",
    "label": "Airball (1987)(Microdeal)",
    "core_path": "/home/tuncay/.config/retroarch/cores/hatari_libretro.so",
    "core_name": "Atari - ST/STE/TT/Falcon (Hatari)",
    "crc32": "00000000|crc",
    "db_name": "Atari - ST - TOSEC - Disk Protected.lpl"
},
{
    "path": "/home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64",
    "label": "Conker's Bad Fur Day (USA)",
    "core_path": "/home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so",
    "core_name": "Nintendo - Nintendo 64 (Mupen64Plus-Next)",
    "crc32": "CE8CC172|crc",
    "db_name": "Nintendo - Nintendo 64.lpl"
}
                    ]
                }"#,
            )?,
        };
        let template = r#"{items}

[{pos}]
path = {path}
label = {label}
core_path = {core_path}
core_name = {core_name}
crc32 = {crc32}
db_name = {db_name}
origin = {origin}
{/items}"#;
        let output = r#"[1]
path = /home/tuncay/Emulation/Roms/atarist/atarist_tosec_stx/Airball (1987)(Microdeal).stx
label = Airball (1987)(Microdeal)
core_path = /home/tuncay/.config/retroarch/cores/hatari_libretro.so
core_name = Atari - ST/STE/TT/Falcon (Hatari)
crc32 = 00000000|crc
db_name = Atari - ST - TOSEC - Disk Protected.lpl
origin = 

[2]
path = /home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64
label = Conker's Bad Fur Day (USA)
core_path = /home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so
core_name = Nintendo - Nintendo 64 (Mupen64Plus-Next)
crc32 = CE8CC172|crc
db_name = Nintendo - Nintendo 64.lpl
origin = "#;
        let total = playlist.data["items"].as_array().unwrap().len();
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(total, 2);
        assert_eq!(result, output);

        Ok(())
    }

    #[test]
    fn test_process_template_multiple_entries_format_html() -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/atarist/atarist_tosec_stx/Airball (1987)(Microdeal).stx",
    "label": "Airball (1987)(Microdeal)",
    "core_path": "/home/tuncay/.config/retroarch/cores/hatari_libretro.so",
    "core_name": "Atari - ST/STE/TT/Falcon (Hatari)",
    "crc32": "00000000|crc",
    "db_name": "Atari - ST - TOSEC - Disk Protected.lpl"
},
{
    "path": "/home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64",
    "label": "Conker's Bad Fur Day (USA)",
    "core_path": "/home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so",
    "core_name": "Nintendo - Nintendo 64 (Mupen64Plus-Next)",
    "crc32": "CE8CC172|crc",
    "db_name": "Nintendo - Nintendo 64.lpl"
}
                    ]
                }"#,
            )?,
        };

        let template = r#"<!DOCTYPE HTML>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>LPL Editor HTML template</title>
</head>
<body>
    <p>Total: {total}</p>
    <ul>{items}
        <li>{label}</li>{/items}
    </ul>
</body>
</html>"#;

        let output = r#"<!DOCTYPE HTML>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>LPL Editor HTML template</title>
</head>
<body>
    <p>Total: 2</p>
    <ul>
        <li>Airball (1987)(Microdeal)</li>
        <li>Conker&#39;s Bad Fur Day (USA)</li>
    </ul>
</body>
</html>"#;
        let total = playlist.data["items"].as_array().unwrap().len();
        // NOTE: escape_html is set to false, but the auto recognition from template header forces
        // to encode and escape as html.
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(total, 2);
        assert_eq!(result, output);

        Ok(())
    }

    #[test]
    fn test_process_template_single_entry_non_existent_key() -> Result<(), anyhow::Error> {
        let playlist = RetroArchPlaylist {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": [
{
    "path": "/home/tuncay/Emulation/Roms/n64/n64_nointro/Conker's Bad Fur Day (USA).z64",
    "label": "Conker's Bad Fur Day (USA)",
    "core_path": "/home/tuncay/.config/retroarch/cores/mupen64plus_next_libretro.so",
    "core_name": "Nintendo - Nintendo 64 (Mupen64Plus-Next)",
    "crc32": "CE8CC172|crc",
    "db_name": "Nintendo - Nintendo 64.lpl"
}
                    ]
                }"#,
            )?,
        };
        let template = "{items}{nonexistent}{/items}";
        let output = "";
        let total = playlist.data["items"].as_array().unwrap().len();
        let result = process_template(&playlist, template, false, "#", total)?;
        assert_eq!(total, 1);
        assert_eq!(result, output);

        Ok(())
    }
}
