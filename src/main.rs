use anyhow::{Context, anyhow};
use clap::Parser;
use colored_json::{ColoredFormatter, PrettyFormatter, Styler};

pub mod cli;
pub mod filter;
pub mod path;
pub mod playlist;
pub mod slice;
pub mod string;
pub mod template;

use crate::cli::Arguments;
use crate::filter::{
    EditValueGroup, EditValueGroupOptions, RetainItemGroup, RetainItemGroupOptions, StripValueGroup,
};
use crate::path::ManageFile;
use crate::path::ResolvePath;
use crate::path::StringFromPath;
use crate::playlist::RetroArchPlaylist;
use crate::string::EncodeString;

/// # Errors
///
/// Can fail when:
///     - adding filter with Regex
///     - reading lines from stdin
///     - loading a playlist file
///     - user inputs an invalid key name
///     - loading template file
///     - fails to parse slices
///     - export json or template to output
///     - write or append to file
///     - creating parent directory
#[allow(clippy::too_many_lines)]
fn main() -> anyhow::Result<()> {
    let args = Arguments::parse();

    let mut normalize_strip_brackets_rules = StripValueGroup::new();
    for key in &args.normalize_strip_brackets {
        normalize_strip_brackets_rules.add_filter(key);
    }

    let mut normalize_whitespaces_rules = StripValueGroup::new();
    for key in &args.normalize_whitespaces {
        normalize_whitespaces_rules.add_filter(key);
    }

    let mut find_any_rules = RetainItemGroup::new(RetainItemGroupOptions {
        invert_match: false,
        literal_text: args.find_literal_text || args.literal_text,
        ignore_case: args.find_ignore_case || args.ignore_case,
        whole_match: args.find_whole_match || args.whole_match,
        any_match: true,
        ignore_brackets: args.find_ignore_brackets || args.ignore_brackets,
    });
    for pattern in &args.find.find {
        find_any_rules.add_filter("path", pattern)?;
        find_any_rules.add_filter("label", pattern)?;
        find_any_rules.add_filter("core_path", pattern)?;
        find_any_rules.add_filter("core_name", pattern)?;
        find_any_rules.add_filter("crc32", pattern)?;
        find_any_rules.add_filter("db_name", pattern)?;
        find_any_rules.add_filter("origin", pattern)?;
    }

    let mut find_rules = RetainItemGroup::new(RetainItemGroupOptions {
        invert_match: false,
        literal_text: args.find_literal_text || args.literal_text,
        ignore_case: args.find_ignore_case || args.ignore_case,
        whole_match: args.find_whole_match || args.whole_match,
        any_match: args.find_any_match || args.any_match,
        ignore_brackets: args.find_ignore_brackets || args.ignore_brackets,
    });
    for pattern in &args.find.find_path {
        find_rules.add_filter("path", pattern)?;
    }
    for pattern in &args.find.find_label {
        find_rules.add_filter("label", pattern)?;
    }
    for pattern in &args.find.find_core_path {
        find_rules.add_filter("core_path", pattern)?;
    }
    for pattern in &args.find.find_core_name {
        find_rules.add_filter("core_name", pattern)?;
    }
    for pattern in &args.find.find_crc32 {
        find_rules.add_filter("crc32", pattern)?;
    }
    for pattern in &args.find.find_db_name {
        find_rules.add_filter("db_name", pattern)?;
    }
    for pattern in &args.find.find_origin {
        find_rules.add_filter("origin", pattern)?;
    }

    let mut skip_any_rules = RetainItemGroup::new(RetainItemGroupOptions {
        invert_match: true,
        literal_text: args.skip_literal_text || args.literal_text,
        ignore_case: args.skip_ignore_case || args.ignore_case,
        whole_match: args.skip_whole_match || args.whole_match,
        any_match: true,
        ignore_brackets: args.skip_ignore_brackets || args.ignore_brackets,
    });
    for pattern in &args.skip.skip {
        skip_any_rules.add_filter("path", pattern)?;
        skip_any_rules.add_filter("label", pattern)?;
        skip_any_rules.add_filter("core_path", pattern)?;
        skip_any_rules.add_filter("core_name", pattern)?;
        skip_any_rules.add_filter("crc32", pattern)?;
        skip_any_rules.add_filter("db_name", pattern)?;
        skip_any_rules.add_filter("origin", pattern)?;
    }

    let mut skip_rules = RetainItemGroup::new(RetainItemGroupOptions {
        invert_match: true,
        literal_text: args.skip_literal_text || args.literal_text,
        ignore_case: args.skip_ignore_case || args.ignore_case,
        whole_match: args.skip_whole_match || args.whole_match,
        any_match: args.skip_any_match || args.any_match,
        ignore_brackets: args.skip_ignore_brackets || args.ignore_brackets,
    });
    for pattern in &args.skip.skip_path {
        skip_rules.add_filter("path", pattern)?;
    }
    for pattern in &args.skip.skip_label {
        skip_rules.add_filter("label", pattern)?;
    }
    for pattern in &args.skip.skip_core_path {
        skip_rules.add_filter("core_path", pattern)?;
    }
    for pattern in &args.skip.skip_core_name {
        skip_rules.add_filter("core_name", pattern)?;
    }
    for pattern in &args.skip.skip_crc32 {
        skip_rules.add_filter("crc32", pattern)?;
    }
    for pattern in &args.skip.skip_db_name {
        skip_rules.add_filter("db_name", pattern)?;
    }
    for pattern in &args.skip.skip_origin {
        skip_rules.add_filter("origin", pattern)?;
    }

    let mut replace_any_rules = EditValueGroup::new(EditValueGroupOptions {
        literal_text: args.replace_literal_text || args.literal_text,
        ignore_case: args.replace_ignore_case || args.ignore_case,
        whole_match: args.replace_whole_match || args.whole_match,
        edit_first: args.replace_first,
    });
    for pair in &args.replace.replace {
        replace_any_rules.add_filter_pair("path", pair, &args.replace_sep)?;
        replace_any_rules.add_filter_pair("label", pair, &args.replace_sep)?;
        replace_any_rules.add_filter_pair("core_path", pair, &args.replace_sep)?;
        replace_any_rules.add_filter_pair("core_name", pair, &args.replace_sep)?;
        replace_any_rules.add_filter_pair("crc32", pair, &args.replace_sep)?;
        replace_any_rules.add_filter_pair("db_name", pair, &args.replace_sep)?;
        replace_any_rules.add_filter_pair("origin", pair, &args.replace_sep)?;
    }

    let mut replace_rules = EditValueGroup::new(EditValueGroupOptions {
        literal_text: args.replace_literal_text || args.literal_text,
        ignore_case: args.replace_ignore_case || args.ignore_case,
        whole_match: args.replace_whole_match || args.whole_match,
        edit_first: args.replace_first,
    });
    for pair in &args.replace.replace_path {
        replace_rules.add_filter_pair("path", pair, &args.replace_sep)?;
    }
    for pair in &args.replace.replace_label {
        replace_rules.add_filter_pair("label", pair, &args.replace_sep)?;
    }
    for pair in &args.replace.replace_core_path {
        replace_rules.add_filter_pair("core_path", pair, &args.replace_sep)?;
    }
    for pair in &args.replace.replace_core_name {
        replace_rules.add_filter_pair("core_name", pair, &args.replace_sep)?;
    }
    for pair in &args.replace.replace_crc32 {
        replace_rules.add_filter_pair("crc32", pair, &args.replace_sep)?;
    }
    for pair in &args.replace.replace_db_name {
        replace_rules.add_filter_pair("db_name", pair, &args.replace_sep)?;
    }
    for pair in &args.replace.replace_origin {
        replace_rules.add_filter_pair("origin", pair, &args.replace_sep)?;
    }

    let mut all_playlists: Vec<RetroArchPlaylist> = load_all_playlists(&args.file)?;

    let mut total: usize = 0;
    for playlist in &mut all_playlists {
        total += playlist.len();

        if !args.raw_input {
            playlist.apply_default_values();
        }
        for update in &args.set_meta_key {
            let (key, value) = update.split_once('=').unwrap_or((update, ""));
            playlist.set_key_to_global_header(key, value)?;
        }
        for update in &args.add_item_key {
            let (key, value) = update.split_once('=').unwrap_or((update, ""));
            playlist.add_or_update_empty_key_to_items(key, value)?;
        }

        playlist.add_origin_key_to_items();

        if !find_any_rules.filters.is_empty() {
            playlist.retain_items(&find_any_rules, true);
        }
        if !find_rules.filters.is_empty() {
            playlist.retain_items(&find_rules, true);
        }
        if !skip_any_rules.filters.is_empty() {
            playlist.retain_items(&skip_any_rules, true);
        }
        if !skip_rules.filters.is_empty() {
            playlist.retain_items(&skip_rules, true);
        }
        if !normalize_strip_brackets_rules.filters.is_empty() {
            playlist.strip_brackets(&normalize_strip_brackets_rules);
        }
        if !normalize_whitespaces_rules.filters.is_empty() {
            playlist.strip_clean_whitespaces(&normalize_whitespaces_rules);
        }
        if !replace_any_rules.filters.is_empty() {
            playlist.replace_value(&replace_any_rules, true);
        }
        if !replace_rules.filters.is_empty() {
            playlist.replace_value(&replace_rules, true);
        }
    }

    let mut merged_playlist = RetroArchPlaylist::new();
    for addendum in all_playlists {
        merged_playlist.merge(&addendum);
    }

    if !args.uniq.is_empty() {
        merged_playlist.retain_uniq_items(&args.uniq, false);
    } else if !args.dups.is_empty() {
        merged_playlist.retain_uniq_items(&args.dups, true);
    }
    if args.exist {
        merged_playlist.retain_path_exist();
    } else if args.missing {
        merged_playlist.retain_path_missing();
    }

    let template = if args.template.is_some() {
        args.template
    } else if let Some(path) = args.template_file {
        Some(std::fs::read_to_string(&path.fullpath()?)?)
    } else {
        None
    };

    if !args.sort.is_empty() {
        merged_playlist.sort_items(&args.sort);
    }
    if args.invert {
        merged_playlist.invert_items();
    }
    // slice and max_count should be processed after sort and invert. A user defined different
    // order as a result of multiple unordered slices, is what the user has specially ordered.
    // Slicing can be used to manually re-order, therefore we don't want it to sort out again.
    if !args.slice.is_empty() {
        merged_playlist.retain_sliced_items(&args.slice)?;
    }
    if let Some(count) = args.max_count {
        merged_playlist.retain_max_count_items(count);
    }

    if !args.pick.is_empty() {
        merged_playlist.retain_pick_items(&args.pick, args.pick_keep)?;
    }

    // Remove "origin" should be after sort, uniq and pick, because those options can use origin
    // too.
    if !args.with_origin && template.is_none() {
        merged_playlist.remove_keys_from_items(&["origin".to_string()]);
    }

    if !args.raw_output {
        merged_playlist.apply_default_values();
    }

    // Run RetroArch before data output to screen or file. In case it fails, no data is output and
    // no file is written.
    if !args.launch.is_empty() {
        merged_playlist.launch(&args.launch)?;
    }

    let color_formatter = if args.color {
        Some(ColoredFormatter::with_styler(
            PrettyFormatter::new(),
            Styler {
                ..Default::default()
            },
        ))
    } else {
        None
    };

    // The output_data is created on demand only once. This is actually done for one case only: In
    // case we want to append without force and the quiet option is set. In this particular case we
    // avoid exporting json of merged_playlist, as we want to export only once after the append
    // process.
    let mut output_data = None;

    if !args.quiet {
        export_once(
            &mut output_data,
            &merged_playlist,
            color_formatter.as_ref(),
            template.as_ref(),
            args.template_html,
            &args.template_comment,
            total,
        )?;
        println!("{}", output(output_data.as_deref(), !args.disable_escape));
    }

    if let Some(path) = args.write.map(|p| p.expand_tilde()) {
        if args.append {
            if path.is_file() {
                if template.is_some() {
                    export_once(
                        &mut output_data,
                        &merged_playlist,
                        color_formatter.as_ref(),
                        template.as_ref(),
                        args.template_html,
                        &args.template_comment,
                        total,
                    )?;
                    path.append_file(&output(output_data.as_deref(), args.force_escape))?;
                } else {
                    // Existing file with append requires special handling.
                    let mut existing = RetroArchPlaylist::new();
                    existing.load(&path)?;
                    existing.append_items(&merged_playlist);
                    output_data = Some(existing.export_json(None)?);
                    path.write_file(&output(output_data.as_deref(), args.force_escape))?;
                }
            } else if args.force {
                path.create_parent()?;
                export_once(
                    &mut output_data,
                    &merged_playlist,
                    color_formatter.as_ref(),
                    template.as_ref(),
                    args.template_html,
                    &args.template_comment,
                    total,
                )?;
                path.write_file(&output(output_data.as_deref(), args.force_escape))?;
            } else {
                eprintln!(
                    "Error: Cannot append. Output file does not exists: {}",
                    path.as_string()
                );
            }
        } else if path.is_file() {
            if args.force {
                path.create_parent()?;
                export_once(
                    &mut output_data,
                    &merged_playlist,
                    color_formatter.as_ref(),
                    template.as_ref(),
                    args.template_html,
                    &args.template_comment,
                    total,
                )?;
                path.write_file(&output(output_data.as_deref(), args.force_escape))?;
            } else {
                eprintln!(
                    "Error: Cannot write. Output file exists already: {}",
                    path.as_string()
                );
            }
        } else {
            export_once(
                &mut output_data,
                &merged_playlist,
                color_formatter.as_ref(),
                template.as_ref(),
                args.template_html,
                &args.template_comment,
                total,
            )?;
            path.write_file(&output(output_data.as_deref(), args.force_escape))?;
        }
    }

    if args.count {
        let count = merged_playlist.len();
        if args.total {
            println!("{count} / {total}");
        } else {
            println!("{count}");
        }
    } else if args.total {
        println!("{total}");
    }

    Ok(())
}

