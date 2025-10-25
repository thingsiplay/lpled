use std::borrow::{Borrow, Cow};
use std::collections::HashSet;
use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::io;
use std::path::PathBuf;
use std::process::Command;

use crate::filter::{EditValueGroup, Pattern, RetainItemGroup, StripValueGroup};
use crate::path::ResolvePath;
use crate::path::StringFromPath;
use crate::slice;
use crate::string::{StringMatch, StringRemove, StringReplace};
use crate::template;

use anyhow::{Context, anyhow};
use colored_json::{ColoredFormatter, PrettyFormatter};
use json_value_merge::Merge;
use nucleo_picker::{PickerOptions, render::StrRenderer};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct RetroArchPlaylist {
    pub origin: Option<PathBuf>,
    pub data: serde_json::Map<String, serde_json::Value>,
}

impl Default for RetroArchPlaylist {
    /// Create default Playlist with a standard header, empty items and no origin.
    ///
    /// # Panics
    ///
    /// Will panic, if the preconfigured default JSON string could not be parsed into a JSON data.
    /// This should not happen, as it is a string baked into the program.
    fn default() -> Self {
        Self {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "version": "1.5",
                    "default_core_path": "",
                    "default_core_name": "",
                    "label_display_mode": 0,
                    "right_thumbnail_mode": 0,
                    "left_thumbnail_mode": 0,
                    "thumbnail_match_mode": 0,
                    "sort_mode": 0,
                    "items": []
                }"#,
            )
            .expect("Failed to parse default playlist JSON"),
        }
    }
}

