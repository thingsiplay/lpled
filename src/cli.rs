#![allow(clippy::struct_excessive_bools)]

use std::path::PathBuf;

use clap::{Args, Parser};

static ALLOWED_KEY_NAMES: [&str; 7] = [
    "path",
    "label",
    "core_path",
    "core_name",
    "crc32",
    "db_name",
    "origin",
];

#[derive(Parser)]
#[command(
    about = "LPL Editor - RetroArch playlist filter and stream editor",
    version,
    author = "Tuncay D.",
    after_help = "https://github.com/thingsiplay/lpled",
    disable_colored_help = false,
    next_line_help = false
)]
pub struct Arguments {
    #[arg(
        value_hint = clap::ValueHint::FilePath,
        help = "Retroarch playlist file path, multiple files are merged, use '-' to read
json data content from stdin, or '+' to read list of paths from stdin",
    )]
    pub file: Vec<PathBuf>,

    #[arg(
        long,
        short = 'p',
        value_parser(ALLOWED_KEY_NAMES),
        hide_possible_values = true,
        value_name = "KEY",
        help_heading = "Interactive",
        help = "Select single game entry with fuzzy finder search menu by key"
    )]
    pub pick: Vec<String>,

    #[arg(
        long,
        help_heading = "Interactive",
        help = "Do not empty game items when pick menu is cancelled with ESC"
    )]
    pub pick_keep: bool,

    #[arg(
        long,
        short = 'L',
        value_name = "COMMAND",
        allow_hyphen_values = true,
        help_heading = "Interactive",
        help = "Run first game by RetroArch command, or add argument to command"
    )]
    pub launch: Vec<String>,

    #[arg(
        long,
        short = 'w',
        value_name = "PATH",
        value_hint = clap::ValueHint::FilePath,
        help_heading = "File Output",
        help = "Save processed output data as a file to disk"
    )]
    pub write: Option<PathBuf>,

    #[arg(
        long,
        short = 'f',
        help_heading = "File Output",
        help = "Always overwrite existing or create new file"
    )]
    pub force: bool,

    #[arg(
        long,
        short = 'a',
        help_heading = "File Output",
        help = "Keep existing file and header, append game items only"
    )]
    pub append: bool,

    #[arg(
        long,
        short = 'c',
        help_heading = "Screen Output",
        help = "Print number of matching game items from output"
    )]
    pub count: bool,

    #[arg(
        long,
        short = 't',
        help_heading = "Screen Output",
        help = "Print number of original game items from input"
    )]
    pub total: bool,

    #[arg(
        long,
        short = 'C',
        help_heading = "Screen Output",
        help = "Add colors to JSON formatted data when output on stdout"
    )]
    pub color: bool,

    #[arg(
        long,
        short = 'q',
        help_heading = "Screen Output",
        help = "Suppress normal data output on stdout"
    )]
    pub quiet: bool,

    #[arg(
        long,
        short = 'r',
        help_heading = "Structure",
        help = "No interpolation for DETECT and empty values in output"
    )]
    pub raw_output: bool,

    #[arg(
        long,
        short = 'R',
        help_heading = "Structure",
        help = "No interpolation for DETECT and empty values when reading"
    )]
    pub raw_input: bool,

    #[arg(
        long,
        short = 'e',
        help_heading = "Structure",
        conflicts_with = "disable_escape",
        help = "Always escape non-printables in stdout and file output"
    )]
    pub force_escape: bool,

    #[arg(
        long,
        short = 'E',
        help_heading = "Structure",
        help = "Never escape non-printables in stdout and file output"
    )]
    pub disable_escape: bool,

    #[arg(
        long,
        short = 'k',
        value_name = "NAME=VALUE",
        help_heading = "Structure",
        help = "Add key or update value if empty in each game item"
    )]
    pub add_item_key: Vec<String>,

    #[arg(
        long,
        short = 'K',
        value_name = "NAME=VALUE",
        help_heading = "Structure",
        help = "Always set or replace key with new value in global header"
    )]
    pub set_meta_key: Vec<String>,

    #[arg(
        long,
        short = 'o',
        help_heading = "Structure",
        help = "Keep origin key with path to playlist file in output"
    )]
    pub with_origin: bool,

    #[arg(
        long,
        short = 'F',
        value_name = "FORMAT",
        conflicts_with = "template_file",
        help_heading = "Template",
        help = "Map data to custom format structure in output"
    )]
    pub template: Option<String>,

    #[arg(
        long,
        short = 'T',
        value_name = "PATH",
        value_hint = clap::ValueHint::FilePath,
        help_heading = "Template",
        help = "Load custom format structure from file"
    )]
    pub template_file: Option<PathBuf>,

    #[arg(
        long,
        value_name = "TOKEN",
        default_value = "#",
        help_heading = "Template",
        help = "Sequence to recognize start of a comment"
    )]
    pub template_comment: String,

    #[arg(
        long,
        help_heading = "Template",
        help = "Escape all values as HTML output"
    )]
    pub template_html: bool,
    #[arg(
        long,
        short = 'm',
        value_name = "NUM",
        help_heading = "Listing",
        help = "Limit output to total number of game items"
    )]
    pub max_count: Option<usize>,

    #[arg(
        long,
        short = 'S',
        value_name = "START..END",
        allow_hyphen_values = true,
        help_heading = "Listing",
        help = "Range of game items by pos, starts at 1 and includes END"
    )]
    pub slice: Vec<String>,

    #[arg(
        long,
        short = 'x',
        help_heading = "Listing",
        conflicts_with = "missing",
        help = "Keep only game items with existing file at path"
    )]
    pub exist: bool,

    #[arg(
        long,
        short = 'X',
        help_heading = "Listing",
        help = "Keep only game items with missing file at path"
    )]
    pub missing: bool,

    #[arg(
        long,
        short = 'u',
        value_parser(ALLOWED_KEY_NAMES),
        hide_possible_values = true,
        conflicts_with = "dups",
        value_name = "KEY",
        help_heading = "Listing",
        help = "Exclude all duplicate game items compared by key"
    )]
    pub uniq: Vec<String>,

    #[arg(
        long,
        short = 'U',
        value_parser(ALLOWED_KEY_NAMES),
        hide_possible_values = true,
        value_name = "KEY",
        help_heading = "Listing",
        help = "Keep only duplicate game items compared by key"
    )]
    pub dups: Vec<String>,

    #[arg(
        long,
        short = 's',
        value_parser(ALLOWED_KEY_NAMES),
        hide_possible_values = true,
        value_name = "KEY",
        help_heading = "Listing",
        help = "Sort game items compared by key"
    )]
    pub sort: Vec<String>,

    #[arg(
        long,
        short = 'v',
        help_heading = "Listing",
        help = "Reverse order of game items in final output"
    )]
    pub invert: bool,

    #[arg(
        long,
        short = 'l',
        help_heading = "Filter Behavior",
        help = "Turn off regexp engine, compare fixed strings"
    )]
    pub literal_text: bool,

    #[arg(
        long,
        short = 'i',
        help_heading = "Filter Behavior",
        help = "Disable case sensitivity"
    )]
    pub ignore_case: bool,

    #[arg(
        long,
        short = 'g',
        help_heading = "Filter Behavior",
        help = "Must match from start to end against value"
    )]
    pub whole_match: bool,

    #[arg(
        long,
        short = 'y',
        help_heading = "Filter Behavior",
        help = "One pattern in group is enough to match for Find & Skip"
    )]
    pub any_match: bool,

    #[arg(
        long,
        short = 'b',
        help_heading = "Filter Behavior",
        help = "Ignore content between () and [] temporarily for Find & Skip"
    )]
    pub ignore_brackets: bool,

    #[command(flatten)]
    pub find: ArgumentsFind,

    #[arg(
        long,
        help_heading = "Find Filter",
        help = "Turn off regexp engine, compare fixed strings"
    )]
    pub find_literal_text: bool,

    #[arg(long, help_heading = "Find Filter", help = "Disable case sensitivity")]
    pub find_ignore_case: bool,

    #[arg(
        long,
        help_heading = "Find Filter",
        help = "Must match from start to end against value"
    )]
    pub find_whole_match: bool,

    #[arg(
        long,
        help_heading = "Find Filter",
        help = "One pattern in group is enough to match"
    )]
    pub find_any_match: bool,

    #[arg(
        long,
        help_heading = "Find Filter",
        help = "Ignore content between () and [] temporarily"
    )]
    pub find_ignore_brackets: bool,

    #[command(flatten)]
    pub skip: ArgumentsSkip,

    #[arg(
        long,
        help_heading = "Skip Filter",
        help = "Turn off regexp engine, compare fixed strings"
    )]
    pub skip_literal_text: bool,

    #[arg(long, help_heading = "Skip Filter", help = "Disable case sensitivity")]
    pub skip_ignore_case: bool,

    #[arg(
        long,
        help_heading = "Skip Filter",
        help = "One pattern in group is enough to match"
    )]
    pub skip_any_match: bool,

    #[arg(
        long,
        help_heading = "Skip Filter",
        help = "Must match from start to end against value"
    )]
    pub skip_whole_match: bool,

    #[arg(
        long,
        help_heading = "Skip Filter",
        help = "Ignore content between () and [] temporarily"
    )]
    pub skip_ignore_brackets: bool,

    #[arg(
        short = 'B',
        long,
        value_parser(ALLOWED_KEY_NAMES),
        hide_possible_values = true,
        value_name = "KEY",
        help_heading = "Normalize Filter",
        help = "Remove content between () and [] by key"
    )]
    pub normalize_strip_brackets: Vec<String>,

    #[arg(
        short = 'W',
        long,
        value_parser(ALLOWED_KEY_NAMES),
        hide_possible_values = true,
        value_name = "KEY",
        help_heading = "Normalize Filter",
        help = "Trim and collapse whitespace by key"
    )]
    pub normalize_whitespaces: Vec<String>,

    #[command(flatten)]
    pub replace: ArgumentsReplace,

    #[arg(
        long,
        help_heading = "Replace Filter",
        help = "Turn off regexp engine, compare fixed strings"
    )]
    pub replace_literal_text: bool,

    #[arg(
        long,
        help_heading = "Replace Filter",
        help = "Disable case sensitivity"
    )]
    pub replace_ignore_case: bool,

    #[arg(
        long,
        help_heading = "Replace Filter",
        help = "Must match from start to end against value"
    )]
    pub replace_whole_match: bool,

    #[arg(
        short = '1',
        long,
        help_heading = "Replace Filter",
        help = "Modify only first occurence of PATTERN match"
    )]
    pub replace_first: bool,

    #[arg(
        short = 'J',
        long,
        value_name = "TOKEN",
        default_value = "=",
        help_heading = "Replace Filter",
        help = "Separator between PATTERN and TO"
    )]
    pub replace_sep: String,
}

