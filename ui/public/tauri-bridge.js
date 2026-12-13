/*
 * Tauri compatibility bridge for the Fonix desktop UI.
 *
 * The renderer was written for Electron and expects `window.electronAPI`.
 * This shim loads before the app bundle and routes `invoke(channel, ...args)`
 * to the Rust command `ipc_invoke`, which implements the subset of channels
 * the Rust port supports and returns safe defaults for the rest.
 *
 * When opened in a plain browser (vite dev without Tauri), a small mock keeps
 * the UI usable for layout work.
 */
(function () {
  if (window.electronAPI) return;

  const tauri = window.__TAURI__;
  const invokeRaw =
    tauri && tauri.core && typeof tauri.core.invoke === "function"
      ? tauri.core.invoke.bind(tauri.core)
      : null;
  const isTauri = Boolean(invokeRaw);

  const listeners = new Map();
  const eventRegistered = new Set();

  const ARRAY_CHANNELS = new Set([
    "load-chats",
    "load-history",
    "load-tasks",
    "load-notes",
    "load-contacts",
    "load-memories",
    "load-imported-folders",
    "get-custom-models",
    "get-openrouter-models",
    "desktop-list-windows",
    "get-processes",
    "routines:list",
    "mcp-list",
    "subagents:list",
    "subagents:result",
    "memory:list",
    "memory:intentions",
    "memory:sessions",
    "skills-get-all",
    "visual-memory:photos",
    "visual-memory:status",
    "presence:snapshot",
    "world-feed:get",
  ]);

  const OBJECT_CHANNELS = new Set([
    "load-user-profile",
    "load-dashboard-settings",
    "load-history-settings",
    "get-sub-agent-config",
    "get-detailed-system-info",
    "get-info-panel-data",
    "get-voice-assistant-mode",
    "get-voice-provider",
    "get-quiet-hours",
    "routines:get-quiet-hours",
    "startup:get-state",
    "startup:get-launch",
    "get-auto-update-enabled",
    "get-wake-word-enabled",
    "get-prefer-direct-gemini",
    "get-stored-user",
    "auth-get-stored",
    "auth-get-profile",
    "license-status",
    "access-check",
    "access-get-envelope",
    "weather:get",
    "neon:status",
    "gesture:get-state",
    "ptt:get-state",
    "facelock:status",
  ]);

  function fallback(channel, args) {
    if (ARRAY_CHANNELS.has(channel)) return [];
    if (OBJECT_CHANNELS.has(channel)) return {};
    if (channel.startsWith("save-") || channel.startsWith("set-")) return true;
    if (channel.startsWith("load-")) return null;
    if (channel.startsWith("open-") || channel.startsWith("close-")) return true;
    if (channel === "minimize-window" || channel === "window-control") return { success: true };
    if (channel === "check-for-updates") return { status: "none", available: false };
    if (channel === "get-app-version") return "0.1.0";
    if (channel === "get-notes-path" || channel === "get-documents-path") return "";
    void args;
    return null;
  }

  async function invoke(channel, ...args) {
    if (typeof channel !== "string") throw new Error("IPC channel must be a string");

    try {
      if (channel === "clipboard-read") {
        return await navigator.clipboard.readText();
      }
      if (channel === "clipboard-write") {
        const payload = args[0];
        const text =
          typeof payload === "string"
            ? payload
            : payload && typeof payload.text === "string"
              ? payload.text
              : "";
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch (err) {
      console.warn("[Fonix bridge] clipboard unavailable", err);
      return channel === "clipboard-read" ? "" : false;
    }

    if (!isTauri) return fallback(channel, args);

    try {
      return await invokeRaw("ipc_invoke", { channel, args });
    } catch (err) {
      console.warn("[Fonix bridge] IPC failed:", channel, err);
      return fallback(channel, args);
    }
  }

  function send(channel, ...args) {
    invoke(channel, ...args).catch(() => {});
  }

  function on(channel, callback) {
    if (typeof channel !== "string" || typeof callback !== "function") {
      return function () {};
    }

    const set = listeners.get(channel) || new Set();
    set.add(callback);
    listeners.set(channel, set);

    if (isTauri && tauri.event && typeof tauri.event.listen === "function" && !eventRegistered.has(channel)) {
      eventRegistered.add(channel);
      tauri.event
        .listen("jarvis://" + channel, function (event) {
          const payload = event.payload;
          const values = Array.isArray(payload) ? payload : [payload];
          const current = listeners.get(channel);
          if (!current) return;
          current.forEach(function (fn) {
            try {
              fn.apply(null, values);
            } catch (err) {
              console.error("[Fonix bridge] listener error", channel, err);
            }
          });
        })
        .catch(function () {});
    }

    return function () {
      const current = listeners.get(channel);
      if (current) current.delete(callback);
    };
  }

  let zoomFactor = 1;

  window.electronAPI = {
    launch: { quiet: false },
    invoke: invoke,
    send: send,
    on: on,
    setZoomFactor: function (factor) {
      const value = Number(factor);
      if (!Number.isFinite(value) || value <= 0) return;
      zoomFactor = value;
      document.documentElement.style.zoom = String(value);
    },
    getZoomFactor: function () {
      return zoomFactor;
    },
    onUpdateStatus: function (callback) {
      return on("update-status", callback);
    },
    onUpdateLog: function (callback) {
      return on("update-log", callback);
    },
    installUpdate: function () {
      return invoke("install-update");
    },
    checkForUpdates: function () {
      return invoke("check-for-updates");
    },
  };

  // Some bundled libraries expect a process object to exist.
  if (!window.process) {
    window.process = {
      env: {},
      platform: "win32",
      versions: {},
      argv: [],
      nextTick: function (fn) {
        setTimeout(fn, 0);
      },
    };
  }

  console.info(
    "[Fonix bridge] electronAPI ready in " + (isTauri ? "Tauri" : "browser mock") + " mode"
  );
})();
