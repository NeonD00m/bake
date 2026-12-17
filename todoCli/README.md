# todo

A keyboard-first task manager that keeps project and personal lists in plain JSON.

## Install

With Rust and Cargo installed, run this from the [Bake checkout](../README.md#install).

```sh
cargo install --locked --path todoCli
todo --version
```

## Quick start

Run these commands in a project with a fresh list. Task numbers start at zero.

```sh
todo n review the installation instructions --tag docs
todo list --tag docs --incomplete-only
todo complete 0
todo undo 0
```

Use `todo help` to see the commands and `todo help list` for listing and filter options.

| Task | Command |
| --- | --- |
| Search descriptions | `todo list --search installation` |
| Find completed tasks | `todo list --complete-only` |
| Exclude a tag | `todo list --not archived` |
| View another page | `todo list --page 2` |
| Edit a description | `todo edit 0` |
| Delete a task | `todo delete 0` |
| Add or remove a tag | `todo add 0 release` or `todo remove 0 release` |
| Attach or detach a file | `todo attach 0 README.md` or `todo detach 0 README.md` |
| List tasks with their files | `todo list --all` |
| Scan source files for TODO comments | `todo scan src` |
| Import Markdown checkboxes | `todo import checklist.md` |
| Find lists under the current directory | `todo discover` |

The scanner looks for `// TODO:`, `# TODO:`, and `-- TODO:` comments. Use
`todo scan src --json` to preview what it found. For Markdown, use
`todo import checklist.md --json` to preview, or include `--apply` to write the
imported tasks while getting JSON output.

## Choose a list

Todo stores attachment paths relative to the list's directory for files underneath
it or elsewhere in the same Git checkout.

By default, `todo` uses `my_todo.json` in the current directory or finds an
existing copy in a parent directory. Set `TODO_FILE` to use an existing file
as the default. Use `--path` to select a specific file or project directory,
and `--personal` to use `my_todo.json` in your home directory.

```sh
todo list --path ./my_todo.json
todo new book a dentist appointment --personal
```

Writes leave a `.todo-lock` file beside the list. Keep it in place so terminal
and MCP commands can coordinate writes to that list.

## Use from scripts

Use `--json` for structured task data and `--markdown` for Markdown checklists.
`--raw` disables paging and list headings. Display flags such as `--completion`
choose which task details appear alongside the description.

```sh
todo list --tag docs --json
todo list --markdown
todo print 0 --completion | palmtree start
```
