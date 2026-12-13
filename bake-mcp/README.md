# bake-mcp

Expose Bake's command-line tools to an MCP client over standard input and output.

## Install and verify

Install the tools you want the server to use from the [Bake checkout](../README.md#install),
then install and run the server's detection command.

```sh
cargo install --locked --path bake-mcp
bake-mcp --detect
```

Detection lists the four CLI tools, their versions, and the executable paths
the server will use. The server checks explicit overrides first, then looks
around its executable and working directory, then searches PATH.

## Connect a client

Add a local stdio server named `bake` in your MCP client. Set the command
to `bake-mcp` and leave its arguments empty. For clients that use an
`mcpServers` JSON configuration, the entry looks like this.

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

If the client cannot find the server on PATH, put the absolute path to
`bake-mcp` in `command` and include `.exe` on Windows. To select a particular
CLI executable, set the corresponding variable in the server's environment
to its full path.

| Tool | Environment variable |
| --- | --- |
| `todo` | `BAKE_TODO_BIN` |
| `palmtree` | `BAKE_PALMTREE_BIN` |
| `spaghetti` | `BAKE_SPAGHETTI_BIN` |
| `butternut` | `BAKE_BUTTERNUT_BIN` |

Reconnect and call `bake_suite_info` to check detection from the client.
For project operations, supply an explicit path if the client's working
directory differs from your project's directory.

## Available operations

| Tool | Operations |
| --- | --- |
| `todo` | Find and list tasks, add or update tasks, manage tags and attachments, discover lists, scan comments, and import Markdown checkboxes. |
| `palmtree` | Read timer settings and presets, and generate a terminal command for starting a session from a todo item. |
| `spaghetti` | Read file and dependency trees, rank files by size, and run architectural diagnostics. |
| `butternut` | Read local Git and GitHub contribution calendars and streaks. |

GitHub activity uses the authenticated `gh` session visible to the server.
To start an interactive timer, run the command returned by
`palm_prepare_task` in your terminal.
