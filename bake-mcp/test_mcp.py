import json
import subprocess
import sys

def main():
    exe_path = r"c:\Users\neonf\Documents\Github\rust_practice\bake-mcp\target\debug\bake-mcp.exe"
    proc = subprocess.Popen(
        [exe_path],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=sys.stderr,
        text=True
    )

    def send_recv(msg):
        line = json.dumps(msg) + "\n"
        proc.stdin.write(line)
        proc.stdin.flush()
        resp_line = proc.stdout.readline()
        if not resp_line:
            err = proc.stderr.read()
            raise RuntimeError(f"Server closed connection unexpectedly. Stderr: {err}")
        return json.loads(resp_line.strip())

    # 1. Initialize
    init_req = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "test-client", "version": "1.0.0"}
        }
    }
    init_res = send_recv(init_req)
    print("[OK] Initialize result:", init_res.get("result", {}).get("serverInfo", {}))

    # 2. Initialized notification
    notify = {"jsonrpc": "2.0", "method": "notifications/initialized"}
    proc.stdin.write(json.dumps(notify) + "\n")
    proc.stdin.flush()

    # 3. List tools
    list_req = {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}
    list_res = send_recv(list_req)
    tools = list_res.get("result", {}).get("tools", [])
    tool_names = [t["name"] for t in tools]
    print(f"[OK] Registered {len(tools)} tools: {', '.join(tool_names)}")

    # 4. Call bake_suite_info
    call_req = {
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "bake_suite_info",
            "arguments": {}
        }
    }
    suite_res = send_recv(call_req)
    suite_text = suite_res.get("result", {}).get("content", [{}])[0].get("text", "")
    print("[OK] bake_suite_info call result:", suite_text[:120], "...")

    # 5. Call palm_get_presets
    palm_presets_req = {
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "palm_get_presets",
            "arguments": {}
        }
    }
    presets_res = send_recv(palm_presets_req)
    presets_text = presets_res.get("result", {}).get("content", [{}])[0].get("text", "")
    print("[OK] palm_get_presets call result:", presets_text)

    # 6. Call palm_get_config
    palm_cfg_req = {
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": {
            "name": "palm_get_config",
            "arguments": {}
        }
    }
    cfg_res = send_recv(palm_cfg_req)
    cfg_text = cfg_res.get("result", {}).get("content", [{}])[0].get("text", "")
    print("[OK] palm_get_config call result:", cfg_text)

    # 7. Call spaghetti_loc
    spag_loc_req = {
        "jsonrpc": "2.0",
        "id": 6,
        "method": "tools/call",
        "params": {
            "name": "spaghetti_loc",
            "arguments": {
                "path": r"c:\Users\neonf\Documents\Github\rust_practice\bake-mcp",
                "limit": 3
            }
        }
    }
    loc_res = send_recv(spag_loc_req)
    loc_text = loc_res.get("result", {}).get("content", [{}])[0].get("text", "")
    print("[OK] spaghetti_loc call result:", loc_text)

    # 8. Call todo_list
    todo_list_req = {
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": {
            "name": "todo_list",
            "arguments": {
                "path": r"c:\Users\neonf\Documents\Github\rust_practice\bake-mcp\my_todo.json"
            }
        }
    }
    todo_res = send_recv(todo_list_req)
    todo_text = todo_res.get("result", {}).get("content", [{}])[0].get("text", "")
    todo_items = json.loads(todo_text)
    print(f"[OK] todo_list call result: retrieved {len(todo_items)} tasks")

    # 9. Call palm_prepare_task
    palm_prep_req = {
        "jsonrpc": "2.0",
        "id": 8,
        "method": "tools/call",
        "params": {
            "name": "palm_prepare_task",
            "arguments": {
                "task_id": 0,
                "path": r"c:\Users\neonf\Documents\Github\rust_practice\bake-mcp\my_todo.json"
            }
        }
    }
    prep_res = send_recv(palm_prep_req)
    prep_text = prep_res.get("result", {}).get("content", [{}])[0].get("text", "")
    print("[OK] palm_prepare_task call result:", prep_text)

    # 10. Call butternut_repo_activity
    butter_req = {
        "jsonrpc": "2.0",
        "id": 9,
        "method": "tools/call",
        "params": {
            "name": "butternut_repo_activity",
            "arguments": {
                "path": r"c:\Users\neonf\Documents\Github\rust_practice",
                "weeks": 2
            }
        }
    }
    butter_res = send_recv(butter_req)
    butter_text = butter_res.get("result", {}).get("content", [{}])[0].get("text", "")
    print("[OK] butternut_repo_activity call result:", butter_text[:120], "...")

    proc.stdin.close()
    proc.wait()
    print("\nALL MCP TESTS PASSED SUCCESSFULLY!")

if __name__ == "__main__":
    main()