impl RetroArchPlaylist {
    /// Create an almost empty Playlist, without header and no origin, but an empty items.
    ///
    /// # Panics
    ///
    /// Will panic, if the preconfigured default JSON string could not be parsed into a JSON data.
    /// This should not happen, as it is a string baked into the program.
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: None,
            data: serde_json::from_str(
                r#"{
                    "items": []
                }"#,
            )
            .expect("Failed to parse new playlist JSON"),
        }
    }

    /// Read `RetroArch` playlist from path and parse as JSON.
    ///
    /// # Errors
    ///
    /// Fails and returns an Error if `path` does not exist on the filesystem. It fails also if
    /// file content is not valid UTF-8 encoded.
    /// Returns error if content of the file cannot be parsed and converted into JSON object.
    pub fn load(&mut self, path: &PathBuf) -> io::Result<()> {
        let fullpath = path.fullpath()?;
        let json = fs::read_to_string(&fullpath)?;
        self.origin = Some(fullpath);
        self.data = serde_json::from_str(&json)?;

        Ok(())
    }

    /// Read `RetroArch` playlist as a string from stdin and parse as JSON.
    ///
    /// # Errors
    ///
    /// Fails and returns an Error if the stdin stream is not valid UTF-8 encoded.
    /// Returns error if content of the file cannot be parsed and converted into JSON object.
    pub fn load_from_stdin(&mut self) -> io::Result<()> {
        let reader = io::stdin();
        let json = io::read_to_string(reader)?;
        self.data = serde_json::from_str(&json)?;

        Ok(())
    }

    /// Convert internal JSON data into a pretty formatted string.
    ///
    /// If `formatter_settings` is set, then convert into into pretty formatted string with
    /// terminal colors or other formatting applied to it.
    ///
    /// # Errors
    ///
    /// Can fail and return an Error, if for example the internal data contains non String keys.
    pub fn export_json(
        &self,
        formatter_settings: Option<ColoredFormatter<PrettyFormatter<'_>>>,
    ) -> io::Result<String> {
        if let Some(formatter) = formatter_settings {
            Ok(formatter.to_colored_json_auto(&self.data)?)
        } else {
            Ok(serde_json::to_string_pretty(&self.data)?)
        }
    }

    // pub fn export_colored_json(&self) -> io::Result<String> {
    //     let formatter = ColoredFormatter::with_styler(
    //         PrettyFormatter::new(),
    //         Styler {
    //             ..Default::default()
    //         },
    //     );
    //
    //     Ok(formatter.to_colored_json_auto(&self.data)?)
    // }

    /// Convert internal JSON data into custom output format with templates.
    ///
    /// Function is a forwarding call to `template::process_template`. Look in module `template`
    /// for more information.
    ///
    /// # Errors
    ///
    /// As this function is a forwarding call, it also inherits all possible `Errors` from it.
    pub fn export_template(
        &self,
        template: &str,
        escape_html: bool,
        comment_token: &str,
        total: usize,
    ) -> anyhow::Result<String> {
        template::process_template(self, template, escape_html, comment_token, total)
    }

    /// Adds to each game item an `origin` `key`, with the path from `RetroArchPlaylist` `origin`.
    ///
    /// `key` is only inserted if its missing or overwritten if it is another type then String.
    pub fn add_origin_key_to_items(&mut self) {
        if let Some(items) = self.data.get_mut("items").and_then(|v| v.as_array_mut()) {
            let origin = Value::String(match &self.origin {
                Some(path) => path.as_string(),
                None => String::new(),
            });
            for item in items.iter_mut() {
                if !item.get("origin").is_some_and(Value::is_string) {
                    item["origin"] = origin.clone();
                }
            }
        }
    }

    /// Add or update a custom `key` to the header area.
    ///
    /// The header in this context is the global `key` area outside `items`.
    ///
    /// A missing `key` is added, otherwise an existing value updated. The `update` value will be
    /// converted into a Number type, if its purely numerical. Otherwise its a String. This is
    /// important for `key` values that needs to be a number without quotes, such as `sort_mode: 1`.
    ///
    /// # Errors
    ///
    /// Returns an Error if name of the `key` is not a valid key name validated by
    /// `is_valid_key_name()`.
    pub fn set_key_to_global_header(&mut self, key: &str, update: &str) -> anyhow::Result<()> {
        if !is_valid_key_name(key) {
            return Err(anyhow!("Key name to set is not valid: '{key}'"));
        }
        if self.data.contains_key(key) {
            self.data[key] = match update.parse::<usize>() {
                Ok(num) => num.into(),
                Err(_) => update.into(),
            };
        } else {
            self.data.insert(
                key.to_string(),
                match update.parse::<usize>() {
                    Ok(num) => num.into(),
                    Err(_) => update.into(),
                },
            );
        }

        Ok(())
    }

    /// Add a custom `key` if missing or update if its empty value to each game item.
    ///
    /// The key is only added if its missing. If it's existing, then it depends on the existing
    /// value if its updated or not. The value is only updated, if its currently an empty String,
    /// otherwise its original value is left intact.
    ///
    /// # Errors
    ///
    /// Returns an Error if name of the `key` is not a valid key name validated by
    /// `is_valid_key_name()`.
    pub fn add_or_update_empty_key_to_items(
        &mut self,
        key: &str,
        update: &str,
    ) -> anyhow::Result<()> {
        if !is_valid_key_name(key) {
            return Err(anyhow!("Key name to set is not valid: '{key}'"));
        }
        if let Some(items) = self.data.get_mut("items").and_then(|v| v.as_array_mut()) {
            for item in items {
                if let Some(value) = item.get(key) {
                    if value.as_string() == "" {
                        item[key] = update.into();
                    }
                } else {
                    item[key] = update.into();
                }
            }
        }

        Ok(())
    }

    /// Deletes any `key`/`value` pair by name of `key` from all game items.
    ///
    /// `keys` is a list of key names to look for. Any existing `key` is removed permanently from
    /// that game item entry.
    pub fn remove_keys_from_items(&mut self, keys: &[String]) {
        if let Some(items) = self.data.get_mut("items").and_then(|v| v.as_array_mut()) {
            for item in items {
                if let Some(object) = item.as_object_mut() {
                    for key in keys {
                        object.remove(key);
                    }
                }
            }
        }
    }

    /// Read `value` as a string from a `key` in a game `item`.
    ///
    /// `item` is a single `serde_json::Value` from a `RetroArchPlaylist` `items` list to read from.
    ///
    /// `key` is the name of the `key` such as `label` to lookup. Non existent `key` defaults to an
    /// empty `value`.
    ///
    /// If `raw` is `true`, then read thVe value as it is. Otherwise if `raw` is `false`, then read
    /// value by interpolation. Interpolation is a process to replace default values:
    /// If `core_path` is set to `"DETECT"`, then read `default_core_path` from header instead.
    /// If `core_name` is set to `"DETECT"`, then read `default_core_name` from header instead.
    /// If `label` is empty, then read `path` `key` and get the filename part instead as a default
    /// `value`.
    /// If `crc32` is empty, then use default `value` of `"00000000|crc"` instead as a default
    /// `value`.
    #[must_use]
    pub fn get_string_from_item<'a>(
        &'a self,
        item: &'a Value,
        key: &str,
        raw: bool,
    ) -> Cow<'a, str> {
        match item.get(key) {
            Some(raw_value) => {
                if raw {
                    raw_value.as_borrowed()
                } else if key == "core_path" {
                    if raw_value == "DETECT"
                        && let Some(value) = self.data.get("default_core_path")
                    {
                        value.as_borrowed()
                    } else {
                        raw_value.as_borrowed()
                    }
                } else if key == "core_name" {
                    if raw_value == "DETECT"
                        && let Some(value) = self.data.get("default_core_name")
                    {
                        value.as_borrowed()
                    } else {
                        raw_value.as_borrowed()
                    }
                } else if key == "label" {
                    if raw_value == "" {
                        if let Some(path) = item.get("path") {
                            Cow::Owned(PathBuf::from(path.as_str().unwrap_or("")).stem_as_string())
                        } else {
                            Cow::Borrowed("")
                        }
                    } else {
                        raw_value.as_borrowed()
                    }
                } else if key == "crc32" {
                    if raw_value == "" {
                        Cow::Borrowed("00000000|crc")
                    } else {
                        raw_value.as_borrowed()
                    }
                } else {
                    raw_value.as_borrowed()
                }
            }
            None => Cow::Borrowed(""),
        }
    }

    /// Interpolate and replace default `values` in each game `items` `keys`.
    ///
    /// Basically replace `raw` `values` with default `values` if missing, empty or set to
    /// `DETECT`, depending on the `key`.
    /// If `core_path` is set to `"DETECT"`, then read `default_core_path` from header instead.
    /// If `core_name` is set to `"DETECT"`, then read `default_core_name` from header instead.
    /// If `label` is empty, then read `path` `key` and get the filename part instead as a default
    /// `value`.
    /// If `crc32` is empty, then use default `value` of `"00000000|crc"` instead as a default
    /// `value`.
    pub fn apply_default_values(&mut self) {
        let default_core_path = if let Some(default) = self.data.get("default_core_path") {
            default.to_owned()
        } else {
            Value::String(String::new())
        };
        let default_core_name = if let Some(default) = self.data.get("default_core_name") {
            default.to_owned()
        } else {
            Value::String(String::new())
        };
        let default_crc32 = Value::String("00000000|crc".to_string());
        if let Some(items) = self.data.get_mut("items").and_then(|v| v.as_array_mut()) {
            for item in items {
                if item["label"] == "" {
                    let label = if let Some(path) = item.get("path") {
                        PathBuf::from(path.as_str().unwrap_or("")).stem_as_string()
                    } else {
                        String::new()
                    };
                    item["label"] = Value::String(label);
                }
                if item["core_path"] == "DETECT" {
                    default_core_path.clone_into(&mut item["core_path"]);
                }
                if item["core_name"] == "DETECT" {
                    default_core_name.clone_into(&mut item["core_name"]);
                }
                if item["crc32"] == "" {
                    default_crc32.clone_into(&mut item["crc32"]);
                }
            }
        }
    }

    /// Combine and add `data` from another `addendum` `RetroArchPlaylist` into current.
    ///
    /// Existing `keys` in global header are updated by the new value from `addendum`.
    /// A missing `key` will be copied over from `addendum`.
    /// All `items` from `addendum` are copied over. An existing `item` is updated.
    /// The global header is always on top, and `items` always the last element.
    pub fn merge(&mut self, addendum: &RetroArchPlaylist) {
        if !self.data.contains_key("items") {
            self.data.insert("items".to_string(), Value::Array(vec![]));
        }
        let mut items = self.data["items"].take();
        self.data.remove("items");
        for (key, value) in &addendum.data {
            if key == "items" {
                continue;
            }
            self.data.insert(key.to_string(), value.clone());
        }
        if let Some(add_items) = addendum.data.get("items") {
            items.merge(add_items);
        }
        self.data.insert("items".to_string(), items);
    }

    /// Copy and add all `items` from another `addendum` `RetroArchPlaylist` into current.
    ///
    /// All `items` from `addendum` are copied over. An existing `item` is updated.
    pub fn append_items(&mut self, addendum: &RetroArchPlaylist) {
        if let Some(add_items) = addendum.data.get("items") {
            if let Some(self_items) = self.data.get_mut("items") {
                self_items.merge(add_items);
            } else {
                self.data.insert("items".to_string(), add_items.clone());
            }
        }
    }

    /// Filter to include or exclude `items`, if `rules` match on its keys.
    ///
    /// Filters from `rules` are compared to each `key` in each `item`. If any of the filter
    /// matches, then the entire `item` is included or excluded (depending on configuration of
    /// the `rules`). Duplicate `items` are included once only.
    ///
    /// If `raw` is true, then no interpolation of default values during `value` lookup for the
    /// key is performed, `value` is read literally.
    pub fn retain_items(&mut self, rules: &RetainItemGroup, raw: bool) {
        let mut filtered_items: Vec<Value> = Vec::new();
        let mut seen: HashSet<u64> = HashSet::new();
        let mut found: bool;

        let ignore_case = rules.options.ignore_case;
        let invert_match = rules.options.invert_match;
        let whole_match = rules.options.whole_match;
        let any_match = rules.options.any_match;
        let ignore_brackets = rules.options.ignore_brackets;

        if let Some(items) = self.data.get("items").and_then(|v| v.as_array()) {
            if items.len() > 50 {
                let capacity = (items.len() / 10).max(1); // Integer division, always at least 1
                filtered_items.reserve(capacity);
            }
            for item in items {
                let mut include = if any_match {
                    false // any filter can match
                } else {
                    true // all filters must match
                };
                for filter in &rules.filters {
                    let mut value = self.get_string_from_item(item, filter.key.as_str(), raw);
                    found = {
                        if ignore_brackets {
                            value = Cow::Owned(value.remove_brackets());
                        }
                        match &filter.pattern {
                            Pattern::LiteralText(pattern) => {
                                value.literal_match(pattern, ignore_case, whole_match)
                            }
                            Pattern::Regex(pattern) => pattern.is_match(value.borrow()),
                        }
                    };
                    if found {
                        if any_match {
                            include = true;
                            break;
                        }
                    } else if !any_match {
                        include = false;
                    }
                }
                include = if invert_match { !include } else { include };
                if include
                    && seen.insert(hash_item(
                        item,
                        &[
                            "crc32",
                            "path",
                            "db_name",
                            "label",
                            "core_name",
                            "core_path",
                        ],
                    ))
                {
                    filtered_items.push(item.clone());
                }
            }
            self.data["items"] = filtered_items.into();
        }
    }

    /// Update `values` in each `item` based on matching and replacement `rules` configuration.
    ///
    /// Every `key` in each `item` from the `rules` set is looked up and its `value` edited or
    /// replaced by the replacement defined in the associated filter.
    ///
    /// If `raw` is true, then no interpolation of default values during `value` lookup for the
    /// key is performed, `value` is read literally.
    pub fn replace_value(&mut self, rules: &EditValueGroup, raw: bool) {
        let mut edited_items: Vec<Value> = Vec::new();

        let ignore_case = rules.options.ignore_case;
        let whole_match = rules.options.whole_match;
        let edit_first = rules.options.edit_first;

        // NOTE: Slow workaround, because I could not work out how to deal with
        // ownership. Because .get_string_from_item() cannot immutably access self,
        // because its in a loop with self being mutably borrowed. And I want to
        // edit the item at the end and need item.get_mut() as well.
        let self_cloned = self.clone();

        if let Some(items) = self.data.get_mut("items").and_then(|v| v.as_array_mut()) {
            let empty_string = String::new();
            for item in items {
                for filter in &rules.filters {
                    let replacement = filter.replacement.as_ref().unwrap_or(&empty_string);
                    let original_value = self_cloned
                        .get_string_from_item(item, &filter.key, raw)
                        .to_string();
                    let new_value = match &filter.pattern {
                        Pattern::LiteralText(pattern) => {
                            if ignore_case {
                                replace_literal_text_ignore_case(
                                    original_value.as_ref(),
                                    pattern,
                                    replacement,
                                    whole_match,
                                    edit_first,
                                )
                            } else {
                                replace_literal_text(
                                    original_value.as_ref(),
                                    pattern,
                                    replacement,
                                    whole_match,
                                    edit_first,
                                )
                            }
                        }
                        Pattern::Regex(pattern) => {
                            // NOTE: Compiled regex already contains the whole_match and
                            // Ignore_case variables, as they are baked in.
                            if edit_first {
                                pattern.replace(&original_value, replacement).to_string()
                            } else {
                                pattern
                                    .replace_all(&original_value, replacement)
                                    .to_string()
                            }
                        }
                    };
                    if new_value != original_value
                        && let Some(Value::String(target)) = item.get_mut(&filter.key)
                    {
                        *target = new_value;
                    }
                }
                edited_items.push(item.clone());
            }
            self.data["items"] = edited_items.into();
        }
    }

    /// Remove all "()" and "[]" bracket pair and its content from `values` in `items`.
    pub fn strip_brackets(&mut self, rules: &StripValueGroup) {
        if let Some(items) = self.data.get_mut("items").and_then(|v| v.as_array_mut()) {
            for item in items {
                for filter in &rules.filters {
                    if let Some(Value::String(target)) = item.get_mut(&filter.key) {
                        *target = target.remove_brackets();
                    }
                }
            }
        }
    }

    /// Collapse multiple spaces to one and remove all surrounding spaces from `values` in `items`.
    pub fn strip_clean_whitespaces(&mut self, rules: &StripValueGroup) {
        if let Some(items) = self.data.get_mut("items").and_then(|v| v.as_array_mut()) {
            for item in items {
                for filter in &rules.filters {
                    if let Some(Value::String(target)) = item.get_mut(&filter.key) {
                        *target = target
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .trim()
                            .to_string();
                    }
                }
            }
        }
    }

    /// Keep only game `items` with their `path` pointing to existing (or missing) files.
    ///
    /// As a side-effect duplicate entries are excluded and added only once.
    fn filter_path_exist(&mut self, missing: bool) {
        let mut filtered_items: Vec<Value> = Vec::new();
        let mut seen: HashSet<u64> = HashSet::new();

        if let Some(items) = self.data.get("items").and_then(|v| v.as_array()) {
            filtered_items.reserve(items.len());
            for item in items {
                if let Some(path) = item["path"].as_str()
                    && seen.insert(hash_item(
                        item,
                        &["path", "origin", "crc32", "db_name", "core_name"],
                    ))
                    && PathBuf::from(path).is_file() != missing
                {
                    filtered_items.push(item.clone());
                }
            }
            self.data["items"] = Value::Array(filtered_items);
        }
    }

    /// Keep only game `items` with it's `path` pointing to existing files.
    pub fn retain_path_exist(&mut self) {
        self.filter_path_exist(false);
    }

    /// Keep only game `items` with it's `path` pointing to non existing files.
    pub fn retain_path_missing(&mut self) {
        self.filter_path_exist(true);
    }

    /// Reverse order of game `items`.
    pub fn invert_items(&mut self) {
        if let Some(Value::Array(items)) = self.data.get_mut("items") {
            items.reverse();
        }
    }

    /// Sort all game `items` by `value` from list of `keys`.
    ///
    /// Multiple `key` names can be specified, with the first `key` having highest priority. Any
    /// subsequent sorting will preserve and respect previous sorting. When in example `keys` is
    /// `["db_name", "label"]` then internally its like splitting up into two lists separated by
    /// `"db_name"` and sort them individually by `"label"`. At the end all lists are combined
    /// again.
    ///
    /// The comparison for sorting is always case-insensitive.
    ///
    /// As a side-effect the global header `key` `sort_mode` is automatically set to `2`, because
    /// `RetroArch` interprets that as a custom order.
    pub fn sort_items(&mut self, keys: &[String]) {
        if let Some(Value::Array(items)) = self.data.get_mut("items") {
            items.sort_by_key(|item| {
                keys.iter()
                    .map(|key| item[key].to_string().to_lowercase())
                    .collect::<Vec<_>>()
            });
        }
        // Note: sort_mode=2 in RetroArch is interpreted as custom order.
        if let Some(sort_mode) = self.data.get_mut("sort_mode") {
            *sort_mode = Value::Number(2.into());
        }
    }

    /// Remove all duplicate game `items` defined by `value` from list of `keys`.
    ///
    /// Only listed `keys` are considered when comparing game `items`. The order does not matter.
    /// Retain first `item` and exclude all duplicates after.
    ///
    /// In example if `keys` is set to `["path", "core_name"]`, then all game `item` entries with
    /// a same `path` can still be counted as unique, if their `core_name` is set to a different
    /// core. This can be useful if same Rom file is included multiple times with different set of
    /// `core` to run. In contrast, if `keys` is set to `["db_name"]`, then only one game entry
    /// from each database is included.
    ///
    /// Is `duplicates_only` set to `true`, then reverse the logic and collect duplicate game
    /// `items` only.
    pub fn retain_uniq_items(&mut self, keys: &[String], duplicates_only: bool) {
        if keys.is_empty() {
            return;
        }
        let keys = keys.iter().map(String::as_str).collect::<Vec<_>>();
        let mut filtered_items: Vec<Value> = Vec::new();
        let mut seen: HashSet<u64> = HashSet::new();
        if let Some(items) = self.data.get("items").and_then(|v| v.as_array()) {
            filtered_items.reserve(items.len());
            for item in items {
                if seen.insert(hash_item(item, &keys)) != duplicates_only {
                    filtered_items.push(item.clone());
                }
            }
            self.data["items"] = filtered_items.into();
        }
    }

    /// Truncates list of game `items` at given element number.
    ///
    /// If `count` is bigger than the number of available elements, then do not truncate.
    pub fn retain_max_count_items(&mut self, count: usize) {
        if let Some(items) = self.data.get("items").and_then(|v| v.as_array()) {
            let len = self.len();
            if count < len {
                self.data["items"] = items[..count].into();
            }
        }
    }

    /// Filters the "items" list to include only elements within the specified slice ranges.
    ///
    /// Each `"START..END"` range in `list_of_ranges` will be parsed into a `Slice` object, in
    /// order to retain the sliced parts with `slice_items()`.
    ///
    /// # Errors
    ///
    /// Same errors as in standalone function `string.parse_slice()`.
    pub fn retain_sliced_items(&mut self, list_of_ranges: &[String]) -> anyhow::Result<()> {
        let mut sliced_items: Vec<Value> = vec![];
        if let Some(items) = self.data.get("items").and_then(|v| v.as_array()) {
            for slice in slice::parse_slices(list_of_ranges, self.len())? {
                sliced_items.extend(slice_items(items, slice.start, slice.end));
            }
            self.data["items"] = Value::Array(sliced_items);
        }

        Ok(())
    }

    /// Filters the "items" list by interactive menu selecting a single entry.
    ///
    /// TUI for user selection of one game entry. If `keys` is empty, then all values for each game
    /// item is included in list for search matching. Otherwise only selected key names from `keys`
    /// list are included.
    ///
    /// Cancellation by `ESC` key will empty the `items`. Reasoning for this: The user committed to
    /// select and filter out a single entry. And if the operation is cancelled, it might be
    /// because none of the options were satisfactory. In one sense, "taking" an `ESC` as input,
    /// means "return me nothing".
    ///
    /// The underline menu system uses `nucleo_picker`:
    /// <https://github.com/autobib/nucleo-picker/blob/HEAD/USAGE.md>
    ///
    /// # Errors
    ///
    /// Can error when pick menu fails if `stderr` is not interactive or when user interrupts with
    /// `ctrl-c` shortcut.
    ///
    /// Menu will also error out when the underlying system `crossterm` fails.
    pub fn retain_pick_items(&mut self, keys: &[String], keep_on_esc: bool) -> io::Result<()> {
        let mut picker = PickerOptions::default().picker(StrRenderer);
        let injector = picker.injector();

        if let Some(items) = self.data.get("items").and_then(|v| v.as_array()) {
            let keys = if keys.is_empty() {
                &[
                    "path".to_string(),
                    "label".to_string(),
                    "core_path".to_string(),
                    "core_name".to_string(),
                    "crc32".to_string(),
                    "db_name".to_string(),
                    "origin".to_string(),
                ]
            } else {
                keys
            };

            // Build `String` for each `item` and add to list element.
            // `index` is added in front of each item. It will be later converted back to an
            // integer, to access the original data with full `item` information.
            let tab_delim = "   \t";
            for (index, item) in items.iter().enumerate() {
                let index_as_str = (index + 1).to_string();
                let index_as_str = index_as_str.as_str();
                if keys.len() == 1 {
                    if let Some(value) = item[&keys[0]].as_str() {
                        injector.push(format!("{index_as_str}{tab_delim}{value}"));
                    }
                } else {
                    let mut entry = String::new();
                    entry.push_str((index + 1).to_string().as_str());
                    for key in keys {
                        if let Some(value) = item[key].as_str() {
                            entry.push('\n');
                            entry.push_str(value);
                        }
                    }
                    if keys.len() > 2 {
                        entry.push('\n');
                    }
                    injector.push(entry);
                }
            }

            match picker.pick()? {
                Some(selected) => {
                    let index = selected
                        .replace_first_conditional(tab_delim, "\n", keys.len() == 1)
                        .lines()
                        .nth(0)
                        .unwrap_or("0")
                        .parse::<usize>()
                        .unwrap_or(0)
                        .saturating_sub(1);
                    self.data["items"] = items[index..=index].into();
                }
                None => {
                    if !keep_on_esc {
                        self.data["items"] = json!([]);
                    }
                }
            }
        }

        Ok(())
    }

    /// Return number of all game `items` elements.
    #[must_use]
    pub fn len(&self) -> usize {
        if let Some(items) = self.data.get("items").and_then(|v| v.as_array()) {
            items.len()
        } else {
            0
        }
    }

    /// Check if game `items` does not contain any element.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() > 0
    }

    /// Runs specified `RetroArch` command with first found game entry.
    ///
    /// `args` first element must be the name or path of the program to run. The rest of the `args`
    /// list is then appended as arguments to the program.
    ///
    /// Additional arguments are appended by extracting `"path"` and `"core_name"` from `items`, if
    /// not empty.
    ///
    /// The final command that is being executed for the game looks something like this:
    ///
    ///     "retroarch" -L "/path/to/core" "/path/to/game"
    ///
    /// On success output of `RetroArch` will be printed to stderr, not interferring with the
    /// regular stdout data.
    ///
    /// # Errors
    ///
    /// On failure either the failed command to run will be printed to stderr, or the status code
    /// if it's non `0`.
    pub fn launch(&self, args: &[String]) -> anyhow::Result<()> {
        let command = self.retroarch_command_builder(args);
        RetroArchPlaylist::retroarch_command_run(command)?;

        Ok(())
    }

    /// Builds the command for use with `launch()`.
    fn retroarch_command_builder(&self, args: &[String]) -> Command {
        let default = String::from("retroarch");
        let name = args[0..=0].first().unwrap_or(&default);
        let mut command = Command::new(name);
        if args.len() > 1 {
            command.args(&args[1..]);
        }
        if let Some(items) = self.data.get("items").and_then(|v| v.as_array())
            && !items.is_empty()
        {
            let item = &items[0];
            command.arg("--libretro");
            let core_path = self.get_string_from_item(item, "core_path", true);
            command.arg(core_path.as_ref());
            let path = self.get_string_from_item(item, "path", true);
            command.arg(path.as_ref());
        }

        command
    }

    /// Executes the command for use with `launch()`.
    fn retroarch_command_run(command: Command) -> anyhow::Result<()> {
        let mut command = command;
        let output = command
            .output()
            .with_context(|| format!("Could not run RetroArch command: {command:?}"))?;

        if output.status.to_string() == *"exit status: 0" {
            eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        } else {
            return Err(anyhow!(
                "Could not run RetroArch. Status: {}",
                output.status
            ));
        }

        Ok(())
    }
}

