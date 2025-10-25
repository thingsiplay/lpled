# LPL Editor

RetroArch playlist filter and stream editor.

- Author: [Tuncay D.](https://github.com/thingsiplay)
- Source: [Github](https://github.com/thingsiplay/lpled)
- Package: [Crates.io](https://crates.io/crates/lpled)
- License: [MIT](LICENSE)

## Examples

Note: In the code examples below, "quotes" are added to aid with syntax
highlighting of options and arguments. Often quotes are not needed, when there
are no space and special characters in filenames or arguments.

### Input and output files

Show list of all available options:

```bash
lpled --help
```

Load file, apply standard operations and output to screen:

```bash
lpled "tests/data/mario.lpl"
```

Multiple files are merged automatically:

```bash
lpled "tests/data/fzero.lpl" "tests/data/mario.lpl"
```

Read JSON content data from stdin:

```bash
cat "tests/data/mario.lpl" | lpled "-"
```

Read list of files from stdin:

```bash
find "tests/data" -type "f" | lpled "+"
```

Save output to file:

```bash
lpled --write "mario_out.lpl" "tests/data/mario.lpl"
```

Existing files are protected. Force overwrite existing:

```bash
lpled --force --write "mario_out.lpl" "tests/data/mario.lpl"
```

Add terminal colors to data output (Note: This affects stdout only when it is
JSON format, `--write` operation is not affected):

```bash
lpled --color "tests/data/mario.lpl"
```

### Search filters

Note: By default Regular Expression (or "Regex" for short) is enabled for
filters. Regex is powerful and prone to error; a language on it's own. The same
concept used by `grep` in example. Learn more about it at: [Regular
Expression on Wikipedia](https://en.wikipedia.org/wiki/Regular_expression)

Reduce list output to only matching Regex `"^Co..on"` game items in their
`"label"` field:

```bash
lpled --find-label "^Co..on" "tests/data/history.lpl"
```

"Find Filter" have shorter names for quick access:

```bash
# Identical to `--find-path`:
lpled --path "Cotton" "tests/data/history.lpl"

# Identical to `--find-label`:
lpled --label "Cotton" "tests/data/history.lpl"

# Identical to `--find-core-path`:
lpled --core-path "Cotton" "tests/data/history.lpl"

# Identical to `--find-core-name`:
lpled --core-name "Cotton" "tests/data/history.lpl"

# Identical to `--find-crc32`:
lpled --crc32 "Cotton" "tests/data/history.lpl"

# Identical to `--find-db-name`:
lpled --db-name "Cotton" "tests/data/history.lpl"

# Identical to `--find-origin`:
lpled --origin "Cotton" "tests/data/history.lpl"
```

Disable regular expression engine for "Find Filter" only:

```bash
lpled --find-literal-text --find-label "(USA" "tests/data/history.lpl"
```

Exclude game entries matching a filter on any key:

```bash
lpled --skip "Nintendo" "tests/data/history.lpl"
```

### Filter behaviour

Treat lowercase and uppercase as same characters for any "Find Filter":

```bash
lpled --find-ignore-case --find-label "cotton" "tests/data/history.lpl"
```

Global effect: treat lowercase and uppercase as same characters for all Filter
types:

```bash
lpled --ignore-case --find-label "cotton" --skip-db-name "mame" "tests/data/history.lpl"
```

All pattern in a filter group are required to match (AND logic). All "Find
Filter" form a group, "Skip Filter" are another. With option `--find-any-match`
a single find pattern is enough to match for it's inclusion (OR logic):

```bash
lpled --find-any-match --find-core-name "Kronos" --find-label "Cotton" "tests/data/history.lpl"
```

### Edit listings

Sort game entries first by value of key `"db_name"`, and then secondary by
`"label"`:

```bash
lpled --sort "db_name" --sort "label" "tests/data/history.lpl"
```

Exclude all duplicate game entries. Treat games as duplicates only if the
values of `"path"`, `"core_name"` and `"db_name"` combined together is unique,
regardless of other keys. Also display the count and total count of entries
after filter:

```bash
lpled --count --total -u "path" -u "core_name" -u "db_name" "tests/data/fzero.lpl" "tests/data/history.lpl"
```

Find the duplicate entry that was excluded earlier. Also include the `"origin"`
key in the output, so we know where it is from:

```bash
lpled --with-origin -ct -U "path" -U "core_name" -U "db_name" "tests/data/fzero.lpl" "tests/data/history.lpl"
```

Let's get the first two `"..2"`, fifth to sixth `"5..6"` and last entry `"-1"`
of a list:

```bash
lpled --slice "..2" --slice "5..6" --slice "-1" "tests/data/mario.lpl"
```

### Modify values

Replace every occurrence of part `"/tuncay/Emulation/"` with `"/user/Games/` at
key `"path"` for every game item entry:

```bash
lpled --replace-path "/tuncay/Emulation/=/user/Games/" "tests/data/neogeo.lpl"
```

### Custom formats

Output in custom format defined on the fly (`-F` is short for `--template`):

```bash
lpled -F "{path}" "tests/data/mario.lpl"
```

A more complex format. Notice the usage of single quotes `'` instead double
quotes `"`. This is done so that the Shell interpreter of your system does not
interfere with the newline sequence `'\n'`:

```bash
lpled --template '{items}{label}\n\t{core_name}\n\n{/items}{count}' "tests/data/mario.lpl"
```

Use predefined template from file:

```bash
lpled --template-file "templates/ini" "tests/data/mario.lpl"
```

### Pick search menu

Select a game entry from a fzf-like list with a builtin fuzzy finder search.
The menu has some temporary filtering on its own. These are only available in
the search bar while the menu is open, such as `!Mario` to hide all elements
which includes `"Mario"`. This is NOT Regular Expression. More about the
integrated menu functionality from `nucleo-picker` project at: [USAGE for
nucleo-picker](https://github.com/autobib/nucleo-picker/blob/HEAD/USAGE.md)

Specify to show `"label"` only:

```bash
lpled --pick "label" "tests/data/mario.lpl"
```

Specify multiple keys to list and be able to filter by interactive search (`-p`
is short for `--pick`):

```bash
lpled -p "label" -p "core_name" -p "db_name" "tests/data/mario.lpl"
```

Combine key to pick `"label"` with custom output key `"path"`:

```bash
lpled --pick "label" --template "{path}" "tests/data/mario.lpl"
```

### Run RetroArch

Play the first matching game by directly running it with `retroarch` executable:

```bash
lpled --launch "retroarch" "tests/data/neogeo.lpl"
# --launch option interpreted and run as command:
retroarch --libretro "/home/tuncay/.config/retroarch/cores/geolith_libretro.so" "/home/tuncay/Emulation/Roms/neogeo/neogeo_neo/2020bb.neo"
```

Additional arguments can be given to RetroArch command (`-L` is short for
`--launch`) when used multiple times:

```bash
lpled -L "retroarch" -L "--set-shader" -L "" "tests/data/neogeo.lpl"
# -L options interpreted and run as command:
retroarch --set-shader "" --libretro "/home/tuncay/.config/retroarch/cores/geolith_libretro.so" "/home/tuncay/Emulation/Roms/neogeo/neogeo_neo/2020bb.neo"
```
