# spaghetti

Explore a codebase through file trees, local import graphs, symbol outlines,
and rankings by source lines of code.

## Install

With Rust and Cargo installed, run this from the [Bake checkout](../README.md#install).

```sh
cargo install --locked --path spaghetti
spaghetti --version
```

## Explore a project

```sh
spaghetti tree . --loc --outline
spaghetti tree . --dep --short
spaghetti loc . --flat --limit 10
spaghetti print . --lang rust
```

`tree` shows the file layout. Add `--dep` for local import relationships,
including cycle annotations. `loc` ranks files by size, grouped by language
unless you pass `--flat`. `print` writes one file path per line.

For automated navigation, start with `spaghetti tree PATH --json --short --depth 1`.
Each row keeps its path relative to the scan directory, so identical basenames
stay distinguishable. Add `--loc` for source line counts or `--symbols` for
names, kinds, and one-based source lines. Add `--dep` to follow direct local
imports whose targets are also in the scan. JSON includes these details only
when requested. `spaghetti_tree` in Bake MCP exposes the same options.

Tree file names are colored by language in a terminal. Use `--color-distinct`
to assign colors by relative path from the existing palette, including when
redirecting output. `NO_COLOR` disables default colors, and `--no-color` takes
precedence over `--color-distinct`.

Use `--lang` or `--ext` to filter the scan, `--include` to add extensions
such as `proto`, and `--depth` to limit recursion. The scanner respects
`.gitignore` by default. Use `--no-ignore` to bypass those rules.

Import mapping covers C/C++, Python, JavaScript/TypeScript, Lua/Luau, Rust,
Go, PHP, and HTML/CSS. File listings and line counts cover additional
languages listed in `spaghetti --help`.

## Run diagnostics

```sh
spaghetti diag . -Wall
spaghetti diag . -Wall -Werror --no-color
spaghetti diag . -Wall --json
```

The checks flag files with no detected incoming imports, import cycles,
large files, and low doc-comment ratios. Enable all checks with `-Wall`.
Use `--god-loc` and `--doc-ratio` to adjust the size and comment thresholds.
In terminal output mode, `-Werror` exits with a failure status when the
checks report warnings.

Use `--json` for structured output and `--raw` for plain-text output.
See the [architecture plan](PLAN.md) and [language extension guide](ADDING_LANGUAGES.md)
for implementation details.
