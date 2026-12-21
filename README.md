# bake

my goal is just to have fun coding rust and create mini-side projects which might actually be useful!
*(emphasis on "might")*

usually I focus on minimizing bloat and keeping it to the core necessary features, so file sizes are tiny and performance is never a problem

## install

### Download a binary

Open the release for the tool you want and choose the archive that matches your
operating system and CPU. You can run these binaries without installing Rust.

| Tool | Release downloads |
| --- | --- |
| `todo` | [Todo 0.10.0](https://github.com/NeonD00m/bake/releases/tag/todo-v0.10.0) |
| `palmtree` | [Palmtree 0.3.0](https://github.com/NeonD00m/bake/releases/tag/palmtree-v0.3.0) |
| `spaghetti` | [Spaghetti 0.2.3](https://github.com/NeonD00m/bake/releases/tag/spaghetti-v0.2.3) |
| `butternut` | [Butternut 0.3.0](https://github.com/NeonD00m/bake/releases/tag/butternut-v0.3.0) |
| `bake-mcp` | [Bake MCP 0.1.0](https://github.com/NeonD00m/bake/releases/tag/bake-mcp-v0.1.0) |

- **Windows x64.** Extract the `-windows-x64.zip` archive. Move the `.exe` to a
  directory such as `%LOCALAPPDATA%\Programs\Bake\bin`. Add that directory to
  your user `Path` under **Edit environment variables for your account**.
- **Linux x64 and Apple silicon Macs.** Choose `-linux-x64.tar.gz` or
  `-macos-arm64.tar.gz` and extract it with `tar -xzf`. Move the executable
  to `~/.local/bin` (create the directory if needed). If your shell cannot find
  it, add `export PATH="$HOME/.local/bin:$PATH"` to your shell's startup file.

Open a fresh terminal and run the installed command with `--version`, such as
`palmtree --version`. If you installed Bake MCP, follow the
[MCP quick start](bake-mcp/README.md#quick-start-with-downloaded-binaries).

### Build from source

Use Rust 1.97.1 with Cargo, the toolchain used by the CI workflows. With rustup,
install it with `rustup toolchain install 1.97.1 --profile minimal`. To select it
for an install command, use `cargo +1.97.1` in place of `cargo`.
The workspace checks run on Windows x64, Linux x64, and macOS arm64.

Clone or download this repo and open a terminal in the checkout. If you're reading
this on a feature branch, check out that branch before installing.

```sh
git clone https://github.com/NeonD00m/bake.git
cd bake
```

Run whichever lines match the tools you want.

```sh
cargo install --locked --path todoCli
cargo install --locked --path palmtree
cargo install --locked --path spaghetti
cargo install --locked --path butternut
cargo install --locked --path bake-mcp
```

Cargo installs commands into its `bin` directory, usually `~/.cargo/bin`
(`%USERPROFILE%\.cargo\bin` on Windows). If your shell can't find a command,
add that directory to your PATH and open a new terminal. Try `todo --version`
or `bake-mcp --detect` to check the install.

## projects

### [todo](todoCli/README.md)
no clever name because I was lazy, though I initially named the exe "mytodo" so that's why it saves to "my_todo.json"

- lightweight task manager focused on fast keyboard workflows
- features quick single-line task creation, **tags** to organize tasks by keywords, and attaching associated files
- paged listing and search filters across task descriptions, tags, and completion status
- `scan` command to import "// TODO:" comments from files and directories (supports a few different languages)

### [palmtree](palmtree/README.md)
palm trees and beaches are relaxing and I needed this at a high stress time, plus pomodoro is supposedly pronounced "palm"-odoro

- Pomodoro timer with work and break cycles, pause controls, and desktop alerts
- presets for classic Pomodoro, DeskTime, and longer focus sessions
- can be hooked up with `todo` by piping a printed task to `palmtree`

```sh
todo print 0 --completion | palmtree start
```

### [spaghetti](spaghetti/README.md)
because your (or someone else's) code is messy and you need to unravel it + pasta tastes pretty good

- tree mapper and dependency graph visualizer for codebases
- maps imports in languages including C/C++, Python, JavaScript/TypeScript, Lua/Luau, Rust, and Go
- flags import cycles, files with no detected incoming imports, oversized files, and low doc-comment ratios

### [butternut](butternut/README.md)
Trader Joe's Butternut Squash Mac & Cheeseeeeeee, also this *squashes* the friction of seeing contribution graphs

- uses your signed-in `gh` CLI to fetch GitHub contribution graphs
- uses `git` for local repository graphs, with an optional author filter
- pretty ANSI colors that don't conflict with terminal dark/light themes

### [bake-mcp](bake-mcp/README.md)

- optional MCP server that connects compatible coding agents to the four CLI tools
- run `bake-mcp --detect` to see which tools it can find
- see the [MCP quick start](bake-mcp/README.md#quick-start-with-downloaded-binaries) or [connect your client](bake-mcp/README.md#connect-your-client) after a Cargo install

## introduce yourself to the tools (tutorial)

Start with `todo` and `bake-mcp` and add the other tools whenever you want.

Once you've installed `todo`, run this from the repo root to read the intro
tasks in the bundled list.

```sh
todo list --path ./my_todo.json --tag intro --number --files
```

## contributing

please open issues or PRs - small improvements, new features, or bug fixes are definitely welcome

```sh
cargo build --workspace --locked
cargo test --workspace --locked
```

See the [release runbook](RELEASING.md) and [MIT license](LICENSE).
