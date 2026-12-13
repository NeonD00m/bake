# palmtree

A terminal timer for alternating focus sessions and breaks.

## Install

With Rust and Cargo installed, run this from the [Bake checkout](../README.md#install).

```sh
cargo install --locked --path palmtree
palmtree --version
```

## Start a session

```sh
palmtree start "draft the release notes"
palmtree start "review the patch" --desktime
palmtree break --short 5
```

`start` repeats work and break phases until you quit. `break` starts a single
short-break timer. If you pipe input from another command, palmtree uses the
first line as the task label.

```sh
todo print 0 --completion | palmtree start
```

| Key | Action |
| --- | --- |
| `p` or Space | Pause or resume |
| `s` | Skip to the next phase |
| `w` | Toggle waiting at the end of a phase |
| `q` | Quit |

## Presets and settings

| Preset | Work | Short break | Long break | Work phases before a long break |
| --- | ---: | ---: | ---: | ---: |
| Default | 25 min | 5 min | 15 min | 4 |
| `--desktime` | 52 min | 17 min | 17 min | 4 |
| `--flow` | 90 min | 10 min | 10 min | 4 |

Override a preset with `--work`, `--short`, `--long`, and `--cycles`.
`--ago` counts the given minutes toward the first timer. `--wait` holds
the timer at the end of a phase until you resume it. Use `--bell-off` and
`--no-notification` to disable the terminal bell and desktop notifications.

```sh
palmtree --print --flow --work 75
palmtree save --desktime --work 50 --wait
palmtree --config
```

`save` writes settings to the OS-specific user config directory. Use
`--config` to find the file, `--print --json` to read the effective settings,
and `presets --json` to list the built-in preset values. Run
`palmtree help start` for the full flag list.

If an upgrade reports an outdated config, palmtree uses the built-in
defaults. Run `palmtree --config` to locate the older file and check its
values before running `palmtree save` with the settings you want to keep.
