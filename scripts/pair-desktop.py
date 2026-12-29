"""Desktop pairing companion. See docs/clipboard-sync.md for setup."""
import argparse
import ctypes as c
import json
import queue
import socket
import sys
import threading
import time
import tkinter as tk
from pathlib import Path
from tkinter import messagebox, ttk
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

import qrcode


def native_store():
    if sys.platform == "darwin":
        from keyring.backends.macOS import Keyring
    elif sys.platform == "win32":
        from keyring.backends.Windows import WinVaultKeyring as Keyring
    else:
        raise ValueError("需要 macOS 或 Windows 凭据存储")
    return Keyring()


def now():
    return time.time_ns() // 1_000_000


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def execute(request):
    body = request.get("body")
    req = Request(request["url"], data=body.encode() if body else None,
                  headers=dict(request["headers"]), method=request["method"])
    with build_opener(NoRedirect()).open(req, timeout=10) as response:
        return response.status, response.read(1024 * 1024).decode()


class Core:
    def __init__(self, library, state):
        self.lib = c.CDLL(str(library))
        self.lib.rimeflow_client_new.argtypes = [c.c_char_p]
        self.lib.rimeflow_client_new.restype = c.c_void_p
        self.handle = self.lib.rimeflow_client_new(state.encode())
        if not self.handle:
            raise ValueError("无法载入设备身份")
        self.lib.rimeflow_core_free_string.argtypes = [c.c_void_p]
        self.lib.rimeflow_client_free.argtypes = [c.c_void_p]

    def call(self, method, *args):
        func = getattr(self.lib, "rimeflow_client_" + method)
        func.restype = c.c_void_p
        types = {str: c.c_char_p, c.c_int64: c.c_int64, c.c_uint16: c.c_uint16}
        func.argtypes = [c.c_void_p] + [types[type(arg)] for arg in args]
        ptr = func(self.handle, *(arg.encode() if isinstance(arg, str) else arg for arg in args))
        if not ptr:
            raise RuntimeError("同步核心无响应")
        try:
            result = json.loads(c.string_at(ptr))
        finally:
            self.lib.rimeflow_core_free_string(ptr)
        if not result["ok"]:
            error_code = result.get("error", "")
            if error_code == "owner_only":
                raise ValueError("只有创建设备组的群主设备可以添加新设备")
            raise ValueError("同步核心拒绝了请求")
        return result


def pair(server, name, library, allow_insecure_http, events, decisions, stopped):
    core = None
    try:
        origin = urlsplit(server)
        allowed_scheme = origin.scheme == "https" or (allow_insecure_http and origin.scheme == "http")
        if (not allowed_scheme or not origin.hostname or origin.username is not None
                or origin.password is not None or origin.path or origin.query or origin.fragment):
            raise ValueError("请输入 HTTPS 服务器地址")
        store = native_store()
        service = "RimeFlow Desktop Pairing"
        state = store.get_password(service, server)
        core = Core(library, state or "")
        if not state:
            prepared = core.call("prepare_register", server, name, "macos" if sys.platform == "darwin" else "windows")
            status, body = execute(prepared["request"])
            core.call("apply_register", json.dumps(prepared["identity"]), c.c_uint16(status), body)
            store.set_password(service, server, json.dumps(core.call("export_state")["state"]))
        prepared = core.call("prepare_create_invite", c.c_int64(now()), c.c_int64(0))
        execute(prepared["request"])
        invite = prepared["invite"]
        invite_id = invite["invite_id"]
        fields = {key: invite[key] for key in ("invite_id", "invite_secret", "invite_payload")}
        fields["server_url"] = server
        qr = qrcode.QRCode(error_correction=qrcode.constants.ERROR_CORRECT_M, border=4)
        qr.add_data("rimeflow://pair?" + urlencode(fields, quote_via=quote))
        events.put(("qr", qr.get_matrix()))
        declined = set()
        while not stopped.is_set() and now() < invite["expires_at_unix_ms"]:
            prepared = core.call("prepare_list_pairing_requests", invite_id)
            status, body = execute(prepared["request"])
            rows = core.call("parse_pairing_requests", c.c_uint16(status), body)["requests"]
            for row in rows:
                if row["request_id"] in declined or row["expires_at"] <= now():
                    continue
                join = json.loads(row["join_payload"])
                events.put(("review", (join["joiner_display_name"], join["joiner_ed25519_public_key"])))
                accepted = decisions.get()
                if stopped.is_set():
                    return
                if not accepted or min(row["expires_at"], invite["expires_at_unix_ms"]) <= now():
                    declined.add(row["request_id"])
                    continue
                prepared = core.call("prepare_confirm_request", invite_id, row["request_id"],
                                     row["join_payload"], c.c_int64(now()))
                execute(prepared["request"])
                store.set_password(service, server, json.dumps(core.call("export_state")["state"]))
                events.put(("done", "已允许设备加入"))
                return
            stopped.wait(1.5)
        events.put(("done", "邀请已过期，请重新添加设备"))
    except Exception as error:
        # HTTP errors may include invitation credentials in URLs.
        events.put(("done", "配对失败，请检查服务器、网络和系统凭据存储（" + type(error).__name__ + "）"))
    finally:
        if core:
            core.lib.rimeflow_client_free(core.handle)