#[derive(Args)]
#[group(required = false, multiple = true)]
pub struct ArgumentsFind {
    #[arg(
        long,
        value_name = "PATTERN",
        help_heading = "Find Filter",
        help = "Keep only game items matching PATTERN at any key"
    )]
    pub find: Vec<String>,

    #[arg(
        long,
        alias = "path",
        value_name = "PATTERN",
        help_heading = "Find Filter",
        help = "Keep only game items matching PATTERN at path"
    )]
    pub find_path: Vec<String>,

    #[arg(
        long,
        alias = "label",
        value_name = "PATTERN",
        help_heading = "Find Filter",
        help = "Keep only game items matching PATTERN at label"
    )]
    pub find_label: Vec<String>,

    #[arg(
        long,
        alias = "core-path",
        alias = "find-core_path",
        value_name = "PATTERN",
        help_heading = "Find Filter",
        help = "Keep only game items matching PATTERN at core_path"
    )]
    pub find_core_path: Vec<String>,

    #[arg(
        long,
        alias = "core-name",
        alias = "find-core_name",
        value_name = "PATTERN",
        help_heading = "Find Filter",
        help = "Keep only game items matching PATTERN at core_name"
    )]
    pub find_core_name: Vec<String>,

    #[arg(
        long,
        alias = "crc32",
        value_name = "PATTERN",
        help_heading = "Find Filter",
        help = "Keep only game items matching PATTERN at crc32"
    )]
    pub find_crc32: Vec<String>,

    #[arg(
        long,
        alias = "db-name",
        alias = "find-db_name",
        value_name = "PATTERN",
        help_heading = "Find Filter",
        help = "Keep only game items matching PATTERN at db_name"
    )]
    pub find_db_name: Vec<String>,

    #[arg(
        long,
        alias = "origin",
        value_name = "PATTERN",
        help_heading = "Find Filter",
        help = "Keep only game items matching PATTERN at origin"
    )]
    pub find_origin: Vec<String>,
}

