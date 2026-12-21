import argparse
import json
import os
import shutil
import subprocess
import tempfile
from contextlib import contextmanager
from pathlib import Path
from queue import Empty, Queue
from threading import Thread

COMPANIONS = ("todo", "spaghetti", "butternut", "palmtree")
STARTUP_TIMEOUT = 10
REQUEST_TIMEOUT = 20
SHUTDOWN_TIMEOUT = 5
EXE_SUFFIX = ".exe" if os.name == "nt" else ""


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def binary(name):
    return f"{name}{EXE_SUFFIX}"


def override(name):
    return f"BAKE_{name.upper()}_BIN"


class McpClient:
    def __init__(self, process):
        self.process = process
        self.request_id = 0
        self.outgoing = Queue()
        self.incoming = Queue()
        self.timed_out = False
        self.reader = Thread(target=self.handle_messages, daemon=True)
        self.reader.start()

    def handle_messages(self):
        try:
            while (message := self.outgoing.get()) is not None:
                self.process.stdin.write(json.dumps(message) + "\n")
                self.process.stdin.flush()
                if "id" not in message:
                    self.incoming.put(None)
                    continue
                for line in self.process.stdout:
                    response = json.loads(line)
                    if "id" in response:
                        self.incoming.put(response)
                        break
                else:
                    raise RuntimeError("Server closed its stdout before replying")
        except Exception as error:
            self.incoming.put(error)

    def exchange(self, message, timeout):
        self.outgoing.put(message)
        try:
            reply = self.incoming.get(timeout=timeout)
        except Empty as error:
            self.timed_out = True
            raise RuntimeError(
                f"{message['method']}: no reply within {timeout}s"
            ) from error
        if isinstance(reply, Exception):
            raise RuntimeError(f"{message['method']}: {reply}") from reply
        return reply

    def request(self, method, params, timeout=REQUEST_TIMEOUT):
        self.request_id += 1
        response = self.exchange(
            {
                "jsonrpc": "2.0",
                "id": self.request_id,
                "method": method,
                "params": params,
            },
            timeout,
        )
        require(
            response["id"] == self.request_id,
            f"{method}: unexpected response: {response}",
        )
        if "error" in response:
            return {"error": response["error"]}
        return response["result"]

    def initialize(self, version):
        response = self.request(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "bake-smoke-test", "version": "1.0.0"},
            },
            STARTUP_TIMEOUT,
        )
        identity = response["serverInfo"]
        require(
            identity["name"] == "bake-mcp", f"Unexpected MCP server name: {identity}"
        )
        require(
            identity["version"] == version, f"Unexpected MCP server version: {identity}"
        )
        self.exchange(
            {"jsonrpc": "2.0", "method": "notifications/initialized"}, STARTUP_TIMEOUT
        )

    def call(self, name, arguments=None, expected_error=None):
        reply = self.request("tools/call", {"name": name, "arguments": arguments or {}})
        if expected_error is not None:
            require(
                "error" in reply or reply.get("isError"),
                f"{name}: expected a tool error",
            )
            require(
                expected_error in json.dumps(reply),
                f"{name}: unexpected error: {reply}",
            )
            return
        require(
            "error" not in reply and not reply.get("isError"), f"{name} failed: {reply}"
        )
        return json.loads(reply["content"][0]["text"])

    def stop(self):
        self.outgoing.put(None)
        if self.timed_out and self.process.poll() is None:
            self.process.kill()
            self.process.wait(timeout=SHUTDOWN_TIMEOUT)
        self.reader.join(timeout=SHUTDOWN_TIMEOUT)
        if self.reader.is_alive():
            raise RuntimeError("Server I/O worker failed to stop")
        try:
            self.process.communicate(timeout=SHUTDOWN_TIMEOUT)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.communicate(timeout=SHUTDOWN_TIMEOUT)
            raise RuntimeError(f"Server did not shut down within {SHUTDOWN_TIMEOUT}s")


@contextmanager
def server_session(server, cwd, env, version):
    with tempfile.TemporaryFile() as stderr:
        process = subprocess.Popen(
            [server],
            cwd=cwd,
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=stderr,
            text=True,
            encoding="utf-8",
        )
        client = McpClient(process)
        try:
            try:
                client.initialize(version)
                yield client
            finally:
                client.stop()
            require(
                process.returncode == 0,
                f"Server exited with status {process.returncode}",
            )
        except Exception as error:
            stderr.seek(max(0, stderr.seek(0, os.SEEK_END) - 4096))
            raise RuntimeError(
                f"{error}\nServer stderr:\n{stderr.read().decode('utf-8', errors='replace')}"
            ) from error


