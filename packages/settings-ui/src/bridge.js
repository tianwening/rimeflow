import { createMockBridge } from "./mock.js";

function parseMessage(data) {
  if (typeof data === "string") {
    try {
      return JSON.parse(data);
    } catch {
      return null;
    }
  }
  return data && typeof data === "object" ? data : null;
}

function createNativeBridge() {
  const webkitHandler = globalThis.webkit?.messageHandlers?.rimeflow;
  const webview = globalThis.chrome?.webview;
  const isMacOS = Boolean(webkitHandler && typeof webkitHandler.postMessage === "function");
  const isWindows = Boolean(webview && typeof webview.postMessage === "function");
  if (!isMacOS && !isWindows) {
    return null;
  }

  const pending = new Map();
  const listeners = new Set();
  let nextId = 1;

  function dispatch(rawMessage) {
    const message = parseMessage(rawMessage);
    if (!message) {
      return;
    }
    if (typeof message.event === "string") {
      for (const listener of [...listeners]) {
        try {
          listener(message);
        } catch (error) {
          console.error("RimeFlow settings event listener failed", error);
        }
      }
      return;
    }
    const id = Number(message.id);
    const entry = pending.get(id);
    if (!entry) {
      return;
    }
    pending.delete(id);
    clearTimeout(entry.timer);
    if (message.ok === false) {
      entry.reject(new Error(String(message.error || "操作失败")));
    } else {
      entry.resolve(message.result ?? null);
    }
  }

  globalThis.RimeFlowNative = {
    respond(id, ok, result, error) {
      dispatch({ id, ok, result, error });
    },
    refresh() {
      dispatch({ event: "refresh" });
    },
  };

  if (isWindows) {
    webview.addEventListener("message", (event) => dispatch(event.data));
  }

  return {
    isNative: true,
    platform: isMacOS ? "macos" : "windows",
    request(method, params = {}) {
      const id = nextId;
      nextId += 1;
      return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
          pending.delete(id);
          reject(new Error("设置服务响应超时，请重试。"));
        }, 300000);
        pending.set(id, { resolve, reject, timer });
        const envelope = { id, method, params };
        try {
          if (isMacOS) {
            webkitHandler.postMessage(envelope);
          } else {
            webview.postMessage(envelope);
          }
        } catch (error) {
          clearTimeout(timer);
          pending.delete(id);
          reject(error);
        }
      });
    },
    onEvent(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

export function createBridge() {
  return createNativeBridge() ?? createMockBridge();
}
