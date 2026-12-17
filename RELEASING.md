# Releasing Bake tools

Each tool has its own version in its Cargo manifest. A release tag selects a
single package, even when several tools changed in the tagged commit.

| Tag prefix | Cargo package | Manifest |
| --- | --- | --- |
| `todo-v` | `todo` | `todoCli/Cargo.toml` |
| `palmtree-v` | `palmtree` | `palmtree/Cargo.toml` |
| `spaghetti-v` | `spaghetti` | `spaghetti/Cargo.toml` |
| `butternut-v` | `butternut` | `butternut/Cargo.toml` |
| `bake-mcp-v` | `bake-mcp` | `bake-mcp/Cargo.toml` |

## Tag a merged commit

1. Check that the package version and workspace `Cargo.lock` are committed.
   Wait for the PR tests, MCP smoke test, formatting check, and packaging checks.
   The same packaging script runs on pull requests and release tags. Trial
   archives are attached to the PR workflow run.
2. Merge the release workflow and the package changes. Use the merged commit
   SHA and confirm the version in the manifest at that SHA.
3. Create an annotated tag and push that tag by itself. In Git Bash or another
   POSIX shell, the Palmtree pilot looks like this. Replace `MERGED_SHA` with the
   actual commit SHA.

   ```sh
   git fetch origin main
   git show MERGED_SHA:palmtree/Cargo.toml
   git tag -a palmtree-v0.3.0 MERGED_SHA -m "Palmtree 0.3.0"
   git push origin refs/tags/palmtree-v0.3.0
   ```

   To validate locally, run `python .github/scripts/release.py resolve-tag palmtree-v0.3.0`
   from a checkout of the merged commit. The workflow validates before it builds.
4. Confirm the run published exactly one Palmtree release and the expected
   platform archives. A failed build or package check leaves publication
   pending. Rerun failed jobs for a transient failure. If the tagged source
   needs a fix, merge the fix with a new package version and tag that commit.

Run [the download check](#install-and-check-a-download) for Palmtree before
pushing any other package tags. To release more than one tool, repeat the tag
and push steps for each package. Several tags may point to the same commit.
Push each exact tag individually. GitHub omits tag events when a single push
contains more than three tags. [GitHub tag push events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#push)

## Install and check a download

Use the package's published [GitHub Release](https://github.com/NeonD00m/bake/releases).
Choose the archive whose OS and CPU match the machine. The files named
`Source code` are for building from source.

| Machine | Archive suffix |
| --- | --- |
| Windows x64 | `-windows-x64.zip` |
| Linux x64 | `-linux-x64.tar.gz` |
| Apple silicon Mac | `-macos-arm64.tar.gz` |

Begin in a clean directory on a machine without Rust. Download the archive,
extract it, and confirm it contains the executable and MIT license. Place the
executable in a user-owned directory on `PATH`.

- **Windows.** Extract the ZIP in File Explorer. Move the `.exe` to a directory
  such as `%LOCALAPPDATA%\Programs\Bake\bin`. Add that directory to the user
  `Path` in **Edit environment variables for your account** and open a new
  PowerShell window. Run `(Get-Command palmtree).Source` and
  `palmtree --version` for the pilot.
- **Linux and macOS.** Extract the archive with `tar -xzf`, then move the
  executable to `~/.local/bin`. Add `export PATH="$HOME/.local/bin:$PATH"` to
  the startup file for your shell if needed and open a new terminal. Run
  `command -v palmtree` and `palmtree --version` for the pilot.

Confirm the command resolves to the extracted binary and reports the tag's
version. Repeat on every platform with an asset. Add the verified release link
to the root install guide when the download passes. For later tools, use the
same check with their executable names and tag versions.