pub trait ItemValue {
    /// Convert JSON Value to String.
    fn as_string(&self) -> String;

    /// Convert JSON Value to borrowed Cow str.
    fn as_borrowed(&self) -> Cow<'_, str>;
}

impl ItemValue for Value {
    fn as_string(&self) -> String {
        self.as_str().unwrap_or("").to_string()
    }

    fn as_borrowed(&self) -> Cow<'_, str> {
        Cow::Borrowed(self.as_str().unwrap_or(""))
    }
}

/// Calculate hash from a JSON Value by all `value` contents specified by key names.
///
/// `keys` is the list of all key names from the JSON Value, to consider the associated values
/// when building the hash.
fn hash_item(item: &Value, keys: &[&str]) -> u64 {
    let mut hasher = DefaultHasher::default();
    for &k in keys {
        if let Some(val) = item.get(k).and_then(|v| v.as_str()) {
            hasher.write(val.as_bytes());
        } else {
            hasher.write(b"");
        }
    }
    hasher.finish()
}

/// Replace text `pattern` in `haystack` with new `replacement`.
///
/// If `replace_once` is `true`, then only the first occurence is replaced. If `whole_match` is
/// `true`, then replace entire `haystack` with new `replacement`.
fn replace_literal_text(
    haystack: &str,
    pattern: &str,
    replacement: &str,
    whole_match: bool,
    replace_once: bool,
) -> String {
    if haystack.is_empty() {
        String::new()
    } else if pattern.is_empty() {
        haystack.to_string()
    } else if whole_match {
        if haystack == pattern {
            replacement.to_string()
        } else {
            haystack.to_string()
        }
    } else if replace_once {
        haystack.replacen(pattern, replacement, 1)
    } else {
        haystack.replace(pattern, replacement)
    }
}

/// Replace text `pattern` in `haystack` with new `replacement`, ignoring case differences.
///
/// If `replace_once` is `true`, then only the first occurence is replaced. If `whole_match` is
/// `true`, then replace entire `haystack` with new `replacement`.
fn replace_literal_text_ignore_case(
    haystack: &str,
    pattern: &str,
    replacement: &str,
    whole_match: bool,
    replace_once: bool,
) -> String {
    if haystack.is_empty() {
        String::new()
    } else if pattern.is_empty() {
        haystack.to_string()
    } else if whole_match {
        if haystack.to_lowercase() == pattern.to_lowercase() {
            replacement.to_string()
        } else {
            haystack.to_string()
        }
    } else if replace_once {
        haystack.replace_ignore_case(pattern, replacement, Some(1))
    } else {
        haystack.replace_ignore_case(pattern, replacement, None)
    }
}

/// Slice `items` array based on 1-based start and end indices.
///
/// `start_index` and `end_index` are treated as 1-based, where an index `1` refers to first
/// element.
///
/// `end_index` is inclusive, unlike typical Rust slices where end is usually exclusive. So to get
/// second entry only, both `start_index` AND `end_index` must be set to `2`.
///
/// Any index set to `None` or greater than last element, is interpreted as "rest of array".
fn slice_items(
    items: &[Value],
    start_index: Option<usize>,
    end_index: Option<usize>,
) -> Vec<Value> {
    let last = items.len();

    // Convert 1-based start_index to 0-based, or default to 0 if None or <= 0.
    let start0 = match start_index {
        Some(index) if index > 0 => (index - 1).min(last),
        _ => 0,
    };

    // Convert 1-based end_index to 0-based, with bounds checking and validation.
    // If end_index is less than start, then use start as end to avoid empty ranges.
    let end0 = match end_index {
        Some(index) if index > 0 => {
            if index < start0 {
                start0
            } else {
                index.min(last)
            }
        }
        _ => last,
    };

    match (start_index, end_index) {
        (None, Some(_)) => items[..end0].to_vec(),
        (Some(_), None) => items[start0..].to_vec(),
        (None, None) => items[..].to_vec(),
        _ => items[start0..end0].to_vec(),
    }
}