/// Export and update `output_data` only, if it's currently `None`.
///
/// Export either `template` or `json`, depending on if `template` has any content available.
/// The data export is done only if `output_data` is `None`, and updates it to `Some` data
/// afterwards. This ensures the export process is done only once.
///
/// # Errors
///
/// Can fail while exporting data..
fn export_once(
    output_data: &mut Option<String>,
    playlist: &RetroArchPlaylist,
    formatter_settings: Option<&ColoredFormatter<PrettyFormatter<'_>>>,
    template: Option<&String>,
    escape_html: bool,
    comment_token: &str,
    total: usize,
) -> anyhow::Result<()> {
    if output_data.is_none() {
        if let Some(template) = template {
            *output_data =
                Some(playlist.export_template(template, escape_html, comment_token, total)?);
        } else {
            *output_data = Some(playlist.export_json(formatter_settings.cloned())?);
        }
    }

    Ok(())
}

/// Read and convert all lines from stdin as file paths.
fn paths_from_stdin() -> Vec<std::path::PathBuf> {
    let reader = std::io::stdin();
    reader
        .lines()
        .map_while(Result::ok)
        .map(std::path::PathBuf::from)
        .collect()
}

/// List of files to load and parse as `RetroArchPlaylist` data.
///
/// Special handling:
///     - empty list will result in a default `RetroArchPlaylist` configuration
///     - if filename is a `-` dash character only, then read the entire content of stdin as an
///     anonymous JSON content
///     - if filename is a `+` plus character only, then read all lines from stdin as file paths to
///     load
///
/// # Errors
///
/// Fails when stdin content cannot be parsed as JSON data object. Likewise will fail when any file
/// cannot be found or read, or cannot be parsed as JSON data object.
pub fn load_all_playlists(
    files: &Vec<std::path::PathBuf>,
) -> anyhow::Result<Vec<RetroArchPlaylist>> {
    let mut all_playlists: Vec<RetroArchPlaylist> = vec![];
    if files.is_empty() {
        all_playlists.push(RetroArchPlaylist::default());
    } else {
        if files.contains(&"-".into()) && files.contains(&"+".into()) {
            return Err(anyhow!(
                "Mixing reading stdin_data '-' and stdin_paths '+' not allowed."
            ));
        }
        for path in files {
            let mut playlist = RetroArchPlaylist::new();
            if path.as_str() == "-" {
                playlist
                    .load_from_stdin()
                    .with_context(|| "Could not load from stdin.")?;
                all_playlists.push(playlist);
            } else if path.as_str() == "+" {
                for s_path in paths_from_stdin() {
                    let mut s_playlist = RetroArchPlaylist::new();
                    s_playlist
                        .load(&s_path)
                        .with_context(|| format!("Could not load file: {}", s_path.as_string()))?;
                    all_playlists.push(s_playlist);
                }
            } else {
                playlist
                    .load(path)
                    .with_context(|| format!("Could not load file: {}", path.as_string()))?;
                all_playlists.push(playlist);
            }
        }
    }

    Ok(all_playlists)
}

/// Unpack the data, and additionally escape nonprintables depending on `escape` option.
fn output(output_data: Option<&str>, escape: bool) -> String {
    match output_data {
        Some(data) => {
            if escape {
                data.escape_nonprintables()
            } else {
                data.to_owned()
            }
        }
        None => String::new(),
    }
}