#[derive(Args)]
#[group(required = false, multiple = true)]
pub struct ArgumentsSkip {
    #[arg(
        long,
        value_name = "PATTERN",
        help_heading = "Skip Filter",
        help = "Exclude game items matching PATTERN at any key"
    )]
    pub skip: Vec<String>,

    #[arg(
        long,
        value_name = "PATTERN",
        help_heading = "Skip Filter",
        help = "Exclude game items matching PATTERN at path"
    )]
    pub skip_path: Vec<String>,

    #[arg(
        long,
        value_name = "PATTERN",
        help_heading = "Skip Filter",
        help = "Exclude game items matching PATTERN at label"
    )]
    pub skip_label: Vec<String>,

    #[arg(
        long,
        alias = "skip-core_path",
        value_name = "PATTERN",
        help_heading = "Skip Filter",
        help = "Exclude game items matching PATTERN at core_path"
    )]
    pub skip_core_path: Vec<String>,

    #[arg(
        long,
        alias = "skip-core_name",
        value_name = "PATTERN",
        help_heading = "Skip Filter",
        help = "Exclude game items matching PATTERN at core_name"
    )]
    pub skip_core_name: Vec<String>,

    #[arg(
        long,
        value_name = "PATTERN",
        help_heading = "Skip Filter",
        help = "Exclude game items matching PATTERN at crc32"
    )]
    pub skip_crc32: Vec<String>,

    #[arg(
        long,
        alias = "skip-db_name",
        value_name = "PATTERN",
        help_heading = "Skip Filter",
        help = "Exclude game items matching PATTERN at db_name"
    )]
    pub skip_db_name: Vec<String>,

    #[arg(
        long,
        value_name = "PATTERN",
        help_heading = "Skip Filter",
        help = "Exclude game items matching PATTERN at origin"
    )]
    pub skip_origin: Vec<String>,
}

