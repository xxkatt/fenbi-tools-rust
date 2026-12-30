(() => {
  const host = window.openidea;
  let nextRpcId = 1;
  let uiQueue = Promise.resolve();
  let cachedState = {};
  let saveStateTimer = null;
  let lastSignedIn = null;
  let toastTimer = null;
  let cookieSaving = false;
  let checkingStatus = false;

  const pendingRpc = new Map();
  const shortcuts = new Map();
  const imageCache = new Map();
  const imageInflight = new Map();

  const ERROR_MESSAGE_RE =
    /失败|错误|权限|过期|检查|不能为空|非法|超时|不支持|未保存|拒绝|异常|钥匙串|Cookie/;

  function getEl(id) {
    return document.getElementById(id);
  }

  function hideToast() {
    const toast = getEl("fenbi-toast");
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    if (toast) {
      toast.hidden = true;
      toast.textContent = "";
    }
  }

  function showToast(text, tone = "info", durationMs = 4500) {
    if (!text) return;
    const toast = getEl("fenbi-toast");
    if (!toast) return;
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    toast.setAttribute("data-tone", tone);
    toast.textContent = text;
    toast.hidden = false;
    if (durationMs > 0) {
      toastTimer = setTimeout(hideToast, durationMs);
    }
  }

  function updateAccountBar(signedIn) {
    lastSignedIn = Boolean(signedIn);
    const dot = getEl("fenbi-status-dot");
    const accountBtn = getEl("fenbi-btn-account");
    const banner = getEl("fenbi-unsigned-banner");
    const clearBtn = getEl("fenbi-cookie-clear");
    if (dot) dot.setAttribute("data-signed-in", lastSignedIn ? "true" : "false");
    if (accountBtn) {
      accountBtn.title = lastSignedIn
        ? "已配置 Cookie（点击更新或清除）"
        : "未配置 Cookie（点击设置）";
    }
    if (banner) banner.hidden = lastSignedIn;
    if (clearBtn) clearBtn.hidden = !lastSignedIn;
  }

  function setModalFeedback(text, tone = "error") {
    const box = getEl("fenbi-cookie-feedback");
    if (!box) return;
    if (!text) {
      box.hidden = true;
      box.textContent = "";
      box.removeAttribute("data-tone");
      return;
    }
    box.setAttribute("data-tone", tone);
    box.textContent = text;
    box.hidden = false;
  }

  function updateCookieInputMeta() {
    const input = getEl("fenbi-cookie-input");
    const countEl = getEl("fenbi-cookie-count");
    const hintEl = getEl("fenbi-cookie-hint-status");
    if (!input) return;
    const cleaned = input.value.replace(/[\r\n]/g, "").trim();
    if (countEl) countEl.textContent = `${cleaned.length} 字符`;
    if (!hintEl) return;
    if (!cleaned) {
      hintEl.textContent = lastSignedIn
        ? "当前已配置 Cookie，粘贴新值将覆盖原配置"
        : "Cmd/Ctrl + Enter 快速保存";
      return;
    }
    const hasSess = /(?:^|[;\s])sess=/.test(cleaned);
    const hasUser = /(?:^|[;\s])userid=/.test(cleaned);
    if (hasSess && hasUser) {
      hintEl.textContent = "已识别 sess 与 userid 字段";
    } else if (hasSess) {
      hintEl.textContent = "已识别 sess 字段";
    } else {
      hintEl.textContent = "提示：未检测到 sess= 字段，请确认已复制完整 Cookie";
    }
  }

  function setModalBusy(busy) {
    cookieSaving = busy;
    const saveBtn = getEl("fenbi-cookie-save");
    const clearBtn = getEl("fenbi-cookie-clear");
    const cancelBtn = getEl("fenbi-cookie-cancel");
    const closeBtn = getEl("fenbi-cookie-close");
    const input = getEl("fenbi-cookie-input");
    if (saveBtn) {
      saveBtn.disabled = busy;
      saveBtn.textContent = busy ? "保存中…" : "保存并加载";
    }
    if (clearBtn) clearBtn.disabled = busy;
    if (cancelBtn) cancelBtn.disabled = busy;
    if (closeBtn) closeBtn.disabled = busy;
    if (input) input.disabled = busy;
  }

  function isCookieModalOpen() {
    const modal = getEl("fenbi-cookie-modal");
    return Boolean(modal && !modal.hidden);
  }

  function openCookieModal() {
    const modal = getEl("fenbi-cookie-modal");
    const input = getEl("fenbi-cookie-input");
    const clearBtn = getEl("fenbi-cookie-clear");
    if (!modal) return;
    setModalFeedback("");
    setModalBusy(false);
    if (clearBtn) clearBtn.hidden = !lastSignedIn;
    modal.hidden = false;
    updateCookieInputMeta();
    if (input) {
      setTimeout(() => {
        input.focus();
      }, 0);
    }
  }

  function closeCookieModal() {
    if (cookieSaving) return;
    const modal = getEl("fenbi-cookie-modal");
    const input = getEl("fenbi-cookie-input");
    if (input) input.value = "";
    setModalFeedback("");
    if (modal) modal.hidden = true;
  }

  function dispatchEventToApp(evt) {
    if (!evt || typeof evt !== "object") return;
    if (evt.command === "openCookieModal") {
      openCookieModal();
      return;
    }
    if (evt.command === "accountStatus" && evt.data) {
      updateAccountBar(Boolean(evt.data.signedIn));
    }
    if (evt.command === "uiState" && evt.data && typeof evt.data === "object") {
      cachedState = { ...cachedState, ...evt.data };
    }
    if (evt.command === "init" && evt.data && Array.isArray(evt.data.menu) && evt.data.menu.length > 0) {
      const toast = getEl("fenbi-toast");
      if (toast && !toast.hidden && toast.textContent.includes("正在加载题库")) {
        showToast("题库加载完成", "success", 2000);
      }
    }
    if (evt.command === "message" && evt.data && typeof evt.data.message === "string") {
      const msg = evt.data.message.trim();
      if (msg && ERROR_MESSAGE_RE.test(msg)) {
        showToast(msg, "error", 7500);
      }
    }
    window.postMessage(evt, "*");
  }

  function callBackend(message, timeoutMs = 65000) {
    if (!host || typeof host.postMessage !== "function") {
      return Promise.reject(new Error("OpenIDEA 视图桥接未就绪，请重新打开插件面板"));
    }
    const rpcId = nextRpcId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        pendingRpc.delete(rpcId);
        reject(new Error("请求超时，请检查网络连接或重试"));
      }, timeoutMs);
      pendingRpc.set(rpcId, {
        resolve(events) {
          clearTimeout(timer);
          resolve(events);
        },
        reject(err) {
          clearTimeout(timer);
          reject(err);
        },
      });
      try {
        host.postMessage(JSON.stringify({ ...message, rpcId }));
      } catch (err) {
        clearTimeout(timer);
        pendingRpc.delete(rpcId);
        reject(err instanceof Error ? err : new Error(String(err)));
      }
    });
  }

  async function submitCookieModal() {
    if (cookieSaving) return;
    const input = getEl("fenbi-cookie-input");
    const raw = input ? input.value : "";
    if (!raw.replace(/[\r\n]/g, "").trim()) {
      setModalFeedback("请先粘贴粉笔 Cookie", "error");
      if (input) input.focus();
      return;
    }

    setModalBusy(true);
    setModalFeedback("正在将 Cookie 保存至系统钥匙串…", "info");
    try {
      const events = await callBackend(
        { command: "saveCookie", postData: { cookie: raw } },
        20000,
      );
      let saveResult = null;
      const forward = [];
      for (const evt of events) {
        if (!evt || typeof evt !== "object") continue;
        if (evt.command === "cookieSaveResult") {
          saveResult = evt.data || {};
        } else {
          forward.push(evt);
        }
      }
      if (saveResult && saveResult.ok) {
        setModalBusy(false);
        closeCookieModal();
        showToast("Cookie 已保存，正在加载题库…", "success", 4000);
        for (const evt of forward) {
          dispatchEventToApp(evt);
        }
      } else {
        setModalBusy(false);
        setModalFeedback(
          (saveResult && saveResult.message) ||
            "保存 Cookie 失败，请检查格式或插件钥匙串权限",
          "error",
        );
      }
    } catch (err) {
      setModalBusy(false);
      setModalFeedback(
        err instanceof Error ? err.message : "保存 Cookie 失败，请重试",
        "error",
      );
    }
  }

  async function clearCookieDirectly(fromModal = false) {
    if (cookieSaving) return;
    if (fromModal) {
      setModalBusy(true);
      setModalFeedback("正在清除 Cookie…", "info");
    }
    try {
      const events = await callBackend({ command: "clearCookieDirect" }, 15000);
      let result = null;
      const forward = [];
      for (const evt of events) {
        if (!evt || typeof evt !== "object") continue;
        if (evt.command === "cookieSaveResult") {
          result = evt.data || {};
        } else {
          forward.push(evt);
        }
      }
      if (fromModal) {
        setModalBusy(false);
      }
      if (!result || result.ok) {
        if (fromModal) closeCookieModal();
        showToast((result && result.message) || "已清除保存的粉笔 Cookie", "info", 3500);
        for (const evt of forward) {
          dispatchEventToApp(evt);
        }
      } else if (fromModal) {
        setModalFeedback(result.message || "清除 Cookie 失败", "error");
      } else {
        showToast(result.message || "清除 Cookie 失败", "error", 6000);
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : "清除 Cookie 失败";
      if (fromModal) {
        setModalBusy(false);
        setModalFeedback(msg, "error");
      } else {
        showToast(msg, "error", 6000);
      }
    }
  }

  async function refreshWorkbench(autoFromFocus = false) {
    if (checkingStatus) return;
    checkingStatus = true;
    const prevSignedIn = lastSignedIn;
    try {
      const events = await callBackend({ command: "checkAccountStatus" }, 10000);
      for (const evt of events) {
        dispatchEventToApp(evt);
      }
      if (autoFromFocus) {
        if (prevSignedIn === false && lastSignedIn === true) {
          showToast("检测到已配置粉笔 Cookie，正在加载题库…", "success", 4000);
          dispatchEventToApp({
            command: "cookieUpdated",
            data: { signedIn: true },
          });
        }
        return;
      }
      if (lastSignedIn) {
        showToast("正在刷新题库…", "info", 2500);
      } else {
        showToast("当前未配置粉笔 Cookie，请点击「账号设置」粘贴", "error", 4500);
      }
      dispatchEventToApp({
        command: "cookieUpdated",
        data: { signedIn: Boolean(lastSignedIn) },
      });
    } catch (err) {
      if (!autoFromFocus) {
        showToast(
          err instanceof Error ? err.message : "刷新失败，请稍后重试",
          "error",
          5000,
        );
      }
    } finally {
      checkingStatus = false;
    }
  }

  if (host && typeof host.onMessage === "function") {
    host.onMessage((rawText) => {
      let payload;
      try {
        payload = JSON.parse(rawText);
      } catch {
        return;
      }
      if (!payload || typeof payload !== "object") return;

      if (payload.push && typeof payload.push === "object") {
        dispatchEventToApp(payload.push);
        return;
      }

      if (payload.rpcId !== undefined && pendingRpc.has(payload.rpcId)) {
        const entry = pendingRpc.get(payload.rpcId);
        pendingRpc.delete(payload.rpcId);
        entry.resolve(Array.isArray(payload.events) ? payload.events : []);
        return;
      }

      if (Array.isArray(payload.events)) {
        for (const evt of payload.events) dispatchEventToApp(evt);
      }
    });
  }

  // Keyboard shortcuts inside the sandboxed frame
  window.addEventListener("keydown", (event) => {
    if (isCookieModalOpen()) {
      if (event.key === "Escape") {
        event.preventDefault();
        closeCookieModal();
      }
      return;
    }
    if (
      !(event.metaKey || event.ctrlKey) ||
      event.altKey ||
      event.shiftKey ||
      event.isComposing
    ) {
      return;
    }
    const action = { KeyH: "toggleCanvas", KeyK: "toggleDisguise" }[event.code];
    if (!action || !shortcuts.get(action)) return;
    event.preventDefault();
    if (!event.repeat) {
      window.postMessage({ action }, "*");
    }
  });

  // Auto-detect Cookie configured in OpenIDEA Settings when returning focus to the view
  window.addEventListener("focus", () => {
    if (lastSignedIn === false && !isCookieModalOpen()) {
      void refreshWorkbench(true);
    }
  });
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden && lastSignedIn === false && !isCookieModalOpen()) {
      void refreshWorkbench(true);
    }
  });

  // Top toolbar & Cookie modal bindings
  function bindHostUi() {
    const accountBtn = getEl("fenbi-btn-account");
    const refreshBtn = getEl("fenbi-btn-refresh");
    const settingsBtn = getEl("fenbi-btn-settings");
    const disguiseBtn = getEl("fenbi-btn-disguise");
    const bannerBtn = getEl("fenbi-banner-setup");
    const toast = getEl("fenbi-toast");
    const modal = getEl("fenbi-cookie-modal");
    const closeBtn = getEl("fenbi-cookie-close");
    const cancelBtn = getEl("fenbi-cookie-cancel");
    const saveBtn = getEl("fenbi-cookie-save");
    const clearBtn = getEl("fenbi-cookie-clear");
    const input = getEl("fenbi-cookie-input");

    if (accountBtn) {
      accountBtn.addEventListener("click", openCookieModal);
    }
    if (bannerBtn) {
      bannerBtn.addEventListener("click", openCookieModal);
    }
    if (refreshBtn) {
      refreshBtn.addEventListener("click", () => {
        void refreshWorkbench(false);
      });
    }
    if (settingsBtn) {
      settingsBtn.addEventListener("click", () => {
        window.postMessage({ command: "openSettingsModal" }, "*");
      });
    }
    if (disguiseBtn) {
      disguiseBtn.addEventListener("click", () => {
        window.postMessage({ action: "toggleDisguise" }, "*");
      });
    }
    if (toast) {
      toast.addEventListener("click", hideToast);
    }
    if (closeBtn) {
      closeBtn.addEventListener("click", closeCookieModal);
    }
    if (cancelBtn) {
      cancelBtn.addEventListener("click", closeCookieModal);
    }
    if (saveBtn) {
      saveBtn.addEventListener("click", () => {
        void submitCookieModal();
      });
    }
    if (clearBtn) {
      clearBtn.addEventListener("click", () => {
        void clearCookieDirectly(true);
      });
    }
    if (modal) {
      modal.addEventListener("click", (event) => {
        if (event.target === modal) closeCookieModal();
      });
    }
    if (input) {
      input.addEventListener("input", () => {
        setModalFeedback("");
        updateCookieInputMeta();
      });
      input.addEventListener("keydown", (event) => {
        if (
          event.key === "Enter" &&
          (event.metaKey || event.ctrlKey) &&
          !event.shiftKey &&
          !event.altKey
        ) {
          event.preventDefault();
          void submitCookieModal();
        }
      });
    }
  }

  function enqueueCommand(message) {
    uiQueue = uiQueue
      .then(() => callBackend(message))
      .then((events) => {
        for (const evt of events) {
          dispatchEventToApp(evt);
        }
      })
      .catch((error) => {
        dispatchEventToApp({
          command: "message",
          data: { message: error?.message || "操作失败，请稍后重试" },
        });
      });
  }

  // Base64 -> Uint8Array helper
  function base64ToBytes(b64) {
    const bin = atob(b64 || "");
    const len = bin.length;
    const bytes = new Uint8Array(len);
    for (let i = 0; i < len; i++) {
      bytes[i] = bin.charCodeAt(i);
    }
    return bytes;
  }

  // Image proxy for OpenIDEA's strict CSP (img-src only allows self/data:/blob:)
  function requestProxiedImage(url) {
    if (imageCache.has(url)) {
      return Promise.resolve(imageCache.get(url));
    }
    if (imageInflight.has(url)) {
      return imageInflight.get(url);
    }
    const requestId = "img-" + nextRpcId;
    const promise = callBackend(
      { command: "fetchImage", postData: { requestId, url } },
      30000,
    )
      .then((events) => {
        const evt = events.find((e) => e && e.command === "imageData");
        const data = evt && evt.data;
        if (!data || data.error || !data.dataUrl) {
          throw new Error((data && data.error) || "图片加载失败");
        }
        if (imageCache.size >= 128) {
          const oldestKey = imageCache.keys().next().value;
          if (oldestKey) imageCache.delete(oldestKey);
        }
        imageCache.set(url, data.dataUrl);
        return data.dataUrl;
      })
      .finally(() => {
        imageInflight.delete(url);
      });
    imageInflight.set(url, promise);
    return promise;
  }

  function hydrateImage(img) {
    if (!(img instanceof HTMLImageElement)) return;
    let targetUrl = img.getAttribute("data-fenbi-src") || "";
    if (!targetUrl) {
      const rawSrc = img.getAttribute("src") || "";
      if (/^https?:\/\//i.test(rawSrc)) {
        targetUrl = rawSrc.replace(/^http:/i, "https:");
        img.setAttribute("data-fenbi-src", targetUrl);
      }
    }
    if (!targetUrl || img.dataset.fenbiLoaded === targetUrl) return;
    img.dataset.fenbiLoaded = targetUrl;

    requestProxiedImage(targetUrl)
      .then((dataUrl) => {
        if (img.getAttribute("data-fenbi-src") === targetUrl) {
          img.src = dataUrl;
        }
      })
      .catch(() => {
        if (img.getAttribute("data-fenbi-src") === targetUrl && !img.alt) {
          img.alt = "图片加载失败";
        }
      });
  }

  function scanImages(rootNode) {
    if (!rootNode) return;
    if (rootNode instanceof HTMLImageElement) {
      hydrateImage(rootNode);
      return;
    }
    if (typeof rootNode.querySelectorAll === "function") {
      rootNode.querySelectorAll("img").forEach(hydrateImage);
    }
  }

  const imageObserver = new MutationObserver((mutations) => {
    for (const m of mutations) {
      if (m.type === "attributes" && m.target instanceof HTMLImageElement) {
        hydrateImage(m.target);
      } else if (m.type === "childList") {
        for (const node of m.addedNodes) {
          scanImages(node);
        }
      }
    }
  });

  // Media proxy for HLS (m3u8 + keys + ts segments) and audio/mp4 playback
  function fetchMediaThroughHost(url, range) {
    const requestId = "media-" + nextRpcId;
    const postData = { requestId, url };
    if (range) postData.range = range;
    return callBackend({ command: "fetchMedia", postData }, 45000).then((events) => {
      const evt = events.find((e) => e && e.command === "mediaData");
      const data = evt && evt.data;
      if (!data || data.error) {
        throw new Error((data && data.error) || "媒体加载失败");
      }
      return data;
    });
  }

  class OpenIdeaHlsLoader {
    constructor(_config) {
      this.aborted = false;
      this.stats = {
        aborted: false,
        loaded: 0,
        retry: 0,
        total: 0,
        chunkCount: 0,
        bwEstimate: 0,
        loading: { start: 0, first: 0, end: 0 },
        parsing: { start: 0, end: 0 },
        buffering: { start: 0, first: 0, end: 0 },
      };
    }

    destroy() {
      this.aborted = true;
    }

    abort() {
      this.aborted = true;
      this.stats.aborted = true;
    }

    load(context, _config, callbacks) {
      this.aborted = false;
      const now = performance.now();
      this.stats = {
        aborted: false,
        loaded: 0,
        retry: 0,
        total: 0,
        chunkCount: 1,
        bwEstimate: 0,
        loading: { start: now, first: now, end: now },
        parsing: { start: 0, end: 0 },
        buffering: { start: 0, first: 0, end: 0 },
      };

      let range = "";
      if (
        Number.isFinite(context.rangeStart) &&
        Number.isFinite(context.rangeEnd) &&
        context.rangeEnd > context.rangeStart
      ) {
        range = `bytes=${context.rangeStart}-${context.rangeEnd - 1}`;
      }

      fetchMediaThroughHost(context.url, range)
        .then((res) => {
          if (this.aborted) return;
          const end = performance.now();
          let payload;
          let byteLength = 0;
          if (context.responseType === "arraybuffer") {
            if (res.isPlaylist) {
              const encoded = new TextEncoder().encode(res.text || "");
              payload = encoded.buffer;
              byteLength = encoded.byteLength;
            } else {
              const bytes = base64ToBytes(res.base64);
              payload = bytes.buffer;
              byteLength = bytes.byteLength;
            }
          } else {
            if (res.isPlaylist) {
              payload = res.text || "";
              byteLength = payload.length;
            } else {
              const bytes = base64ToBytes(res.base64);
              payload = new TextDecoder("utf-8").decode(bytes);
              byteLength = bytes.byteLength;
            }
          }
          this.stats.loaded = byteLength;
          this.stats.total = byteLength;
          this.stats.loading.first = end;
          this.stats.loading.end = end;
          callbacks.onSuccess(
            { url: res.url || context.url, data: payload },
            this.stats,
            context,
            null,
          );
        })
        .catch((err) => {
          if (this.aborted) return;
          callbacks.onError(
            { code: 0, text: err?.message || "媒体加载失败" },
            context,
            null,
            this.stats,
          );
        });
    }
  }

  async function fetchMediaBlobUrl(url) {
    const res = await fetchMediaThroughHost(url);
    const bytes = res.isPlaylist
      ? new TextEncoder().encode(res.text || "")
      : base64ToBytes(res.base64);
    const blob = new Blob([bytes], {
      type: res.contentType || "application/octet-stream",
    });
    return URL.createObjectURL(blob);
  }

  window.__fenbiMedia = Object.freeze({
    HlsLoader: OpenIdeaHlsLoader,
    fetchBlobUrl: fetchMediaBlobUrl,
  });

  // Expose VS Code-compatible API consumed by React views
  window.acquireVsCodeApi = () => ({
    postMessage(message) {
      if (!message || typeof message !== "object") return;
      if (message.command === "sidebarShortcutContext") {
        const data = message.postData || {};
        if (data.action) shortcuts.set(data.action, Boolean(data.available));
        return;
      }
      if (message.command === "openCookieModal") {
        openCookieModal();
        return;
      }
      if (message.command === "clearCookieDirect") {
        void clearCookieDirectly(false);
        return;
      }
      enqueueCommand(message);
    },
    getState() {
      return cachedState;
    },
    setState(next) {
      cachedState = next && typeof next === "object" ? next : {};
      clearTimeout(saveStateTimer);
      saveStateTimer = setTimeout(() => {
        callBackend({ command: "saveUiState", postData: cachedState }, 10000).catch(
          () => {},
        );
      }, 200);
    },
  });

  const startObservers = () => {
    bindHostUi();
    scanImages(document.body);
    imageObserver.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["data-fenbi-src", "src"],
    });
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", startObservers, { once: true });
  } else {
    startObservers();
  }
})();
