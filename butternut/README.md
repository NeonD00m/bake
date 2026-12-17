# butternut

View Git and GitHub contribution calendars and streaks in the terminal.

## Install

With Rust and Cargo installed, run this from the [Bake checkout](../README.md#install).

```sh
cargo install --locked --path butternut
butternut --version
```

Local mode requires `git` on PATH. GitHub mode requires the `gh` CLI on PATH
and an authenticated session. Run `gh auth login` if you need to sign in.

## Local Git activity

```sh
butternut --path .
butternut --path . --me --weeks 12
butternut --path . --author "Ada Lovelace" --year 2025
```

Local mode counts commits across refs. It includes all authors by default.
`--author` filters by author and `--me` uses the repository's configured Git
user name.

## GitHub activity

```sh
butternut
butternut --user octocat --year 2025
```

Without arguments, butternut requests the contribution calendar for the
authenticated GitHub account. Use `--user` to look up a different account.

## Date ranges and JSON

Use `--weeks N` for a recent window, `--year YYYY` for a calendar year, or
`--since` and `--until` for custom bounds in `YYYY-MM-DD` format. Use
`--json` for the calendar counts and streak statistics as structured data.

```sh
butternut --path . --since 2025-01-01 --until 2025-03-31 --json
butternut --help
```
