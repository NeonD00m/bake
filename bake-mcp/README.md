# bake-mcp

Bake MCP connects a local MCP client to `todo`, `palmtree`, `spaghetti`, and
`butternut`. The client launches `bake-mcp` as a local process over standard
input and output (stdio).

## Quick start with downloaded binaries

Start with `bake-mcp` and `todo`. Each tool has its own release archive. Choose
both archives for your OS and CPU, then put the executables in a directory you
control, such as `C:/Tools/Bake` on Windows. You can add the other three
companions later.

In Codex CLI, add this entry to `~/.codex/config.toml`. Use the real absolute
paths on your machine. On Unix, use the paths to `bake-mcp` and `todo` without
`.exe`.

```toml
[mcp_servers.bake]
command = "C:/Tools/Bake/bake-mcp.exe"
args = []

[mcp_servers.bake.env]
BAKE_TODO_BIN = "C:/Tools/Bake/todo.exe"
```

The explicit `BAKE_TODO_BIN` works even if the client's PATH differs from your
terminal's. For the config file location or other client formats, see
[Connect your client](#connect-your-client). Restart the client after editing its
configuration.

Create a disposable list in a new directory outside your checkout. In Windows
PowerShell, for example:

```powershell
$checkDir = New-Item -ItemType Directory (Join-Path ([IO.Path]::GetTempPath()) "bake-check-$([guid]::NewGuid())")
$list = Join-Path $checkDir.FullName 'my_todo.json'
& 'C:/Tools/Bake/todo.exe' new 'Verify Bake MCP' --path $list
$list
```

Ask the client to call `bake_suite_info` and confirm that Todo's path matches the
configuration. Then ask it to call `todo_list` with the absolute list path printed
above. The only task should be `Verify Bake MCP`. An absolute path is useful
because the client may start the server from a different working directory.
If the client asks for approval, approve those two read-only calls.

To add Palmtree, Spaghetti, or Butternut, put its executable beside `bake-mcp` or
set its [path override](#troubleshooting). Reconnect and check `bake_suite_info`
again to confirm which binary the client found.

## Install

From the root of your [Bake checkout](../README.md#install), install the server
and the CLI tools you want to use. You'll need a recent stable Rust toolchain
with Cargo.

```sh
cargo install --locked --path bake-mcp
cargo install --locked --path todoCli
cargo install --locked --path palmtree
cargo install --locked --path spaghetti
cargo install --locked --path butternut
```

Cargo normally installs binaries under `~/.cargo/bin`
(`%USERPROFILE%\.cargo\bin` on Windows). With that directory on your PATH, run
`bake-mcp --detect` to see which tools the server finds and which versions and
paths it will use.

To run from the checkout, build the workspace and point your client at the
server executable in `target/release` or `target/debug`. The workspace build
puts the companions beside the server. For separate build directories, use
absolute `BAKE_*_BIN` overrides. Set `BAKE_DEV_LOOKUP=1` in the server environment
to enable the additional developer search described in [Troubleshooting](#troubleshooting).

```sh
cargo build --workspace --release --locked
./target/release/bake-mcp --detect
```

In PowerShell, run the detection command as
`.\target\release\bake-mcp.exe --detect`.

## Connect your client

Register a local stdio server named `bake` with the command `bake-mcp` and an
empty argument list. Use the absolute path to the binary if you're running a
workspace build or your client has a different PATH from your terminal.
Include `.exe` on Windows. Use `--detect` only for the terminal check above.

### Codex CLI

```sh
codex mcp add bake -- bake-mcp
codex mcp list
```

You can also add an `[mcp_servers.bake]` table with `command = "bake-mcp"` in
`~/.codex/config.toml`. [Codex MCP docs](https://learn.chatgpt.com/docs/extend/mcp?surface=cli)

### Claude Code

Run these commands from the project where you want to use Bake.

```sh
claude mcp add --transport stdio bake -- bake-mcp
claude mcp list
```

Add `--scope user` before `bake` to register it for all your projects. [Claude Code MCP docs](https://code.claude.com/docs/en/mcp)

### Antigravity CLI

```sh
agy mcp add bake bake-mcp
agy mcp list
```

This registers Bake in your user config. For a workspace-only setup or for the
Antigravity IDE, use the JSON entry below in the appropriate config file. [Antigravity MCP docs](https://antigravity.google/docs/mcp/)

### Claude Desktop, Cursor, and Antigravity IDE

Add the `bake` entry under `mcpServers` in the file for your client. Keep any
other servers already configured.

| Client | Config file |
| --- | --- |
| Claude Desktop | `~/Library/Application Support/Claude/claude_desktop_config.json` on macOS or `%APPDATA%\Claude\claude_desktop_config.json` on Windows. [Claude Desktop setup](https://py.sdk.modelcontextprotocol.io/get-started/real-host/#claude-desktop) |
| Cursor | `.cursor/mcp.json` in the workspace or `~/.cursor/mcp.json` for your user. [Cursor MCP guide](https://cursor.com/guides/coding-agent-mcp) |
| Antigravity IDE | `.agents/mcp_config.json` in the workspace or `~/.gemini/config/mcp_config.json` for your user. [Antigravity MCP docs](https://antigravity.google/docs/mcp/) |

```json
{
  "mcpServers": {
    "bake": {
      "command": "bake-mcp",
      "args": []
    }
  }
}
```

For a Windows workspace build, set `command` to the absolute path to
`target/release/bake-mcp.exe` in your checkout. You can use forward slashes in
the JSON string. After saving, restart the client to load the configuration.

## Verify the connection

Try these read-only prompts in your client.

1. "Use `bake_suite_info` to show which Bake tools this client can find and which
   executable paths it will use."
2. "Use `todo_list` with the absolute path to the disposable list from the
   quick start. Show the tasks."
3. If you installed Palmtree, ask it to call `palm_get_presets`.

For repo operations, pass the absolute path to the intended todo file or
project directory. The client's working directory can differ from the one in
your terminal.

To run the local smoke test, build the workspace and run the script with Python 3
and Git available. From the checkout root, choose either build profile.

```sh
cargo build --workspace --locked
python bake-mcp/test_mcp.py

cargo build --workspace --release --locked
python bake-mcp/test_mcp.py --bin-dir target/release
```

`--bin-dir` selects the server and all four companions. It defaults to the
workspace's `target/debug` directory. For binaries in separate directories, use
`--server` and `--todo-bin`, `--spaghetti-bin`, `--butternut-bin`, or
`--palmtree-bin` as needed. The script launches with its own absolute
`BAKE_*_BIN` overrides and checks the server's reported paths. It writes tasks
only to a temporary list and also tests startup without any companions.

## Available operations

| Tool | Operations |
| --- | --- |
| `todo` | Discover and list tasks, add tasks, mark them complete or reopen them, delete them, manage tags and attachments, scan comments, and import Markdown checkboxes. |
| `palmtree` | Read timer settings and presets, and generate a terminal command for starting a session from a todo item. |
| `spaghetti` | Read file and dependency trees, rank files by lines of code, and run architectural diagnostics. |
| `butternut` | Read local Git and GitHub contribution calendars and streaks. |

Butternut uses `git` for local history and a signed-in `gh` CLI for GitHub
activity. Both commands need to be available in the server's environment for
their respective operations. Test GitHub activity separately through a signed-in
`gh` CLI.

To start an interactive timer, run the `pipe_command` returned by
`palm_prepare_task`. The `shell` option accepts `powershell` or `sh` and defaults
to PowerShell on Windows and `sh` on Unix. Use PowerShell 7.4 or later on Windows
to preserve the task text in the native pipeline. Pass an explicit list path or
select the personal list if your terminal's working directory or `TODO_FILE`
setting differs from the server's.

### Command deadlines

Each tool has a server-side deadline. A timeout is returned as an MCP tool
error with `structuredContent.code` set to `command_timeout` and
`structuredContent.timeout_ms` set to that command's deadline. For a timed-out
write such as `todo_add`, check the task list before retrying. The write may
have finished before its response was lost.

`bake_suite_info` probes installed binaries in parallel with a two-second
deadline per binary. A timed-out probe keeps the binary's path and installed
status, reports `version: null`, and adds the timeout details in `version_error`.

## Troubleshooting

If the client fails to start the server, check the executable path, restart the
client, and look at its MCP logs. In server mode, `stdout` carries JSON-RPC and
logs go to `stderr`. Keep any wrapper's diagnostic output on `stderr` too.

If a CLI is missing or the server finds a different build than you expected,
set its environment variable to the absolute path of the executable. Put it in
the server entry's `env` object for JSON configs, or use your client's
equivalent setting. Bake checks these overrides first, then checks for a
companion beside `bake-mcp`, then searches absolute directories on PATH. If an
override is invalid, Bake reports the error for that companion. Set
`BAKE_DEV_LOOKUP=1` to also search for local companions in the working directory
and for debug or release builds in workspace directories after the normal lookup.

| Tool | Environment variable |
| --- | --- |
| `todo` | `BAKE_TODO_BIN` |
| `palmtree` | `BAKE_PALMTREE_BIN` |
| `spaghetti` | `BAKE_SPAGHETTI_BIN` |
| `butternut` | `BAKE_BUTTERNUT_BIN` |

Reconnect and call `bake_suite_info` again to confirm the selected paths.
If a CLI is found but rejects an option used by MCP, reinstall that CLI from
the same checkout as the server. Add `--force` to the install command if Cargo
reports that the tool is already installed.