/// Checks if the `key` name is valid in a JSON data.
fn is_valid_key_name(key: &str) -> bool {
    !key.is_empty()
        && !key.chars().next().is_some_and(|c| c.is_ascii_digit())
        && key.is_ascii()
        && key.chars().all(|c| c.is_ascii_graphic())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn create_origin_test_playlist(origin: Option<PathBuf>) -> RetroArchPlaylist {
        let data = json!({
            "version": "1.5",
            "default_core_path": "",
            "default_core_name": "",
            "label_display_mode": 0,
            "right_thumbnail_mode": 0,
            "left_thumbnail_mode": 0,
            "thumbnail_match_mode": 0,
            "sort_mode": 0,
            "items": [
                {
                    "path": "/test/path1",
                    "label": "Test Game 1"
                },
                {
                    "path": "/test/path2",
                    "label": "Test Game 2"
                }
            ]
        })
        .as_object()
        .unwrap()
        .clone();

        RetroArchPlaylist { origin, data }
    }

    #[test]
    fn test_add_origin_key_to_items_with_origin() {
        let mut playlist = create_origin_test_playlist(Some(PathBuf::from("/test/origin.lpl")));
        playlist.add_origin_key_to_items();
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["origin"], "/test/origin.lpl");
        assert_eq!(items[1]["origin"], "/test/origin.lpl");
    }

    #[test]
    fn test_add_origin_key_to_items_without_origin() {
        let mut playlist = create_origin_test_playlist(None);
        playlist.add_origin_key_to_items();
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["origin"], "");
        assert_eq!(items[1]["origin"], "");
    }

    #[test]
    fn test_add_origin_key_to_items_with_existing_string_origin() {
        let mut playlist = create_origin_test_playlist(Some(PathBuf::from("/test/origin.lpl")));
        playlist.data["items"][0]["origin"] = json!("existing_origin");
        playlist.add_origin_key_to_items();
        assert_eq!(playlist.data["items"][0]["origin"], "existing_origin");
        assert_eq!(playlist.data["items"][1]["origin"], "/test/origin.lpl");
    }

    #[test]
    fn test_add_origin_key_to_items_with_non_string_origin() {
        let mut playlist = create_origin_test_playlist(Some(PathBuf::from("/test/origin.lpl")));
        playlist.data["items"][0]["origin"] = json!(123);
        playlist.add_origin_key_to_items();
        assert_eq!(playlist.data["items"][0]["origin"], "/test/origin.lpl");
        assert_eq!(playlist.data["items"][1]["origin"], "/test/origin.lpl");
    }

    fn create_set_key_test_playlist() -> RetroArchPlaylist {
        let data = json!({
            "version": "1.5",
            "default_core_path": "",
            "default_core_name": "",
            "label_display_mode": 0,
            "right_thumbnail_mode": 0,
            "left_thumbnail_mode": 0,
            "thumbnail_match_mode": 0,
            "sort_mode": 0,
            "items": []
        })
        .as_object()
        .unwrap()
        .clone();

        RetroArchPlaylist { origin: None, data }
    }

    #[test]
    fn test_set_key_to_global_header_valid_key_numeric_update() {
        let mut playlist = create_set_key_test_playlist();
        playlist.set_key_to_global_header("sort_mode", "5").unwrap();
        assert_eq!(playlist.data["sort_mode"], 5);
    }

    #[test]
    fn test_set_key_to_global_header_valid_key_string_update() {
        let mut playlist = create_set_key_test_playlist();
        playlist.set_key_to_global_header("version", "2.0").unwrap();
        assert_eq!(playlist.data["version"], "2.0");
    }

    #[test]
    fn test_set_key_to_global_header_invalid_key_empty() {
        let mut playlist = create_set_key_test_playlist();
        let result = playlist.set_key_to_global_header("", "value");
        assert!(result.is_err());
    }

    #[test]
    fn test_set_key_to_global_header_invalid_key_starts_with_digit() {
        let mut playlist = create_set_key_test_playlist();
        let result = playlist.set_key_to_global_header("1invalid", "value");
        assert!(result.is_err());
    }

    #[test]
    fn test_set_key_to_global_header_new_key() {
        let mut playlist = create_set_key_test_playlist();
        playlist
            .set_key_to_global_header("new_field", "100")
            .unwrap();
        assert_eq!(playlist.data["new_field"], 100);
    }

    #[test]
    fn test_set_key_to_global_header_existing_key_update() {
        let mut playlist = create_set_key_test_playlist();
        playlist
            .set_key_to_global_header("label_display_mode", "3")
            .unwrap();
        assert_eq!(playlist.data["label_display_mode"], 3);
    }

    fn create_add_update_test_playlist() -> RetroArchPlaylist {
        let mut data = serde_json::Map::new();
        data.insert("version".to_string(), json!("1.5"));
        data.insert(
            "items".to_string(),
            json!([
                {
                    "path": "/test/path1",
                    "label": "Test Game 1",
                    "core_path": "",
                    "core_name": "Test Core"
                },
                {
                    "path": "/test/path2",
                    "label": "Test Game 2",
                    "core_path": "/existing/core",
                    "core_name": ""
                }
            ]),
        );

        RetroArchPlaylist { origin: None, data }
    }

    #[test]
    fn test_add_or_update_empty_key_to_items_valid_key() {
        let mut playlist = create_add_update_test_playlist();
        playlist
            .add_or_update_empty_key_to_items("core_path", "/new/core")
            .unwrap();
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["core_path"], "/new/core");
        assert_eq!(items[1]["core_path"], "/existing/core");
    }

    #[test]
    fn test_add_or_update_empty_key_to_items_new_key() {
        let mut playlist = create_add_update_test_playlist();
        playlist
            .add_or_update_empty_key_to_items("new_field", "new_value")
            .unwrap();
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["new_field"], "new_value");
        assert_eq!(items[1]["new_field"], "new_value");
    }

    #[test]
    fn test_add_or_update_empty_key_to_items_invalid_key() {
        let mut playlist = create_add_update_test_playlist();
        let result = playlist.add_or_update_empty_key_to_items("1invalid", "/core");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Key name to set is not valid")
        );
    }

    #[test]
    fn test_add_or_update_empty_key_to_items_no_items() {
        let mut data = serde_json::Map::new();
        data.insert("version".to_string(), json!("1.5"));
        data.insert("items".to_string(), json!([]));
        let mut playlist = RetroArchPlaylist { origin: None, data };
        playlist
            .add_or_update_empty_key_to_items("core_path", "/new/core")
            .unwrap();
        // Should not panic or error
    }

    fn create_remove_keys_test_playlist() -> RetroArchPlaylist {
        let mut data = serde_json::Map::new();
        data.insert("version".to_string(), json!("1.5"));
        data.insert(
            "items".to_string(),
            json!([
                {
                    "path": "/test/path1",
                    "label": "Test Game 1",
                    "core_path": "/test/core1",
                    "core_name": "Test Core 1"
                },
                {
                    "path": "/test/path2",
                    "label": "Test Game 2",
                    "core_path": "/test/core2",
                    "core_name": "Test Core 2"
                }
            ]),
        );

        RetroArchPlaylist { origin: None, data }
    }

    #[test]
    fn test_remove_keys_from_items_existing_keys() {
        let mut playlist = create_remove_keys_test_playlist();
        playlist.remove_keys_from_items(&["core_path".to_string(), "core_name".to_string()]);
        let items = playlist.data["items"].as_array().unwrap();
        assert!(!items[0].as_object().unwrap().contains_key("core_path"));
        assert!(!items[0].as_object().unwrap().contains_key("core_name"));
        assert!(items[0].as_object().unwrap().contains_key("path"));
        assert!(items[0].as_object().unwrap().contains_key("label"));
    }

    #[test]
    fn test_remove_keys_from_items_nonexistent_keys() {
        let mut playlist = create_remove_keys_test_playlist();
        playlist.remove_keys_from_items(&["nonexistent".to_string()]);
        let items = playlist.data["items"].as_array().unwrap();
        assert!(items[0].as_object().unwrap().contains_key("path"));
    }

    #[test]
    fn test_remove_keys_from_items_empty_playlist() {
        let mut data = serde_json::Map::new();
        data.insert("version".to_string(), json!("1.5"));
        data.insert("items".to_string(), json!([]));
        let mut playlist = RetroArchPlaylist { origin: None, data };
        playlist.remove_keys_from_items(&["any_key".to_string()]);
        // Should not panic
    }

    #[test]
    fn test_remove_keys_from_items_mixed_keys() {
        let mut playlist = create_remove_keys_test_playlist();
        playlist.remove_keys_from_items(&[
            "path".to_string(),
            "nonexistent".to_string(),
            "label".to_string(),
        ]);
        let items = playlist.data["items"].as_array().unwrap();
        assert!(!items[0].as_object().unwrap().contains_key("path"));
        assert!(!items[0].as_object().unwrap().contains_key("label"));
        assert!(items[0].as_object().unwrap().contains_key("core_path"));
    }

    fn create_get_string_test_playlist() -> RetroArchPlaylist {
        let mut data = serde_json::Map::new();
        data.insert("version".to_string(), json!("1.5"));
        data.insert("default_core_path".to_string(), json!("/default/core"));
        data.insert("default_core_name".to_string(), json!("Default Core"));
        data.insert(
            "items".to_string(),
            json!([
                {
                    "path": "/test/game.z64",
                    "label": "Test Game",
                    "core_path": "/test/core",
                    "core_name": "Test Core",
                    "crc32": "12345678|crc"
                },
                {
                    "path": "/test/empty.z64",
                    "label": "",
                    "core_path": "DETECT",
                    "core_name": "DETECT",
                    "crc32": ""
                }
            ]),
        );

        RetroArchPlaylist { origin: None, data }
    }

    #[test]
    fn test_get_string_from_item_existing_key() {
        let playlist = create_get_string_test_playlist();
        let items = playlist.data["items"].as_array().unwrap();
        let result = playlist.get_string_from_item(&items[0], "label", false);
        assert_eq!(result, "Test Game");
    }

    #[test]
    fn test_get_string_from_item_detect_core_path() {
        let playlist = create_get_string_test_playlist();
        let items = playlist.data["items"].as_array().unwrap();
        let result = playlist.get_string_from_item(&items[1], "core_path", false);
        assert_eq!(result, "/default/core");
    }

    #[test]
    fn test_get_string_from_item_detect_core_name() {
        let playlist = create_get_string_test_playlist();
        let items = playlist.data["items"].as_array().unwrap();
        let result = playlist.get_string_from_item(&items[1], "core_name", false);
        assert_eq!(result, "Default Core");
    }

    #[test]
    fn test_get_string_from_item_empty_label() {
        let playlist = create_get_string_test_playlist();
        let items = playlist.data["items"].as_array().unwrap();
        let result = playlist.get_string_from_item(&items[1], "label", false);
        assert_eq!(result, "empty");
    }

    #[test]
    fn test_get_string_from_item_empty_crc32() {
        let playlist = create_get_string_test_playlist();
        let items = playlist.data["items"].as_array().unwrap();
        let result = playlist.get_string_from_item(&items[0], "crc32", false);
        assert_eq!(result, "12345678|crc");
    }

    #[test]
    fn test_get_string_from_item_missing_key() {
        let playlist = create_get_string_test_playlist();
        let items = playlist.data["items"].as_array().unwrap();
        let result = playlist.get_string_from_item(&items[0], "nonexistent", false);
        assert_eq!(result, "");
    }

    #[test]
    fn test_get_string_from_item_raw_mode() {
        let playlist = create_get_string_test_playlist();
        let items = playlist.data["items"].as_array().unwrap();
        let result = playlist.get_string_from_item(&items[1], "label", true);
        assert_eq!(result, "");
    }

    fn create_apply_default_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "default_core_path": "/default/core/path",
                "default_core_name": "/default/core/name",
                "label_display_mode": 0,
                "right_thumbnail_mode": 0,
                "left_thumbnail_mode": 0,
                "thumbnail_match_mode": 0,
                "sort_mode": 0,
                "items": [
                    {
                        "path": "/test/path1.z64",
                        "label": "",
                        "core_path": "DETECT",
                        "core_name": "DETECT",
                        "crc32": ""
                    },
                    {
                        "path": "/test/path2.z64",
                        "label": "Custom Label",
                        "core_path": "/custom/core/path",
                        "core_name": "/custom/core/name",
                        "crc32": "12345678|crc"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .to_owned(),
        }
    }

    #[test]
    fn test_apply_default_values_sets_label_from_path() {
        let mut playlist = create_apply_default_test_playlist();
        playlist.apply_default_values();
        assert_eq!(playlist.data["items"][0]["label"], "path1");
        assert_eq!(playlist.data["items"][1]["label"], "Custom Label");
    }

    #[test]
    fn test_apply_default_values_sets_core_path_from_default() {
        let mut playlist = create_apply_default_test_playlist();
        playlist.apply_default_values();
        assert_eq!(playlist.data["items"][0]["core_path"], "/default/core/path");
        assert_eq!(playlist.data["items"][1]["core_path"], "/custom/core/path");
    }

    #[test]
    fn test_apply_default_values_sets_core_name_from_default() {
        let mut playlist = create_apply_default_test_playlist();
        playlist.apply_default_values();
        assert_eq!(playlist.data["items"][0]["core_name"], "/default/core/name");
        assert_eq!(playlist.data["items"][1]["core_name"], "/custom/core/name");
    }

    #[test]
    fn test_apply_default_values_sets_crc32_from_default() {
        let mut playlist = create_apply_default_test_playlist();
        playlist.apply_default_values();
        assert_eq!(playlist.data["items"][0]["crc32"], "00000000|crc");
        assert_eq!(playlist.data["items"][1]["crc32"], "12345678|crc");
    }

    #[test]
    fn test_apply_default_values_handles_empty_items_array() {
        let mut playlist = RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "default_core_path": "/default/core/path",
                "default_core_name": "/default/core/name",
                "items": []
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.apply_default_values(); // Should not panic
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_apply_default_values_handles_missing_items_key() {
        let mut playlist = RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "default_core_path": "/default/core/path",
                "default_core_name": "/default/core/name"
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.apply_default_values(); // Should not panic
        assert!(!playlist.data.contains_key("items"));
    }

    fn create_merge_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "default_core_path": "/existing/core/path",
                "items": [
                    {
                        "path": "/existing/path1.z64",
                        "label": "Existing Item 1",
                        "core_path": "/existing/core1",
                        "core_name": "Existing Core 1",
                        "crc32": "11111111|crc"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .to_owned(),
        }
    }

    #[test]
    fn test_merge_adds_new_keys_from_addendum() {
        let mut playlist = create_merge_test_playlist();
        let addendum = RetroArchPlaylist {
            origin: None,
            data: json!({
                "new_key": "new_value",
                "version": "2.0",
                "items": []
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.merge(&addendum);
        assert_eq!(playlist.data["new_key"], "new_value");
        assert_eq!(playlist.data["version"], "2.0");
    }

    #[test]
    fn test_merge_preserves_existing_items_and_adds_new_ones() {
        let mut playlist = create_merge_test_playlist();
        let addendum = RetroArchPlaylist {
            origin: None,
            data: json!({
                "items": [
                    {
                        "path": "/new/path2.z64",
                        "label": "New Item 2",
                        "core_path": "/new/core2",
                        "core_name": "New Core 2",
                        "crc32": "22222222|crc"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.merge(&addendum);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 2);
        assert_eq!(playlist.data["items"][0]["label"], "Existing Item 1");
        assert_eq!(playlist.data["items"][1]["label"], "New Item 2");
    }

    #[test]
    fn test_merge_handles_empty_addendum_items() {
        let mut playlist = create_merge_test_playlist();
        let addendum = RetroArchPlaylist {
            origin: None,
            data: json!({
                "items": []
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.merge(&addendum);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_merge_handles_missing_items_in_base_playlist() {
        let mut playlist = RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "default_core_path": "/existing/core/path"
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        let addendum = RetroArchPlaylist {
            origin: None,
            data: json!({
                "items": [
                    {
                        "path": "/new/path.z64",
                        "label": "New Item",
                        "core_path": "/new/core",
                        "core_name": "New Core",
                        "crc32": "12345678|crc"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.merge(&addendum);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 1);
        assert_eq!(playlist.data["items"][0]["label"], "New Item");
    }

    #[test]
    fn test_merge_overwrites_existing_keys_with_addendum_values() {
        let mut playlist = create_merge_test_playlist();
        let addendum = RetroArchPlaylist {
            origin: None,
            data: json!({
                "default_core_path": "/new/core/path",
                "version": "2.0",
                "items": []
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.merge(&addendum);
        assert_eq!(playlist.data["default_core_path"], "/new/core/path");
        assert_eq!(playlist.data["version"], "2.0");
    }

    #[test]
    fn test_merge_handles_multiple_items_from_addendum() {
        let mut playlist = create_merge_test_playlist();
        let addendum = RetroArchPlaylist {
            origin: None,
            data: json!({
                "items": [
                    {
                        "path": "/new/path1.z64",
                        "label": "New Item 1",
                        "core_path": "/new/core1",
                        "core_name": "New Core 1",
                        "crc32": "11111111|crc"
                    },
                    {
                        "path": "/new/path2.z64",
                        "label": "New Item 2",
                        "core_path": "/new/core2",
                        "core_name": "New Core 2",
                        "crc32": "22222222|crc"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.merge(&addendum);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 3);
        assert_eq!(playlist.data["items"][1]["label"], "New Item 1");
        assert_eq!(playlist.data["items"][2]["label"], "New Item 2");
    }

    #[test]
    fn test_merge_preserves_original_items_when_addendum_has_no_items() {
        let mut playlist = create_merge_test_playlist();
        let addendum = RetroArchPlaylist {
            origin: None,
            data: json!({
                "new_key": "new_value"
            })
            .as_object()
            .unwrap()
            .to_owned(),
        };
        playlist.merge(&addendum);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 1);
        assert_eq!(playlist.data["items"][0]["label"], "Existing Item 1");
    }

    fn create_retain_items_test_playlist() -> RetroArchPlaylist {
        let data = json!({
            "version": "1.5",
            "default_core_path": "",
            "default_core_name": "",
            "label_display_mode": 0,
            "right_thumbnail_mode": 0,
            "left_thumbnail_mode": 0,
            "thumbnail_match_mode": 0,
            "sort_mode": 0,
            "items": [
                {
                    "path": "/home/user/roms/n64/game1.z64",
                    "label": "Super Mario 64",
                    "core_path": "/usr/lib/cores/mupen64.so",
                    "core_name": "Nintendo - Nintendo 64",
                    "crc32": "ABC12345|crc",
                    "db_name": "Nintendo - Nintendo 64.lpl"
                },
                {
                    "path": "/home/user/roms/n64/game2.z64",
                    "label": "Mario Kart 64",
                    "core_path": "/usr/lib/cores/mupen64.so",
                    "core_name": "Nintendo - Nintendo 64",
                    "crc32": "DEF67890|crc",
                    "db_name": "Nintendo - Nintendo 64.lpl"
                },
                {
                    "path": "/home/user/roms/gba/game3.gba",
                    "label": "The Legend of Zelda: A Link to the Past",
                    "core_path": "/usr/lib/cores/gpsp.so",
                    "core_name": "Nintendo - Game Boy Advance",
                    "crc32": "GHI12345|crc",
                    "db_name": "Nintendo - Game Boy Advance.lpl"
                }
            ]
        });

        RetroArchPlaylist {
            origin: None,
            data: data.as_object().unwrap().clone(),
        }
    }

    #[test]
    fn test_retain_items_basic_filter() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Mario".to_string()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_retain_items_invert_match() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "core_name".to_string(),
                pattern: Pattern::LiteralText("Nintendo - Nintendo 64".to_string()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: true,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_retain_items_any_match() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![
                Filter {
                    key: "label".to_string(),
                    pattern: Pattern::LiteralText("Kart".to_string()),
                    replacement: None,
                },
                Filter {
                    key: "core_name".to_string(),
                    pattern: Pattern::LiteralText("Game Boy Advance".to_string()),
                    replacement: None,
                },
            ],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: true,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_retain_items_regex_pattern() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::Regex(regex::Regex::new(r"Super Mario|Zelda").unwrap()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: false,
                ignore_case: false,
                whole_match: false,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_retain_items_ignore_brackets() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Mario".to_string()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: false,
                ignore_brackets: true,
            },
        };
        let mut items = playlist.data["items"].as_array().unwrap().clone();
        items.push(json!({
            "path": "/home/user/roms/n64/game4.z64",
            "label": "(Super Mario) 64",
            "core_path": "/usr/lib/cores/mupen64.so",
            "core_name": "Nintendo - Nintendo 64",
            "crc32": "JKL67890|crc",
            "db_name": "Nintendo - Nintendo 64.lpl"
        }));
        playlist.data["items"] = items.into();
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 4);
        // Two Super Mario 64 entries are present, but only the first one will be retained, because
        // the second one looks identical without brackets being removed temporarily.
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_retain_items_case_insensitive() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("super mario".to_string()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: true,
                whole_match: false,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_retain_items_whole_match() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "core_name".to_string(),
                pattern: Pattern::LiteralText("Nintendo - Nintendo 64".to_string()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: true,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_retain_items_whole_match_nomatch() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Mario".to_string()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: true,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_retain_items_empty_filters() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn test_retain_items_no_matching_items() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("NonExistent".to_string()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_retain_items_multiple_filters_all_match() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![
                Filter {
                    key: "core_name".to_string(),
                    pattern: Pattern::LiteralText("Nintendo - Nintendo 64".to_string()),
                    replacement: None,
                },
                Filter {
                    key: "crc32".to_string(),
                    pattern: Pattern::LiteralText("ABC12345".to_string()),
                    replacement: None,
                },
            ],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_retain_items_multiple_filters_any_match() {
        let mut playlist = create_retain_items_test_playlist();
        let rules = RetainItemGroup {
            filters: vec![
                Filter {
                    key: "core_name".to_string(),
                    pattern: Pattern::LiteralText("Nintendo - Game Boy Advance".to_string()),
                    replacement: None,
                },
                Filter {
                    key: "crc32".to_string(),
                    pattern: Pattern::LiteralText("NONEXISTENT".to_string()),
                    replacement: None,
                },
            ],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: true,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_retain_items_duplicate_items_filtered() {
        let mut playlist = create_retain_items_test_playlist();
        // Add duplicate items with same hash
        let mut items = playlist.data["items"].as_array().unwrap().clone();
        items.push(items[0].clone()); // Add first item again
        playlist.data["items"] = items.into();
        let rules = RetainItemGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Super Mario".to_string()),
                replacement: None,
            }],
            options: RetainItemGroupOptions {
                invert_match: false,
                literal_text: true,
                ignore_case: false,
                whole_match: false,
                any_match: false,
                ignore_brackets: false,
            },
        };
        playlist.retain_items(&rules, false);
        // Should still only have 1 unique item (duplicates filtered out by hash)
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 1);
    }

    fn create_replace_value_test_playlist() -> RetroArchPlaylist {
        let data = json!({
            "version": "1.5",
            "default_core_path": "",
            "default_core_name": "",
            "label_display_mode": 0,
            "right_thumbnail_mode": 0,
            "left_thumbnail_mode": 0,
            "thumbnail_match_mode": 0,
            "sort_mode": 0,
            "items": [
                {
                    "path": "/home/user/roms/game1.nes",
                    "label": "Super Mario Bros",
                    "core_path": "/usr/lib/retroarch/cores/nestopia_libretro.so",
                    "core_name": "Nintendo - Nintendo Entertainment System",
                    "crc32": "12345678|crc",
                    "db_name": "Nintendo - NES.lpl"
                },
                {
                    "path": "/home/user/roms/game2.nes",
                    "label": "The Legend of Zelda",
                    "core_path": "/usr/lib/retroarch/cores/nestopia_libretro.so",
                    "core_name": "Nintendo - Nintendo Entertainment System",
                    "crc32": "87654321|crc",
                    "db_name": "Nintendo - NES.lpl"
                }
            ]
        });

        RetroArchPlaylist {
            origin: None,
            data: data.as_object().unwrap().clone(),
        }
    }

    #[test]
    fn test_replace_value_basic_literal_text() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Mario".to_string()),
                replacement: Some("Super".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: false,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Super Bros");
        assert_eq!(items[1]["label"], "The Legend of Zelda");
    }

    #[test]
    fn test_replace_value_regex_pattern() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::Regex(regex::Regex::new(r"Z.lda").unwrap()),
                replacement: Some("Ocarina".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: false,
                whole_match: false,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Mario Bros");
        assert_eq!(items[1]["label"], "The Legend of Ocarina");
    }

    #[test]
    fn test_replace_value_ignore_case() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("mario".to_string()),
                replacement: Some("Super".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: true,
                literal_text: true,
                whole_match: false,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Super Bros");
        assert_eq!(items[1]["label"], "The Legend of Zelda");
    }

    #[test]
    fn test_replace_value_no_match() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("NonExistent".to_string()),
                replacement: Some("NewValue".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: false,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Mario Bros");
        assert_eq!(items[1]["label"], "The Legend of Zelda");
    }

    #[test]
    fn test_replace_value_empty_playlist() {
        let mut playlist = create_replace_value_test_playlist();
        playlist.data["items"] = json!([]);
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Mario".to_string()),
                replacement: Some("Super".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: false,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_replace_value_whole_match() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Super Mario Bros".to_string()),
                replacement: Some("Metroid".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: true,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Metroid");
        assert_eq!(items[1]["label"], "The Legend of Zelda");
    }

    #[test]
    fn test_replace_value_whole_match_nomatch() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Mario".to_string()),
                replacement: Some("Super".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: true,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Mario Bros");
        assert_eq!(items[1]["label"], "The Legend of Zelda");
    }

    #[test]
    fn test_replace_value_edit_first() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("o".to_string()),
                replacement: Some("X".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: false,
                edit_first: true,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super MariX Bros");
        assert_eq!(items[1]["label"], "The Legend Xf Zelda");
    }

    #[test]
    fn test_replace_value_multiple_filters() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![
                Filter {
                    key: "label".to_string(),
                    pattern: Pattern::LiteralText("Mario".to_string()),
                    replacement: Some("Super".to_string()),
                },
                Filter {
                    key: "core_name".to_string(),
                    pattern: Pattern::LiteralText("Nintendo".to_string()),
                    replacement: Some("SNES".to_string()),
                },
            ],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: false,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Super Bros");
        assert_eq!(items[0]["core_name"], "SNES - SNES Entertainment System");
        assert_eq!(items[1]["label"], "The Legend of Zelda");
    }

    #[test]
    // NOTE: The programs logic should prevent from calling `replace_value()` function, if
    // `replacement` configuration is set to `None`. However, in case it is called anyway, it
    // is treated as an empty replacement.
    fn test_replace_value_none() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "label".to_string(),
                pattern: Pattern::LiteralText("Mario".to_string()),
                replacement: None,
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: false,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super  Bros");
        assert_eq!(items[1]["label"], "The Legend of Zelda");
    }

    #[test]
    fn test_replace_value_nonexistent_key() {
        let mut playlist = create_replace_value_test_playlist();
        let rules = EditValueGroup {
            filters: vec![Filter {
                key: "nonexistent".to_string(),
                pattern: Pattern::LiteralText("test".to_string()),
                replacement: Some("replacement".to_string()),
            }],
            options: EditValueGroupOptions {
                ignore_case: false,
                literal_text: true,
                whole_match: false,
                edit_first: false,
            },
        };
        playlist.replace_value(&rules, false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Mario Bros");
        assert_eq!(items[1]["label"], "The Legend of Zelda");
    }

    fn create_strip_brackets_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "items": [
                    {
                        "path": "/home/user/roms/game1.nes",
                        "label": "[Game] Super Mario Bros [1985]",
                        "core_name": "Nintendo - Nintendo Entertainment System",
                        "crc32": "ABC123|crc"
                    },
                    {
                        "path": "/home/user/roms/game2.nes",
                        "label": "The Legend of Zelda: A Link to the Past (USA)",
                        "core_name": "[Emulator] NES [Core]",
                        "crc32": "DEF456|crc"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .clone(),
        }
    }

    #[test]
    fn test_strip_brackets_removes_brackets_from_matching_keys() {
        let mut playlist = create_strip_brackets_test_playlist();
        let rules = StripValueGroup {
            filters: vec![StripFilter {
                key: "label".to_string(),
            }],
        };
        playlist.strip_brackets(&rules);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], " Super Mario Bros ");
        assert_eq!(
            items[1]["label"],
            "The Legend of Zelda: A Link to the Past "
        );
    }

    #[test]
    fn test_strip_brackets_handles_multiple_filters() {
        let mut playlist = create_strip_brackets_test_playlist();
        let rules = StripValueGroup {
            filters: vec![
                StripFilter {
                    key: "label".to_string(),
                },
                StripFilter {
                    key: "core_name".to_string(),
                },
            ],
        };
        playlist.strip_brackets(&rules);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], " Super Mario Bros ");
        assert_eq!(
            items[0]["core_name"],
            "Nintendo - Nintendo Entertainment System"
        );
        assert_eq!(
            items[1]["label"],
            "The Legend of Zelda: A Link to the Past "
        );
        assert_eq!(items[1]["core_name"], " NES ");
    }

    #[test]
    fn test_strip_brackets_noop_when_items_key_missing() {
        let mut playlist = RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5"
            })
            .as_object()
            .unwrap()
            .clone(),
        };
        let rules = StripValueGroup {
            filters: vec![StripFilter {
                key: "label".to_string(),
            }],
        };
        playlist.strip_brackets(&rules);
        // Should not panic and should leave data unchanged
        assert_eq!(playlist.data["version"], "1.5");
    }

    #[test]
    fn test_strip_brackets_noop_when_key_not_found() {
        let mut playlist = create_strip_brackets_test_playlist();
        let rules = StripValueGroup {
            filters: vec![StripFilter {
                key: "nonexistent".to_string(),
            }],
        };
        playlist.strip_brackets(&rules);
        // Should not modify anything
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "[Game] Super Mario Bros [1985]");
        assert_eq!(
            items[1]["label"],
            "The Legend of Zelda: A Link to the Past (USA)"
        );
    }

    fn create_strip_whitepsaces_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "items": [
                    {
                        "path": "/home/user/roms/game1.nes",
                        "label": "  Super   Mario   Bros  ",
                        "core_name": "   Nintendo   Entertainment   System   ",
                        "crc32": " ABC123 | crc "
                    },
                    {
                        "path": "/home/user/roms/game2.nes",
                        "label": "\tThe Legend of Zelda:\nA Link to the Past (USA)\r\n",
                        "core_name": "RPG Maker 2000/2003 (EasyRPG)",
                        "crc32": " DEF456 | crc "
                    }
                ]
            })
            .as_object()
            .unwrap()
            .clone(),
        }
    }

    #[test]
    fn test_strip_clean_whitespaces_removes_extra_whitespace() {
        let mut playlist = create_strip_whitepsaces_test_playlist();
        let rules = StripValueGroup {
            filters: vec![StripFilter {
                key: "label".to_string(),
            }],
        };
        playlist.strip_clean_whitespaces(&rules);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Mario Bros");
        assert_eq!(
            items[1]["label"],
            "The Legend of Zelda: A Link to the Past (USA)"
        );
    }

    #[test]
    fn test_strip_clean_whitespaces_handles_multiple_filters() {
        let mut playlist = create_strip_whitepsaces_test_playlist();
        let rules = StripValueGroup {
            filters: vec![
                StripFilter {
                    key: "label".to_string(),
                },
                StripFilter {
                    key: "core_name".to_string(),
                },
            ],
        };
        playlist.strip_clean_whitespaces(&rules);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "Super Mario Bros");
        assert_eq!(items[0]["core_name"], "Nintendo Entertainment System");
        assert_eq!(
            items[1]["label"],
            "The Legend of Zelda: A Link to the Past (USA)"
        );
        assert_eq!(items[1]["core_name"], "RPG Maker 2000/2003 (EasyRPG)");
    }

    #[test]
    fn test_strip_clean_whitespaces_noop_when_items_key_missing() {
        let mut playlist = RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5"
            })
            .as_object()
            .unwrap()
            .clone(),
        };
        let rules = StripValueGroup {
            filters: vec![StripFilter {
                key: "label".to_string(),
            }],
        };
        playlist.strip_clean_whitespaces(&rules);
        // Should not panic and should leave data unchanged
        assert_eq!(playlist.data["version"], "1.5");
    }

    #[test]
    fn test_strip_clean_whitespaces_noop_when_key_not_found() {
        let mut playlist = create_strip_whitepsaces_test_playlist();
        let rules = StripValueGroup {
            filters: vec![StripFilter {
                key: "nonexistent".to_string(),
            }],
        };
        playlist.strip_clean_whitespaces(&rules);
        // Should not modify anything
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "  Super   Mario   Bros  ");
        assert_eq!(
            items[1]["label"],
            "\tThe Legend of Zelda:\nA Link to the Past (USA)\r\n"
        );
    }

    fn create_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "default_core_path": "",
                "default_core_name": "",
                "label_display_mode": 0,
                "right_thumbnail_mode": 0,
                "left_thumbnail_mode": 0,
                "thumbnail_match_mode": 0,
                "sort_mode": 0,
                "items": [
                    {
                        "path": "/home/user/roms/game1.zip",
                        "label": "Game 1",
                        "core_path": "/usr/lib/cores/core1.so",
                        "core_name": "Core 1",
                        "crc32": "12345678|crc",
                        "db_name": "Games.lpl"
                    },
                    {
                        "path": "/home/user/roms/game2.zip",
                        "label": "Game 2",
                        "core_path": "/usr/lib/cores/core2.so",
                        "core_name": "Core 2",
                        "crc32": "87654321|crc",
                        "db_name": "Games.lpl"
                    },
                    {
                        "path": "/home/user/roms/game3.zip",
                        "label": "Game 3",
                        "core_path": "/usr/lib/cores/core3.so",
                        "core_name": "Core 3",
                        "crc32": "ABCDEF00|crc",
                        "db_name": "Games.lpl"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .to_owned(),
        }
    }

    #[test]
    fn test_invert_items_reverses_array() {
        let mut playlist = create_test_playlist();
        playlist.invert_items();
        let items = playlist.data.get("items").unwrap().as_array().unwrap();
        assert_eq!(items[0]["label"], "Game 3");
        assert_eq!(items[1]["label"], "Game 2");
        assert_eq!(items[2]["label"], "Game 1");
    }

    #[test]
    fn test_invert_items_handles_empty_array() {
        let mut playlist = create_test_playlist();
        playlist.data.insert("items".to_string(), json!([]));
        playlist.invert_items();
        let items = playlist.data.get("items").unwrap().as_array().unwrap();
        assert_eq!(items.len(), 0);
    }

    #[test]
    fn test_invert_items_noop_when_no_items_key() {
        let mut playlist = create_test_playlist();
        playlist.data.remove("items");
        playlist.invert_items();
        assert!(!playlist.data.contains_key("items"));
    }

    fn create_sort_items_test_playlist() -> RetroArchPlaylist {
        let data = json!({
            "version": "1.5",
            "sort_mode": 0,
            "items": [
                {
                    "label": "Zelda, The Legend of",
                    "core_name": "Nintendo - Nintendo 64",
                    "path": "/roms/zelda.z64"
                },
                {
                    "label": "Super Mario World",
                    "core_name": "Nintendo - SNES",
                    "path": "/roms/mario.smc"
                },
                {
                    "label": "Genesis Game",
                    "core_name": "Sega - Mega Drive",
                    "path": "/roms/genesis.game"
                },
                {
                    "label": "Chrono Trigger",
                    "core_name": "Nintendo - SNES",
                    "path": "/roms/chrono.smc"
                },
                {
                    "label": "Final Fantasy",
                    "core_name": "Nintendo - NES",
                    "path": "/roms/ff.nes"
                }
            ]
        });

        let mut map = serde_json::Map::new();
        for (key, value) in data.as_object().unwrap() {
            map.insert(key.clone(), value.clone());
        }

        RetroArchPlaylist {
            origin: None,
            data: map,
        }
    }

    #[test]
    fn test_sort_items_single_key() {
        let mut playlist = create_sort_items_test_playlist();
        playlist.sort_items(&[String::from("label")]);
        let items = playlist.data.get("items").unwrap().as_array().unwrap();
        assert_eq!(items[0]["label"].as_str(), Some("Chrono Trigger"));
        assert_eq!(items[1]["label"].as_str(), Some("Final Fantasy"));
        assert_eq!(items[2]["label"].as_str(), Some("Genesis Game"));
        assert_eq!(items[3]["label"].as_str(), Some("Super Mario World"));
        assert_eq!(items[4]["label"].as_str(), Some("Zelda, The Legend of"));
    }

    #[test]
    fn test_sort_items_multiple_keys() {
        let mut playlist = create_sort_items_test_playlist();
        playlist.sort_items(&[String::from("core_name"), String::from("label")]);
        let items = playlist.data.get("items").unwrap().as_array().unwrap();
        assert_eq!(items[0]["label"].as_str(), Some("Final Fantasy"));
        assert_eq!(items[1]["label"].as_str(), Some("Zelda, The Legend of"));
        assert_eq!(items[2]["label"].as_str(), Some("Chrono Trigger"));
        assert_eq!(items[3]["label"].as_str(), Some("Super Mario World"));
        assert_eq!(items[4]["label"].as_str(), Some("Genesis Game"));
    }

    #[test]
    fn test_sort_items_updates_sort_mode() {
        let mut playlist = create_sort_items_test_playlist();
        playlist.sort_items(&[String::from("label")]);
        let sort_mode = playlist.data.get("sort_mode").unwrap();
        assert_eq!(sort_mode.as_i64(), Some(2));
    }

    #[test]
    fn test_sort_items_empty_keys() {
        let mut playlist = create_sort_items_test_playlist();
        playlist.sort_items(&[]);
        let items = playlist.data.get("items").unwrap().as_array().unwrap();
        // Should remain in original order
        assert_eq!(items[0]["label"].as_str(), Some("Zelda, The Legend of"));
        assert_eq!(items[1]["label"].as_str(), Some("Super Mario World"));
        assert_eq!(items[2]["label"].as_str(), Some("Genesis Game"));
        assert_eq!(items[3]["label"].as_str(), Some("Chrono Trigger"));
        assert_eq!(items[4]["label"].as_str(), Some("Final Fantasy"));
    }

    fn create_retain_uniq_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "default_core_path": "",
                "default_core_name": "",
                "label_display_mode": 0,
                "right_thumbnail_mode": 0,
                "left_thumbnail_mode": 0,
                "thumbnail_match_mode": 0,
                "sort_mode": 0,
                "items": [
                    {
                        "path": "/home/user/roms/game1.zip",
                        "label": "Game 1",
                        "core_path": "/usr/lib/cores/core1.so",
                        "core_name": "Core 1",
                        "crc32": "12345678|crc",
                        "db_name": "Nintendo - NES.lpl"
                    },
                    {
                        "path": "/home/user/roms/game2.zip",
                        "label": "Game 2",
                        "core_path": "/usr/lib/cores/core2.so",
                        "core_name": "Core 2",
                        "crc32": "12345678|crc", // duplicate #1
                        "db_name": "Nintendo - NES.lpl"
                    },
                    {
                        "path": "/home/user/roms/game3.zip",
                        "label": "Game 3",
                        "core_path": "/usr/lib/cores/core1.so", // duplicate #1
                        "core_name": "Core 1", // duplicate #1
                        "crc32": "87654321|crc",
                        "db_name": "Nintendo - NES.lpl" // duplicate #1,#2
                    }
                ]
            })
            .as_object()
            .unwrap()
            .clone(),
        }
    }

    #[test]
    fn test_retain_uniq_items_by_crc32() {
        let mut playlist = create_retain_uniq_test_playlist();
        playlist.retain_uniq_items(&["crc32".to_string()], false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["crc32"], "12345678|crc");
        assert_eq!(items[1]["crc32"], "87654321|crc");
    }

    #[test]
    fn test_retain_uniq_items_by_core_name() {
        let mut playlist = create_retain_uniq_test_playlist();
        playlist.retain_uniq_items(&["core_name".to_string()], false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["core_name"], "Core 1");
        assert_eq!(items[1]["core_name"], "Core 2");
    }

    #[test]
    fn test_retain_uniq_items_with_duplicates_true() {
        let mut playlist = create_retain_uniq_test_playlist();
        playlist.retain_uniq_items(&["crc32".to_string()], true);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["label"], "Game 2");
        assert_eq!(items[0]["crc32"], "12345678|crc");
    }

    #[test]
    fn test_retain_uniq_items_empty_keys() {
        let mut playlist = create_retain_uniq_test_playlist();
        playlist.retain_uniq_items(&[], false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 3); // No filtering applied
    }

    #[test]
    fn test_retain_uniq_items_nonexistent_key() {
        let mut playlist = create_retain_uniq_test_playlist();
        playlist.retain_uniq_items(&["nonexistent".to_string()], false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 1); // No constraints filters everything as duplicate
    }

    #[test]
    fn test_retain_uniq_items_multiple_keys() {
        let mut playlist = create_retain_uniq_test_playlist();
        playlist.retain_uniq_items(&["core_name".to_string(), "crc32".to_string()], false);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 3); // All items kept since core_name + crc32 combinations are unique
    }

    #[test]
    fn test_retain_uniq_items_multiple_keys_with_duplicates() {
        let mut playlist = create_retain_uniq_test_playlist();
        playlist.retain_uniq_items(&["core_name".to_string(), "crc32".to_string()], true);
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 0); // No duplicate, all items uniq, due to core_name + crc32 combination
    }

    fn create_max_count_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "version": "1.5",
                "default_core_path": "",
                "default_core_name": "",
                "label_display_mode": 0,
                "right_thumbnail_mode": 0,
                "left_thumbnail_mode": 0,
                "thumbnail_match_mode": 0,
                "sort_mode": 0,
                "items": [
                    {
                        "path": "/roms/game1.iso",
                        "label": "Game 1",
                        "core_path": "/cores/core1.so",
                        "core_name": "Core 1",
                        "crc32": "12345678|crc",
                        "db_name": "db1.lpl"
                    },
                    {
                        "path": "/roms/game2.iso",
                        "label": "Game 2",
                        "core_path": "/cores/core2.so",
                        "core_name": "Core 2",
                        "crc32": "87654321|crc",
                        "db_name": "db2.lpl"
                    },
                    {
                        "path": "/roms/game3.iso",
                        "label": "Game 3",
                        "core_path": "/cores/core3.so",
                        "core_name": "Core 3",
                        "crc32": "ABCDEF00|crc",
                        "db_name": "db3.lpl"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .clone(),
        }
    }

    #[test]
    fn test_retain_max_count_items_reduce_count() {
        let mut playlist = create_max_count_test_playlist();
        playlist.retain_max_count_items(2);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_retain_max_count_items_same_count() {
        let mut playlist = create_max_count_test_playlist();
        let original_len = playlist.data["items"].as_array().unwrap().len();
        playlist.retain_max_count_items(original_len);
        assert_eq!(
            playlist.data["items"].as_array().unwrap().len(),
            original_len
        );
    }

    #[test]
    fn test_retain_max_count_items_exceed_count() {
        let mut playlist = create_max_count_test_playlist();
        playlist.retain_max_count_items(10);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn test_retain_max_count_items_empty_items() {
        let mut playlist = create_max_count_test_playlist();
        playlist.data["items"] = json!([]);
        playlist.retain_max_count_items(1);
        assert_eq!(playlist.data["items"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_retain_max_count_items_no_items_key() {
        let mut playlist = create_max_count_test_playlist();
        playlist.data.remove("items");
        playlist.retain_max_count_items(1);
        // Should not panic and items key should remain absent
        assert!(!playlist.data.contains_key("items"));
    }

    fn create_retain_sliced_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
            "version": "1.5",
            "default_core_path": "",
            "default_core_name": "",
            "label_display_mode": 0,
            "right_thumbnail_mode": 0,
            "left_thumbnail_mode": 0,
            "thumbnail_match_mode": 0,
            "sort_mode": 0,
            "items": [
                {
                    "path": "/roms/game1.iso",
                    "label": "Game 1",
                    "core_path": "/cores/core1.so",
                    "core_name": "Core 1",
                    "crc32": "12345678|crc",
                    "db_name": "System1.lpl"
                },
                {
                    "path": "/roms/game2.iso",
                    "label": "Game 2",
                    "core_path": "/cores/core2.so",
                    "core_name": "Core 2",
                    "crc32": "87654321|crc",
                    "db_name": "System2.lpl"
                },
                {
                    "path": "/roms/game3.iso",
                    "label": "Game 3",
                    "core_path": "/cores/core3.so",
                    "core_name": "Core 3",
                    "crc32": "ABCDEF00|crc",
                    "db_name": "System3.lpl"
                },
                {
                    "path": "/roms/game4.iso",
                    "label": "Game 4",
                    "core_path": "/cores/core4.so",
                    "core_name": "Core 4",
                    "crc32": "00FEDCBA|crc",
                    "db_name": "System4.lpl"
                }
            ]
            })
            .as_object()
            .unwrap()
            .clone(),
        }
    }

    #[test]
    fn test_retain_sliced_items_single_range() {
        let mut playlist = create_retain_sliced_test_playlist();
        let result = playlist.retain_sliced_items(&["1".to_string()]);
        assert!(result.is_ok());
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["label"], "Game 1");
    }

    #[test]
    fn test_retain_sliced_items_single_negative_range() {
        let mut playlist = create_retain_sliced_test_playlist();
        let result = playlist.retain_sliced_items(&["-1".to_string()]);
        assert!(result.is_ok());
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["label"], "Game 4");
    }

    #[test]
    fn test_retain_sliced_items_multiple_ranges() {
        let mut playlist = create_retain_sliced_test_playlist();
        let result = playlist.retain_sliced_items(&["..1".to_string(), "3..3".to_string()]);
        assert!(result.is_ok());
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["label"], "Game 1");
        assert_eq!(items[1]["label"], "Game 3");
    }

    #[test]
    fn test_retain_sliced_items_out_of_bounds() {
        let mut playlist = create_retain_sliced_test_playlist();
        let result = playlist.retain_sliced_items(&["0..10".to_string()]);
        assert!(result.is_ok());
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 4);
    }

    #[test]
    fn test_retain_sliced_items_empty_ranges() {
        let mut playlist = create_retain_sliced_test_playlist();
        let result = playlist.retain_sliced_items(&["..".to_string()]);
        assert!(result.is_ok());
        let items = playlist.data["items"].as_array().unwrap();
        assert_eq!(items.len(), 4);
    }

    #[test]
    fn test_retain_sliced_items_no_items_key() {
        let mut playlist = RetroArchPlaylist {
            origin: None,
            data: json!({
            "version": "1.5"
            })
            .as_object()
            .unwrap()
            .clone(),
        };
        let result = playlist.retain_sliced_items(&["1..2".to_string()]);
        assert!(result.is_ok());
        assert!(!playlist.data.contains_key("items"));
    }

    fn create_len_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "items": [
                    {
                        "path": "/roms/game1.iso",
                        "label": "Game 1",
                        "core_path": "/cores/core1.so",
                        "core_name": "Core 1",
                        "crc32": "12345678|crc",
                        "db_name": "System1.lpl"
                    },
                    {
                        "path": "/roms/game2.iso",
                        "label": "Game 2",
                        "core_path": "/cores/core2.so",
                        "core_name": "Core 2",
                        "crc32": "87654321|crc",
                        "db_name": "System2.lpl"
                    },
                    {
                        "path": "/roms/game3.iso",
                        "label": "Game 3",
                        "core_path": "/cores/core3.so",
                        "core_name": "Core 3",
                        "crc32": "ABCDEF00|crc",
                        "db_name": "System3.lpl"
                    }
                ]
            })
            .as_object()
            .unwrap()
            .clone(),
        }
    }

    #[test]
    fn test_len_returns_correct_length() {
        let playlist = create_len_test_playlist();
        assert_eq!(playlist.len(), 3);
    }

    #[test]
    fn test_len_returns_zero_when_items_is_missing() {
        let mut playlist = create_len_test_playlist();
        playlist.data.remove("items");
        assert_eq!(playlist.len(), 0);
    }

    #[test]
    fn test_len_returns_zero_when_items_is_not_array() {
        let mut playlist = create_len_test_playlist();
        playlist.data["items"] = json!("not an array");
        assert_eq!(playlist.len(), 0);
    }

    fn create_hash_test_playlist() -> RetroArchPlaylist {
        RetroArchPlaylist {
            origin: None,
            data: json!({
                "items": [
                    {
                        "path": "/roms/game1.iso",
                        "label": "Game 1",
                        "core_path": "/cores/core1.so",
                        "core_name": "Core 1",
                        "crc32": "12345678|crc",
                        "db_name": "System1.lpl"
                    },
                    {
                        "path": "/roms/game2.iso",
                        "label": "Game 2",
                        "core_path": "/cores/core2.so",
                        "core_name": "Core 2",
                        "crc32": "12345678|crc", // same #1
                        "db_name": "System1.lpl" // same #1,#3
                    },
                    {
                        "path": "/roms/game3.iso",
                        "label": "Game 3",
                        "core_path": "/cores/core1.so", // same #1
                        "core_name": "Core 1", // // same 1
                        "crc32": "",
                        "db_name": "System1.lpl" // same #1,#2
                    }
                ]
            })
            .as_object()
            .unwrap()
            .clone(),
        }
    }

    #[test]
    fn test_hash_item_single_key_label() {
        let playlist = create_hash_test_playlist();
        let keys = &["label"];
        let game1 = hash_item(playlist.data["items"].get(0).unwrap(), keys);
        let game2 = hash_item(playlist.data["items"].get(1).unwrap(), keys);
        let game3 = hash_item(playlist.data["items"].get(2).unwrap(), keys);
        assert_ne!(game1, game2);
        assert_ne!(game1, game3);
        assert_ne!(game2, game3);
    }

    #[test]
    fn test_hash_item_single_key_crc32() {
        let playlist = create_hash_test_playlist();
        let keys = &["crc32"];
        let game1 = hash_item(playlist.data["items"].get(0).unwrap(), keys);
        let game2 = hash_item(playlist.data["items"].get(1).unwrap(), keys);
        let game3 = hash_item(playlist.data["items"].get(2).unwrap(), keys);
        assert_eq!(game1, game2);
        assert_ne!(game1, game3);
        assert_ne!(game2, game3);
    }

    #[test]
    fn test_hash_item_single_key_db_name() {
        let playlist = create_hash_test_playlist();
        let keys = &["db_name"];
        let game1 = hash_item(playlist.data["items"].get(0).unwrap(), keys);
        let game2 = hash_item(playlist.data["items"].get(1).unwrap(), keys);
        let game3 = hash_item(playlist.data["items"].get(2).unwrap(), keys);
        assert_eq!(game1, game2);
        assert_eq!(game1, game3);
        assert_eq!(game2, game3);
    }

    #[test]
    fn test_hash_item_multiple_keys_core_path_crc32() {
        let playlist = create_hash_test_playlist();
        let keys = &["core_path", "crc32"];
        let game1 = hash_item(playlist.data["items"].get(0).unwrap(), keys);
        let game2 = hash_item(playlist.data["items"].get(1).unwrap(), keys);
        let game3 = hash_item(playlist.data["items"].get(2).unwrap(), keys);
        assert_ne!(game1, game2);
        assert_ne!(game1, game3);
        assert_ne!(game2, game3);
    }

    #[test]
    fn test_hash_item_multiple_keys_core_path_core_name() {
        let playlist = create_hash_test_playlist();
        let keys = &["core_path", "core_name"];
        let game1 = hash_item(playlist.data["items"].get(0).unwrap(), keys);
        let game2 = hash_item(playlist.data["items"].get(1).unwrap(), keys);
        let game3 = hash_item(playlist.data["items"].get(2).unwrap(), keys);
        assert_ne!(game1, game2);
        assert_eq!(game1, game3);
        assert_ne!(game2, game3);
    }

    #[test]
    fn test_hash_item_multiple_keys_standard() {
        let playlist = create_hash_test_playlist();
        let keys = &[
            "crc32",
            "path",
            "db_name",
            "label",
            "core_name",
            "core_path",
        ];
        let game1 = hash_item(playlist.data["items"].get(0).unwrap(), keys);
        let game2 = hash_item(playlist.data["items"].get(1).unwrap(), keys);
        let game3 = hash_item(playlist.data["items"].get(2).unwrap(), keys);
        assert_ne!(game1, game2);
        assert_ne!(game1, game3);
        assert_ne!(game2, game3);
    }

    #[test]
    fn test_replace_literal_text_whole_match_exact_match() {
        let result = replace_literal_text("hello", "hello", "world", true, false);
        assert_eq!(result, "world");
    }

    #[test]
    fn test_replace_literal_text_whole_match_no_match() {
        let result = replace_literal_text("hello", "world", "test", true, false);
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_replace_literal_text_whole_match_partial_match() {
        let result = replace_literal_text("hello world", "hello", "hi", true, false);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_replace_literal_text_replace_once_single_occurrence() {
        let result = replace_literal_text("hello hello world", "hello", "hi", false, true);
        assert_eq!(result, "hi hello world");
    }

    #[test]
    fn test_replace_literal_text_replace_once_multiple_occurrences() {
        let result = replace_literal_text("hello hello hello", "hello", "hi", false, true);
        assert_eq!(result, "hi hello hello");
    }

    #[test]
    fn test_replace_literal_text_replace_once_no_match() {
        let result = replace_literal_text("hello world", "test", "replacement", false, true);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_replace_literal_text_replace_all_multiple_occurrences() {
        let result = replace_literal_text("hello hello hello", "hello", "hi", false, false);
        assert_eq!(result, "hi hi hi");
    }

    #[test]
    fn test_replace_literal_text_replace_all_no_match() {
        let result = replace_literal_text("hello world", "test", "replacement", false, false);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_replace_literal_text_empty_haystack() {
        let result = replace_literal_text("", "hello", "world", false, false);
        assert_eq!(result, "");
    }

    #[test]
    fn test_replace_literal_text_empty_pattern() {
        let result = replace_literal_text("hello", "", "world", false, false);
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_replace_literal_text_empty_replacement() {
        let result = replace_literal_text("hello world", "world", "", false, false);
        assert_eq!(result, "hello ");
    }

    #[test]
    fn test_replace_literal_text_empty_all() {
        let result = replace_literal_text("", "", "", false, false);
        assert_eq!(result, "");
    }

    #[test]
    fn test_replace_literal_text_complex_pattern() {
        let result = replace_literal_text("abc123def456ghi", "123", "XYZ", false, false);
        assert_eq!(result, "abcXYZdef456ghi");
    }

    #[test]
    fn test_replace_literal_text_special_characters() {
        let result = replace_literal_text("hello\nworld\ttab", "\n", "NEWLINE", false, false);
        assert_eq!(result, "helloNEWLINEworld\ttab");
    }

    #[test]
    fn test_replace_literal_text_unicode_characters() {
        let result = replace_literal_text("héllo wörld", "wörld", "world", false, false);
        assert_eq!(result, "héllo world");
    }

    #[test]
    fn test_replace_literal_text_single_character_pattern() {
        let result = replace_literal_text("aaaaaa", "a", "b", false, false);
        assert_eq!(result, "bbbbbb");
    }

    #[test]
    fn test_replace_literal_text_whole_match_empty_strings() {
        let result = replace_literal_text("", "", "replacement", true, false);
        assert_eq!(result, "");
    }

    #[test]
    fn test_replace_literal_text_whole_match_different_lengths() {
        let result = replace_literal_text("short", "longer_pattern", "replaced", true, false);
        assert_eq!(result, "short");
    }

    #[test]
    fn test_replace_literal_text_replace_once_empty_haystack() {
        let result = replace_literal_text("", "pattern", "replacement", false, true);
        assert_eq!(result, "");
    }

    #[test]
    fn test_replace_literal_text_replace_once_empty_pattern() {
        let result = replace_literal_text("hello", "", "world", false, true);
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_whole_match_exact_match() {
        let result = replace_literal_text_ignore_case("hello", "hello", "world", true, false);
        assert_eq!(result, "world");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_whole_match_exact_match_case_mismatch() {
        let result = replace_literal_text_ignore_case("HELLO", "hello", "world", true, false);
        assert_eq!(result, "world");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_whole_match_no_match() {
        let result = replace_literal_text_ignore_case("hello", "world", "test", true, false);
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_whole_match_partial_match() {
        let result = replace_literal_text_ignore_case("hello world", "hello", "hi", true, false);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_replace_once_single_occurrence() {
        let result =
            replace_literal_text_ignore_case("hello hello world", "hello", "hi", false, true);
        assert_eq!(result, "hi hello world");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_replace_once_multiple_occurrences() {
        let result =
            replace_literal_text_ignore_case("hello HELLO hello", "hello", "hi", false, true);
        assert_eq!(result, "hi HELLO hello");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_replace_once_no_match() {
        let result =
            replace_literal_text_ignore_case("hello world", "test", "replacement", false, true);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_replace_all_multiple_occurrences() {
        let result =
            replace_literal_text_ignore_case("hello HELLO hello", "hello", "hi", false, false);
        assert_eq!(result, "hi hi hi");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_replace_all_no_match() {
        let result =
            replace_literal_text_ignore_case("hello world", "test", "replacement", false, false);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_empty_haystack() {
        let result = replace_literal_text_ignore_case("", "hello", "world", false, false);
        assert_eq!(result, "");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_empty_pattern() {
        let result = replace_literal_text_ignore_case("hello", "", "world", false, false);
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_empty_replacement() {
        let result = replace_literal_text_ignore_case("hello world", "world", "", false, false);
        assert_eq!(result, "hello ");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_empty_all() {
        let result = replace_literal_text_ignore_case("", "", "", false, false);
        assert_eq!(result, "");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_complex_pattern() {
        let result =
            replace_literal_text_ignore_case("abc123def456ghi", "123", "XYZ", false, false);
        assert_eq!(result, "abcXYZdef456ghi");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_special_characters() {
        let result =
            replace_literal_text_ignore_case("hello\nworld\ttab", "\n", "NEWLINE", false, false);
        assert_eq!(result, "helloNEWLINEworld\ttab");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_unicode_characters() {
        let result =
            replace_literal_text_ignore_case("héllo wörld", "WÖRLD", "world", false, false);
        assert_eq!(result, "héllo world");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_single_character_pattern() {
        let result = replace_literal_text_ignore_case("aaaaaa", "A", "b", false, false);
        assert_eq!(result, "bbbbbb");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_whole_match_empty_strings() {
        let result = replace_literal_text_ignore_case("", "", "replacement", true, false);
        assert_eq!(result, "");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_whole_match_different_lengths() {
        let result =
            replace_literal_text_ignore_case("short", "LONGER_PATTERN", "replaced", true, false);
        assert_eq!(result, "short");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_replace_once_empty_haystack() {
        let result = replace_literal_text_ignore_case("", "pattern", "replacement", false, true);
        assert_eq!(result, "");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_replace_once_empty_pattern() {
        let result = replace_literal_text_ignore_case("hello", "", "world", false, true);
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_case_insensitive_replacement() {
        let result = replace_literal_text_ignore_case("Hello World", "hello", "hi", false, false);
        assert_eq!(result, "hi World");
    }

    #[test]
    fn test_replace_literal_text_ignore_case_case_insensitive_replace_once() {
        let result =
            replace_literal_text_ignore_case("Hello Hello World", "hello", "hi", false, true);
        assert_eq!(result, "hi Hello World");
    }

    #[test]
    fn test_is_valid_key_name() {
        // Valid cases
        assert!(is_valid_key_name("valid"));
        assert!(is_valid_key_name("Valid123"));
        assert!(is_valid_key_name("_valid"));
        assert!(is_valid_key_name("a"));
        assert!(is_valid_key_name("valid_key"));
        assert!(is_valid_key_name("key123"));

        // Edge cases
        assert!(is_valid_key_name("!@#$%^&*()"));
        assert!(is_valid_key_name("key-with-dashes"));
        assert!(is_valid_key_name("key_with_underscores"));
    }

    #[test]
    fn test_is_valid_key_name_invalid() {
        // Invalid: empty string
        assert!(!is_valid_key_name(""));

        // Invalid: starts with digit
        assert!(!is_valid_key_name("1invalid"));
        assert!(!is_valid_key_name("0test"));

        // Invalid: non-ASCII characters
        assert!(!is_valid_key_name("invalid_α"));
        assert!(!is_valid_key_name("café"));
        assert!(!is_valid_key_name("hello世界"));

        // Invalid: contains whitespace
        assert!(!is_valid_key_name("invalid "));
        assert!(!is_valid_key_name(" invalid"));
        assert!(!is_valid_key_name("invalid\n"));
        assert!(!is_valid_key_name("invalid\t"));

        // Invalid: contains control characters
        assert!(!is_valid_key_name("invalid\0"));
        assert!(!is_valid_key_name("invalid\r"));
        assert!(!is_valid_key_name("invalid\u{0001}"));
    }
}
