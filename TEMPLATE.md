# LPL Editor

RetroArch playlist filter and stream editor.

- Author: [Tuncay D.](https://github.com/thingsiplay)
- Source: [Github](https://github.com/thingsiplay/lpled)
- Package: [Crates.io](https://crates.io/crates/lpled)
- License: [MIT](LICENSE)

## Template

```bash
lpled --template 'FORMAT'
```

By default the output format is the same as the reading input format; in JSON.
However with `--template FORMAT` (or `-F` for short) it is possible to define a
custom output structure on the fly. `"FORMAT"` can contain any literal text to
output, plus special instructions for the template engine. Special instructions
are replaced by content before it's output.

### Literal text

`"text"`

Any text that is not a special instruction will be output as it is. This can be
used to give additional information or context. Just text on its own without
accessing the data is not very useful, but can be used to customize the output.

```bash
$ lpled -F 'hello 123' --label "Cotton" "tests/data/history.lpl"
hello 123
hello 123
```

### Keys and variables

`{label}`

To access content from the playlist data, put the name of the key between
opening curly brace `{` and closing `}`, such as `"{label}"`. These
instructions are then later replaced by the content of the game keys value. If
no key with that name exists, then nothing is printed at its place.

```bash
$ lpled -F '{x}{label}' --label "Cotton" "tests/data/history.lpl"
Cotton 2 (JUET 970902 V1.000)
Fantastic Night Dreams - Cotton (USA)
```

Access to current index and count are available too:

- `{pos}`: current index position of game that is processed
- `{count}`: number of all game items left after filters are applied
- `{total}`: number of all game items before any filter applied

```bash
$ lpled -F '{pos}. {label}' --label "Cotton" "tests/data/history.lpl"
1. Cotton 2 (JUET 970902 V1.000)
2. Fantastic Night Dreams - Cotton (USA)
```

Or:

```bash
$ lpled -F '{pos}/{count} {label}' --label "Cotton" "tests/data/history.lpl"
1/2 Cotton 2 (JUET 970902 V1.000)
2/2 Fantastic Night Dreams - Cotton (USA)
```

### Escape sequences

`\n \t \\ \{`

There are a few special sequences with a special meaning. Escape sequences
begin with a backslash `\` character. A `\n` is replaced by an actual newline
character, and a `\t` likewise by a tab character. These can help structuring
your output format.

Normally curly braces `{` are used to access playlist data, as they are part of
the special instructions. Escape a curly brace with a preceding backslash `\{`
to literally output the curly brace. Similarly the backslash character itself
can be output literally by double backslash `\\` .

### Segments

`header{items}body{/items}footer`

The user template will be broken up into 3 segments: `header`, `body` and
`footer` . Any of these segments are optional and can contain literal text and
special instructions to fill in with data. They are divided by `{items}` and
`{/items}`, which itself are optional as well.

- `header`: (optional) Output only once at the beginning.
- `body`: Access every game item content in a loop.
- `footer`: (optional) Output only once at the end.
- `{items}` and `{/items}`: (optional) Divides each segment. If any of these
  instructions are missing, then they will be inserted automatically at the
  beginning or end.

Therefore without `{items}` and `{/items}`, the whole template becomes `body`.
So `body` and `{items}body` are equivalent to `{items}body{/items}` .

```bash
$ lpled -F '{label}' --label "Cotton" "tests/data/history.lpl"
Cotton 2 (JUET 970902 V1.000)
Fantastic Night Dreams - Cotton (USA)

$ lpled -F '{items}{label}{/items}' --label "Cotton" "tests/data/history.lpl"
Cotton 2 (JUET 970902 V1.000)
Fantastic Night Dreams - Cotton (USA)
```

`header` and `footer`: These segments are output one time. Useful for content
that should appear only once, without being evaluated for each game entry. We
can also access the data and keys only available in these segments, such as
`{sort_mode}` or `{default_core_name}` in example.

`body`: This segment will loop over each game item entry and access it's keys,
such as `{label}` or `{path}` .

```bash
$ lpled -F '{label}{/items}Count: [{count}]' --label "Cotton" "tests/data/history.lpl"
Cotton 2 (JUET 970902 V1.000)
Fantastic Night Dreams - Cotton (USA)
Count: [2]
```

```bash
$ lpled -F 'Filter: "Cotton"\nRESULTS\n{items}\t{label}{/items}\nEND' --label "Cotton" "tests/data/history.lpl"
Filter: "Cotton"
RESULTS
        Cotton 2 (JUET 970902 V1.000)
        Fantastic Night Dreams - Cotton (USA)
END
```

#### Newline magic for segments

There is also some normalization of newlines before and after each `{items}`
and `{/items}` going on. It tries to automatically determine if a newline
character should be added or not, to make it easy to use at the commandline.
That's why you don't always need to add a newline sequence `\n`.

In example in the `body` segment, a line ending for each game entry is added
automatically if missing. So `"{label}"` and `"{label}\n"` are the same, but a
preceding one `"\n{label}"` is not. If you don't get the desired results, you
might need to experiment a little bit; in example try double newlines `\n\n` .

```bash
$ lpled -F '\nGame:\n{label}' --label "Cotton" "tests/data/history.lpl"
Game:
Cotton 2 (JUET 970902 V1.000)

Game:
Fantastic Night Dreams - Cotton (USA)
```

```bash
$ lpled -F '{items}\nGame:\n{label}' --label "Cotton" "tests/data/history.lpl"
Game:
Cotton 2 (JUET 970902 V1.000)
Game:
Fantastic Night Dreams - Cotton (USA)
```

### Load from file

```bash
lpled --template-file "PATH"
```

With `--template-file "PATH"` (or `-T` for short) the template definition can
be loaded up from a file directly. This has some advantages over the on-the-fly
definition. First, it can be run by a simple filename. But probably more
important is the fact, that no longer the shell interferes with the template
instructions. In example we have less to worry about quoting. And the content
of the template file can be formatted with newline characters directly, instead
working with `\n` .

Let's look at such a template file content:

```bash
$ cat "templates/ini"
{items}

[{pos}]
path = {path}
label = {label}
core_path = {core_path}
core_name = {core_name}
crc32 = {crc32}
db_name = {db_name}
origin = {origin}
{/items}
```

No escape characters. Wonderful.

```bash
$ lpled -T "templates/ini" --label "Cotton" "tests/data/history.lpl"
[1]
path = /home/tuncay/Emulation/Roms/arcade/arcade_stv/cotton2.zip
label = Cotton 2 (JUET 970902 V1.000)
core_path = /home/tuncay/.config/retroarch/cores/kronos_libretro.so
core_name = Sega - Saturn/ST-V (Kronos)
crc32 = 9E20EDA6|crc
db_name = MAME.lpl
origin = /home/tuncay/Projects/lpled/lpled/tests/data/history.lpl

[2]
path = /home/tuncay/Emulation/Roms/pcenginecd/pcenginecd_redump/Fantastic Night Dreams - Cotton (USA).chd
label = Fantastic Night Dreams - Cotton (USA)
core_path = /home/tuncay/.config/retroarch/cores/mednafen_pce_libretro.so
core_name = NEC - PC Engine / SuperGrafx / CD (Beetle PCE)
crc32 = 00000000|crc
db_name =
origin = /home/tuncay/Projects/lpled/lpled/tests/data/history.lpl
```

### HTML

`<html></html>`

There is a builtin special routine to escape all characters for use in valid
HTML documents. This will in example transform a `&` into `&amp;` sequences. To
activate this, use the commandline option `--template-html` . Alternatively if
the template sequence starts at first line with a `<` character and that line
contains somewhere either `html` or `xml`, then its assumed to be HTML
compatible output. In this case no option is needed, as this magic line is all
you need.

Let's look into an example. Overall it can be a bit tricky to get the correct
formatting with complex templates like these. Look where the `{items}` and
`{/items}` in the template are, to get the desired output:

```bash
cat "templates/html"
```

Template file "html":

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <title>LPL Editor HTML template</title>
  </head>
  <body>
    <p>Total: {total}</p>
    <ul>
      {items}
      <li>{label}</li>
      {/items}
    </ul>
  </body>
</html>
```

Using that template file in a command:

```bash
lpled -T "templates/html" --find 'Conker|Cathy' "tests/data/history.lpl" "tests/data/neogeo.lpl"
```

Outputs:

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <title>LPL Editor HTML template</title>
  </head>
  <body>
    <p>Total: 478</p>
    <ul>
      <li>Conker&#39;s Bad Fur Day (USA)</li>
      <li>Top Hunter - Roddy &amp; Cathy (NGH-046)</li>
      <li>Top Hunter - Roddy &amp; Cathy (NGM-046)</li>
    </ul>
  </body>
</html>
```

Not only the `&` is escaped into `&amp;`, but also the `'` into `&#39;` . And
we didn't need to activate the `--template-html` option, as the magic first
line recognized the template as a HTML.

### Comments

`# comment`

You can even put comments into the template structure. Comments will be
stripped out automatically before reading rest of the structure. They can be
useful to describe what or why something is done in the template file. By
default, a comment is marked by a hash symbol `#` (called the "comment token"),
but can be specified to be anything with option `--template-comment "TOKEN"`.

There are two types of comments:

1. `{path} # line comment` can be on the same line as other text. Anything
   after the "comment token" and including the text and the token will be
   removed. Leaving any text before the token intact. In example this line would
   resolve into `{path}` .
2. `# block comment` appear at the beginning of a line, without any other text
   or space before it. A block comment will also remove the entire line with
   the line ending, not just the comment text.