def cli(server, *args, cwd, env):
    return subprocess.run(
        [server, *args],
        cwd=cwd,
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=REQUEST_TIMEOUT,
        check=True,
    ).stdout


def verify_tools(client, repo_dir, root, companions):
    reply = client.request("tools/list", {})
    names = {tool["name"] for tool in reply["tools"]}
    require(
        {"todo_add", "todo_complete", "palm_prepare_task"} <= names,
        f"Missing tools: {names}",
    )

    suite = client.call("bake_suite_info")
    require(
        suite["installed_count"] == len(companions),
        f"Expected all four companions: {suite}",
    )
    for name, expected in companions.items():
        require(
            Path(suite["tools"][name]["path"]) == expected,
            f"Wrong {name} binary: {suite}",
        )

    sources = root / "sources"
    sources.mkdir()
    (sources / "lib.rs").write_text("pub fn sample() {}\n", encoding="utf-8")
    (sources / "sample.py").write_text("print('hello')\n", encoding="utf-8")
    loc = client.call("spaghetti_loc", {"path": str(sources), "flat": False})
    groups = {group["language"]: group for group in loc.get("groups", [])}
    require(
        set(groups) == {"Python", "Rust"} and "files" not in loc,
        f"Expected grouped LOC: {loc}",
    )
    require(
        {item["rel_path"] for group in groups.values() for item in group["files"]}
        == {"lib.rs", "sample.py"},
        f"Missing LOC fixture files: {loc}",
    )
    (sources / "schema.proto").write_text('syntax = "proto3";\n', encoding="utf-8")
    tree = client.call(
        "spaghetti_tree",
        {
            "path": str(sources),
            "languages": ["rust"],
            "extensions": ["rs"],
            "include_extensions": ["proto"],
        },
    )
    require(
        {item["rel_path"] for item in tree["files"]} == {"lib.rs", "schema.proto"},
        f"Custom extension should bypass language and extension filters: {tree}",
    )

    list_path = root / "my_todo.json"
    list_path.write_text("[]\n", encoding="utf-8")
    selection = {"path": str(list_path)}
    task_text = "Préparer le café"
    added = client.call("todo_add", {**selection, "text": task_text})
    task_id = added["id"]
    require(
        added["text"] == task_text and not added["completed"],
        f"Wrong task added: {added}",
    )
    stored = json.loads(list_path.read_text(encoding="utf-8"))
    require(
        stored[task_id]["text"] == task_text and not stored[task_id]["completed"],
        "Add did not persist",
    )

    for tool, field, value, add, remove in (
        ("todo_tag_manage", "tags", "smoke", "add", "remove"),
        ("todo_file_attach", "files", str(sources / "lib.rs"), "attach", "detach"),
    ):
        arguments = {**selection, "task_id": task_id, field: [value]}
        before = list_path.read_bytes()
        client.call(
            tool, {**arguments, "action": "unsupported"}, expected_error="unknown variant"
        )
        require(list_path.read_bytes() == before, f"{tool} changed the list on error")
        added = client.call(tool, {**arguments, "action": add})
        require(len(added["tasks"][0][field]) == 1, f"{tool} did not add: {added}")
        removed = client.call(tool, {**arguments, "action": remove})
        require(not removed["tasks"][0][field], f"{tool} did not remove: {removed}")

    client.call(
        "palm_prepare_task",
        {**selection, "personal": True, "task_id": task_id},
        expected_error="Use either path or personal",
    )
    prepared = client.call("palm_prepare_task", {**selection, "task_id": task_id})
    require(
        prepared["task_text"] == task_text and prepared["pipe_command"],
        f"Bad pipeline: {prepared}",
    )
    completed = client.call("todo_complete", {**selection, "task_ids": [task_id]})
    require(
        completed["count"] == 1 and completed["tasks"][0]["id"] == task_id,
        f"Wrong task completed: {completed}",
    )
    stored = json.loads(list_path.read_text(encoding="utf-8"))
    require(
        stored[task_id]["text"] == task_text and stored[task_id]["completed"],
        "Complete did not persist",
    )

    client.call("palm_get_presets")
    client.call("palm_get_config")
    client.call("butternut_repo_activity", {"path": str(repo_dir), "weeks": 2})