def main():
    parser = argparse.ArgumentParser()
    default_lib = "librimeflow_sync_core.dylib" if sys.platform == "darwin" else "rimeflow_sync_core.dll"
    parser.add_argument("--library", type=Path, default=Path(__file__).resolve().parents[1] / "packages/target/release" / default_lib)
    parser.add_argument("--server", default="")
    parser.add_argument("--allow-insecure-http", action="store_true")
    args = parser.parse_args()
    window = tk.Tk()
    window.title("RimeFlow · 添加设备")
    frame = ttk.Frame(window, padding=18)
    frame.pack()
    ttk.Label(frame, text="同步服务器（HTTPS）").pack(anchor="w")
    server = ttk.Entry(frame, width=48)
    server.insert(0, args.server)
    server.pack(fill="x")
    status = ttk.Label(frame, text="")
    canvas = tk.Canvas(frame, highlightthickness=0, width=1, height=1)
    events, decisions, stopped = queue.Queue(), queue.Queue(), threading.Event()

    def start():
        add.state(["disabled"])
        status.configure(text="正在创建一次性邀请…")
        threading.Thread(target=pair, args=(server.get().strip().rstrip("/"), socket.gethostname(),
                         args.library.resolve(), args.allow_insecure_http, events, decisions, stopped), daemon=True).start()

    def tick():
        try:
            kind, value = events.get_nowait()
            if kind == "qr":
                size = len(value)
                scale = max(2, min(6, (window.winfo_screenheight() - 230) // size))
                image = tk.PhotoImage(width=size, height=size)
                image.put(" ".join("{" + " ".join("black" if bit else "white" for bit in row) + "}" for row in value))
                canvas.image = image.zoom(scale)
                canvas.configure(width=size * scale, height=size * scale)
                canvas.create_image(0, 0, anchor="nw", image=canvas.image)
                status.configure(text="请用手机的「扫码添加电脑」扫描，有效期 10 分钟")
            elif kind == "review":
                name, key = value
                decisions.put(messagebox.askyesno("允许设备加入？",
                    f"设备名称：{name[:80]}\n\n请核对手机上显示的完整公钥：\n{key}\n\n两端一致才允许。", default="no"))
            else:
                canvas.delete("all")
                canvas.image = None
                canvas.configure(width=1, height=1)
                status.configure(text=value)
                add.state(["!disabled"])
        except queue.Empty:
            pass
        window.after(120, tick)

    def close():
        stopped.set()
        decisions.put(False)
        window.destroy()

    add = ttk.Button(frame, text="添加设备", command=start)
    add.pack(pady=8)
    status.pack()
    canvas.pack(pady=6)
    window.protocol("WM_DELETE_WINDOW", close)
    tick()
    window.mainloop()


if __name__ == "__main__":
    main()