#[derive(Args)]
#[group(required = false, multiple = true)]
pub struct ArgumentsReplace {
    #[arg(
        long,
        value_name = "PATTERN=TO",
        help_heading = "Replace Filter",
        help = "Modify text from PATTERN to TO at any key"
    )]
    pub replace: Vec<String>,

    #[arg(
        long,
        value_name = "PATTERN=TO",
        help_heading = "Replace Filter",
        help = "Modify text from PATTERN to TO at path"
    )]
    pub replace_path: Vec<String>,

    #[arg(
        long,
        value_name = "PATTERN=TO",
        help_heading = "Replace Filter",
        help = "Modify text from PATTERN to TO at label"
    )]
    pub replace_label: Vec<String>,

    #[arg(
        long,
        alias = "replace-core_path",
        value_name = "PATTERN=TO",
        help_heading = "Replace Filter",
        help = "Modify text from PATTERN to TO at core_path"
    )]
    pub replace_core_path: Vec<String>,

    #[arg(
        long,
        alias = "replace-core_name",
        value_name = "PATTERN=TO",
        help_heading = "Replace Filter",
        help = "Modify text from PATTERN to TO at core_name"
    )]
    pub replace_core_name: Vec<String>,

    #[arg(
        long,
        value_name = "PATTERN=TO",
        help_heading = "Replace Filter",
        help = "Modify text from PATTERN to TO at crc32"
    )]
    pub replace_crc32: Vec<String>,

    #[arg(
        long,
        alias = "replace-db_name",
        value_name = "PATTERN=TO",
        help_heading = "Replace Filter",
        help = "Modify text from PATTERN to TO at db_name"
    )]
    pub replace_db_name: Vec<String>,

    #[arg(
        long,
        alias = "replace-origin",
        value_name = "PATTERN=TO",
        help_heading = "Replace Filter",
        help = "Modify text from PATTERN to TO at origin"
    )]
    pub replace_origin: Vec<String>,
}