def verify_lookup(server, root, env, version, todo):
    server_dir = root / "server only"
    server_dir.mkdir()
    isolated_server = Path(shutil.copy2(server, server_dir / server.name))
    project = root / "project"
    project.mkdir()
    path_dir = root / "PATH tools"
    path_dir.mkdir()
    # Both forms of a development candidate must be ignored without the opt-in.
    local_todo = Path(shutil.copy2(todo, project / todo.name))
    workspace_dir = project / "target" / "debug"
    workspace_dir.mkdir(parents=True)
    workspace_todo = Path(shutil.copy2(todo, workspace_dir / todo.name))
    list_path = project / "my_todo.json"
    list_path.write_text("[]\n", encoding="utf-8")
    selection = {"path": str(list_path)}
    empty_env = {**env, "PATH": os.pathsep.join((str(path_dir), "", "target/debug"))}

    with server_session(isolated_server, project, empty_env, version) as client:
        suite = client.call("bake_suite_info")
        require(
            suite["installed_count"] == 0,
            f"Unexpected companion in server-only case: {suite}",
        )
        client.call("todo_list", selection, expected_error="BAKE_TODO_BIN")
        report = cli(isolated_server, "--detect", cwd=project, env=empty_env)
        require(
            "Installed tools: 0 / 4" in report, f"CLI detected a local tool:\n{report}"
        )

    def check_todo(expected, cwd, case_env):
        report = cli(isolated_server, "--detect", cwd=cwd, env=case_env)
        paths = [
            line.split(" path: ", 1)[1]
            for line in report.splitlines()
            if " path: " in line
        ]
        require(
            [Path(path) for path in paths] == [expected],
            f"Wrong CLI resolution:\n{report}",
        )
        with server_session(isolated_server, cwd, case_env, version) as client:
            suite = client.call("bake_suite_info")
            require(
                Path(suite["tools"]["todo"]["path"]) == expected,
                f"Wrong MCP resolution: {suite}",
            )
            require(
                client.call("todo_list", selection) == [],
                "Selected Todo could not list the fixture",
            )

    dev_env = {**empty_env, "BAKE_DEV_LOOKUP": "1"}
    check_todo(local_todo, project, dev_env)
    check_todo(workspace_todo, workspace_dir.parent, dev_env)
    path_todo = Path(shutil.copy2(todo, path_dir / todo.name))
    check_todo(path_todo, project, dev_env)
    sibling = Path(shutil.copy2(todo, server_dir / todo.name))
    check_todo(sibling, project, dev_env)
    check_todo(todo, project, {**dev_env, override("todo"): str(todo)})

    invalid_env = {**dev_env, override("todo"): str(project / "missing")}
    report = cli(isolated_server, "--detect", cwd=project, env=invalid_env)
    require(
        "BAKE_TODO_BIN must point to" in report,
        f"CLI ignored invalid override:\n{report}",
    )
    with server_session(isolated_server, project, invalid_env, version) as client:
        suite = client.call("bake_suite_info")
        status = suite["tools"]["todo"]
        require(
            not status["installed"] and "BAKE_TODO_BIN" in status["lookup_error"],
            f"Invalid override was ignored: {suite}",
        )
        client.call(
            "todo_list", selection, expected_error="BAKE_TODO_BIN must point to"
        )


def smoke_test(server, repo_dir, root, companions):
    clean_env = os.environ.copy()
    clean_env.pop("BAKE_DEV_LOOKUP", None)
    for name in COMPANIONS:
        clean_env.pop(override(name), None)

    version_line = cli(server, "--version", cwd=root, env=clean_env).strip().split()
    require(
        len(version_line) == 2 and version_line[0] == "bake-mcp",
        f"Unexpected CLI version: {version_line}",
    )
    version = version_line[1]
    pinned_env = {
        **clean_env,
        **{override(name): str(path) for name, path in companions.items()},
    }
    with server_session(server, root, pinned_env, version) as client:
        verify_tools(client, repo_dir, root, companions)
    print("Full-suite MCP results and persisted Todo mutations verified.")

    verify_lookup(server, root, clean_env, version, companions["todo"])
    print(
        "Server-only startup, missing-tool error, and companion lookup order verified."
    )


def main():
    repo_dir = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(
        description="Smoke-test the selected Bake MCP and companion binaries"
    )
    parser.add_argument(
        "--bin-dir",
        type=Path,
        default=repo_dir / "target" / "debug",
        help="default directory for the server and all four companions",
    )
    parser.add_argument(
        "--server", type=Path, help="override the server executable path"
    )
    for name in COMPANIONS:
        parser.add_argument(
            f"--{name}-bin", type=Path, help=f"override the {name} executable path"
        )

    args = parser.parse_args()
    server = (args.server or args.bin_dir / binary("bake-mcp")).resolve()
    companions = {
        name: (getattr(args, f"{name}_bin") or args.bin_dir / binary(name)).resolve()
        for name in COMPANIONS
    }
    for path in (server, *companions.values()):
        if not path.is_file():
            parser.error(
                f"executable not found: {path}. Build the workspace or select the executable explicitly."
            )

    with tempfile.TemporaryDirectory(prefix="bake mcp smoke ") as directory:
        smoke_test(server, repo_dir, Path(directory).resolve(), companions)


if __name__ == "__main__":
    main()
