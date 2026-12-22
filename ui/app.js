(() => {
  "use strict";

  const VIEW_STORAGE_KEY = "ets2_mod_updater_view_mode";

  const STATUS_META = {
    up_to_date: {
      label: "Güncel",
      className: "status-up_to_date",
      flowClass: "is-up-to-date",
      cardClass: "card-up_to_date",
    },
    outdated: {
      label: "Güncelleme Gerekli",
      className: "status-outdated",
      flowClass: "is-outdated",
      cardClass: "card-outdated",
    },
    unknown: {
      label: "Bilinmiyor",
      className: "status-unknown",
      flowClass: "is-unknown",
      cardClass: "card-unknown",
    },
  };

  const state = {
    report: null,
    loading: false,
    error: null,
    filterStatus: "all",
    searchQuery: "",
    viewMode: loadSavedViewMode(),
    defaultLocalRepo: "",
    configIds: [],
    initialSteamUser: "penu01",
    activeDrawerModId: null,
    lastFocusedElement: null,
  };

  // DOM References
  const el = {
    controlForm: document.getElementById("controlForm"),
    steamUserInput: document.getElementById("steamUserInput"),
    localRepoInput: document.getElementById("localRepoInput"),
    defaultRepoBtn: document.getElementById("defaultRepoBtn"),
    clearRepoBtn: document.getElementById("clearRepoBtn"),
    refreshBtn: document.getElementById("refreshBtn"),

    gameVersionPill: document.getElementById("gameVersionPill"),
    versionStatusDot: document.getElementById("versionStatusDot"),
    gameVersionShort: document.getElementById("gameVersionShort"),
    gameVersionMeta: document.getElementById("gameVersionMeta"),

    errorBanner: document.getElementById("errorBanner"),
    errorMessage: document.getElementById("errorMessage"),
    retryBtn: document.getElementById("retryBtn"),

    summarySegments: Array.from(document.querySelectorAll(".summary-segment")),
    kpiTotal: document.getElementById("kpiTotal"),
    kpiTotalSub: document.getElementById("kpiTotalSub"),
    kpiUpToDate: document.getElementById("kpiUpToDate"),
    kpiOutdated: document.getElementById("kpiOutdated"),
    kpiUnknown: document.getElementById("kpiUnknown"),

    searchInput: document.getElementById("searchInput"),
    searchKbd: document.getElementById("searchKbd"),
    clearSearchBtn: document.getElementById("clearSearchBtn"),
    resultCounter: document.getElementById("resultCounter"),
    viewButtons: Array.from(document.querySelectorAll(".view-btn")),
    downloadJsonBtn: document.getElementById("downloadJsonBtn"),

    contentArea: document.getElementById("contentArea"),
    lastSyncInfo: document.getElementById("lastSyncInfo"),

    drawerBackdrop: document.getElementById("drawerBackdrop"),
    detailDrawer: document.getElementById("detailDrawer"),
    drawerCloseBtn: document.getElementById("drawerCloseBtn"),
    drawerTitle: document.getElementById("drawerTitle"),
    drawerHeaderMeta: document.getElementById("drawerHeaderMeta"),
    drawerBody: document.getElementById("drawerBody"),
    drawerCopyIdBtn: document.getElementById("drawerCopyIdBtn"),
    drawerWorkshopLink: document.getElementById("drawerWorkshopLink"),

    toastContainer: document.getElementById("toastContainer"),
  };

  // =========================================================================
  // Initialization
  // =========================================================================

  async function init() {
    bindEvents();
    applyViewToggleUI();
    updateRepoHelperButtons();
    updateSearchHints();

    await loadConfig();
    await fetchReport();
  }

  function loadSavedViewMode() {
    try {
      const saved = window.localStorage.getItem(VIEW_STORAGE_KEY);
      if (saved === "table" || saved === "cards") {
        return saved;
      }
    } catch (_) {
      // Ignore storage errors
    }
    return "table";
  }

  function saveViewMode(mode) {
    try {
      window.localStorage.setItem(VIEW_STORAGE_KEY, mode);
    } catch (_) {
      // Ignore storage errors
    }
  }

  function bindEvents() {
    el.controlForm.addEventListener("submit", (event) => {
      event.preventDefault();
      fetchReport();
    });

    el.steamUserInput.addEventListener("input", () => {
      if (el.steamUserInput.value.trim() !== state.initialSteamUser) {
        state.configIds = [];
      }
    });

    el.localRepoInput.addEventListener("input", updateRepoHelperButtons);

    el.clearRepoBtn.addEventListener("click", () => {
      el.localRepoInput.value = "";
      updateRepoHelperButtons();
      el.localRepoInput.focus();
    });

    el.defaultRepoBtn.addEventListener("click", () => {
      if (state.defaultLocalRepo) {
        el.localRepoInput.value = state.defaultLocalRepo;
        updateRepoHelperButtons();
      }
    });

    el.retryBtn.addEventListener("click", () => fetchReport());

    // Hairline Summary Strip Filter
    el.summarySegments.forEach((segment) => {
      segment.addEventListener("click", () => {
        setStatusFilter(segment.dataset.filter || "all");
      });
    });

    // Live Search
    el.searchInput.addEventListener("input", () => {
      state.searchQuery = el.searchInput.value;
      updateSearchHints();
      renderModList();
    });

    el.clearSearchBtn.addEventListener("click", () => {
      state.searchQuery = "";
      el.searchInput.value = "";
      updateSearchHints();
      renderModList();
      el.searchInput.focus();
    });

    // View mode toggle
    el.viewButtons.forEach((btn) => {
      btn.addEventListener("click", () => {
        const mode = btn.dataset.view;
        if (mode === "table" || mode === "cards") {
          state.viewMode = mode;
          saveViewMode(mode);
          applyViewToggleUI();
          if (state.loading) {
            renderSkeleton();
          } else {
            renderModList();
          }
        }
      });
    });

    // JSON Download
    el.downloadJsonBtn.addEventListener("click", downloadReportJson);

    // Drawer handlers
    el.drawerCloseBtn.addEventListener("click", closeDrawer);
    el.drawerBackdrop.addEventListener("click", closeDrawer);
    el.drawerCopyIdBtn.addEventListener("click", () => {
      if (state.activeDrawerModId) {
        copyText(
          state.activeDrawerModId,
          `Workshop ID kopyalandı: ${state.activeDrawerModId}`
        );
      }
    });

    // Global Keyboard Shortcuts: Esc, "/", "r"
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        if (state.activeDrawerModId !== null) {
          event.preventDefault();
          closeDrawer();
          return;
        }
        if (
          document.activeElement === el.searchInput &&
          el.searchInput.value.length > 0
        ) {
          event.preventDefault();
          state.searchQuery = "";
          el.searchInput.value = "";
          updateSearchHints();
          renderModList();
        }
        return;
      }

      if (event.ctrlKey || event.metaKey || event.altKey) return;

      const activeTag = document.activeElement
        ? document.activeElement.tagName
        : "";
      if (["INPUT", "TEXTAREA", "SELECT"].includes(activeTag)) return;

      if (event.key === "/") {
        event.preventDefault();
        el.searchInput.focus();
        el.searchInput.select();
        return;
      }

      if (event.key === "r" || event.key === "R") {
        event.preventDefault();
        fetchReport();
      }
    });

    // Delegated click handler inside contentArea
    el.contentArea.addEventListener("click", (event) => {
      const copyBtn = event.target.closest("[data-copy-id]");
      if (copyBtn) {
        event.stopPropagation();
        copyText(
          copyBtn.dataset.copyId,
          `Workshop ID kopyalandı: ${copyBtn.dataset.copyId}`
        );
        return;
      }

      const externalLink = event.target.closest("a[href]");
      if (externalLink) {
        event.stopPropagation();
        return;
      }

      const resetBtn = event.target.closest("[data-reset-filters]");
      if (resetBtn) {
        resetFilters();
        return;
      }

      const detailTrigger = event.target.closest("[data-mod-id]");
      if (detailTrigger) {
        openDrawerByModId(detailTrigger.dataset.modId, detailTrigger);
      }
    });

    // Keyboard activation (Enter / Space) on table rows and cards
    el.contentArea.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      const target = event.target;
      if (!target || !target.matches("tr[data-mod-id], article[data-mod-id]")) {
        return;
      }
      event.preventDefault();
      openDrawerByModId(target.dataset.modId, target);
    });

    // Delegated copy handler inside drawer
    el.detailDrawer.addEventListener("click", (event) => {
      const copyBtn = event.target.closest("[data-copy-id]");
      if (copyBtn) {
        event.stopPropagation();
        copyText(
          copyBtn.dataset.copyId,
          `Workshop ID kopyalandı: ${copyBtn.dataset.copyId}`
        );
      }
    });
  }

  // =========================================================================
  // API Calls
  // =========================================================================

  async function loadConfig() {
    try {
      const response = await fetch("/api/config", {
        headers: { Accept: "application/json" },
      });
      if (!response.ok) return;

      const config = await response.json();
      const steamUser = (config.steam_user || "penu01").trim();
      state.initialSteamUser = steamUser;
      el.steamUserInput.value = steamUser;

      if (
        typeof config.local_repo === "string" &&
        config.local_repo.trim().length > 0
      ) {
        state.defaultLocalRepo = config.local_repo.trim();
        el.localRepoInput.value = state.defaultLocalRepo;
      }

      if (Array.isArray(config.ids)) {
        state.configIds = config.ids
          .map((id) => String(id).trim())
          .filter(Boolean);
      }

      updateRepoHelperButtons();
    } catch (_) {
      el.steamUserInput.value = "penu01";
    }
  }

  async function fetchReport() {
    if (state.loading) return;

    state.loading = true;
    state.error = null;
    updateLoadingUI(true);
    hideError();
    renderSkeleton();

    const params = new URLSearchParams();
    const steamUser = el.steamUserInput.value.trim();
    const localRepo = el.localRepoInput.value.trim();

    if (steamUser) {
      params.set("steam_user", steamUser);
    }
    params.set("local_repo", localRepo);
    if (state.configIds.length > 0) {
      params.set("ids", state.configIds.join(","));
    }

    const queryString = params.toString();
    const url = queryString ? `/api/report?${queryString}` : "/api/report";

    try {
      const response = await fetch(url, {
        headers: { Accept: "application/json" },
      });
      const payload = await response.json().catch(() => ({}));

      if (!response.ok) {
        const message =
          (payload && typeof payload.error === "string" && payload.error) ||
          `Sunucu hatası (HTTP ${response.status})`;
        throw new Error(message);
      }

      state.report = payload;
      renderAll();

      const nowStr = new Date().toLocaleTimeString("tr-TR", {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      });
      el.lastSyncInfo.textContent = `Son kontrol: ${nowStr}`;

      if (state.activeDrawerModId !== null) {
        openDrawerByModId(state.activeDrawerModId);
      }
    } catch (err) {
      state.error = err instanceof Error ? err.message : String(err);
      showError(state.error);
      el.versionStatusDot.className = "status-dot is-error";
      if (!state.report) {
        el.gameVersionShort.textContent = "ETS2 —";
        el.gameVersionMeta.textContent = "Bağlantı başarısız";
        el.contentArea.innerHTML = renderEmptyStateHtml(
          "Veriler yüklenemedi",
          "Yukarıdaki hata mesajını kontrol edip tekrar deneyebilirsiniz.",
          false
        );
      } else {
        renderModList();
      }
    } finally {
      state.loading = false;
      updateLoadingUI(false);
    }
  }

  // =========================================================================
  // UI State Helpers
  // =========================================================================

  function updateLoadingUI(isLoading) {
    el.refreshBtn.disabled = isLoading;
    el.refreshBtn.classList.toggle("is-loading", isLoading);
    el.refreshBtn.querySelector(".btn-label").textContent = isLoading
      ? "Kontrol Ediliyor..."
      : "Kontrol Et";

    if (isLoading) {
      el.versionStatusDot.className = "status-dot is-loading";
      el.downloadJsonBtn.disabled = true;
    } else {
      el.downloadJsonBtn.disabled = !state.report;
    }
  }

  function updateRepoHelperButtons() {
    const current = el.localRepoInput.value.trim();
    el.clearRepoBtn.classList.toggle("hidden", current.length === 0);
    const showDefault =
      state.defaultLocalRepo.length > 0 && current !== state.defaultLocalRepo;
    el.defaultRepoBtn.classList.toggle("hidden", !showDefault);
  }

  function updateSearchHints() {
    const hasQuery = state.searchQuery.length > 0;
    el.clearSearchBtn.classList.toggle("hidden", !hasQuery);
    el.searchKbd.classList.toggle("hidden", hasQuery);
  }

  function showError(message) {
    el.errorMessage.textContent = message;
    el.errorBanner.classList.remove("hidden");
  }

  function hideError() {
    el.errorBanner.classList.add("hidden");
    el.errorMessage.textContent = "";
  }

  function setStatusFilter(status) {
    state.filterStatus = status;

    el.summarySegments.forEach((segment) => {
      const active = segment.dataset.filter === status;
      segment.classList.toggle("is-active", active);
      segment.setAttribute("aria-pressed", String(active));
    });

    renderModList();
  }

  function resetFilters() {
    state.searchQuery = "";
    el.searchInput.value = "";
    updateSearchHints();
    setStatusFilter("all");
  }

  function applyViewToggleUI() {
    el.viewButtons.forEach((btn) => {
      const active = btn.dataset.view === state.viewMode;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-pressed", String(active));
    });
  }

  // =========================================================================
  // Rendering
  // =========================================================================

  function renderAll() {
    if (!state.report) return;
    renderHeaderVersion(state.report.game_version);
    renderKpis(state.report);
    renderModList();
    el.downloadJsonBtn.disabled = false;
  }

  function renderHeaderVersion(gv) {
    if (!gv) return;
    const shortVer = formatShortGameVersion(gv);
    el.versionStatusDot.className = "status-dot is-live";
    el.gameVersionShort.textContent = `ETS2 ${shortVer}`;
    el.gameVersionMeta.textContent = `${gv.raw || shortVer} · ${gv.source || "API"}`;

    const fetchedAtText = gv.fetched_at ? formatDateTime(gv.fetched_at) : "";
    el.gameVersionPill.title = fetchedAtText
      ? `ETS2 ${gv.raw} (${gv.source}) · Alınma: ${fetchedAtText}`
      : `ETS2 ${gv.raw} (${gv.source})`;
  }

  function renderKpis(report) {
    const summary = report.summary || {
      total: (report.mods || []).length,
      up_to_date: 0,
      outdated: 0,
      unknown: 0,
    };

    el.kpiTotal.textContent = String(summary.total);
    el.kpiUpToDate.textContent = String(summary.up_to_date);
    el.kpiOutdated.textContent = String(summary.outdated);
    el.kpiUnknown.textContent = String(summary.unknown);

    el.kpiTotalSub.textContent = report.steam_user || "ID listesi";
  }

  function getFilteredMods() {
    if (!state.report || !Array.isArray(state.report.mods)) return [];

    const query = state.searchQuery.trim().toLowerCase();

    return state.report.mods.filter((item) => {
      if (state.filterStatus !== "all" && item.status !== state.filterStatus) {
        return false;
      }

      if (!query) return true;

      const wm = item.workshop_mod || {};
      const lm = item.local_mod || null;
      const haystack = [
        wm.title || "",
        wm.published_file_id || "",
        wm.mod_version || "",
        ...(wm.tags || []),
        lm ? lm.folder_name || "" : "",
        lm ? lm.display_name || "" : "",
        item.reason || "",
      ]
        .join(" ")
        .toLowerCase();

      return haystack.includes(query);
    });
  }

  function renderModList() {
    if (!state.report) return;

    const allMods = state.report.mods || [];
    const filtered = getFilteredMods();

    el.resultCounter.textContent =
      filtered.length === allMods.length
        ? `${allMods.length} mod`
        : `${filtered.length} / ${allMods.length} mod`;

    if (allMods.length === 0) {
      el.contentArea.innerHTML = renderEmptyStateHtml(
        "Mod bulunamadı",
        "Bu Steam profili veya ID listesi için ETS2 Atölye modu dönmedi.",
        false
      );
      return;
    }

    if (filtered.length === 0) {
      el.contentArea.innerHTML = renderEmptyStateHtml(
        "Eşleşen mod yok",
        "Arama teriminiz veya seçili durum filtresiyle eşleşen bir mod bulunamadı.",
        true
      );
      return;
    }

    if (state.viewMode === "cards") {
      el.contentArea.innerHTML = renderCardsHtml(filtered);
    } else {
      el.contentArea.innerHTML = renderTableHtml(filtered);
    }
  }

  function renderTableHtml(mods) {
    const rows = mods
      .map((item) => {
        const wm = item.workshop_mod;
        const lm = item.local_mod;
        const gv = item.game_version || state.report.game_version;
        const statusInfo = STATUS_META[item.status] || STATUS_META.unknown;
        const supportedLabel = formatSupportedVersion(item);
        const targetLabel = formatShortGameVersion(gv);
        const updated = formatUnixTime(wm.time_updated);

        const localHtml = lm
          ? `<span class="local-badge is-matched" title="${escapeHtml(lm.path || lm.folder_name)}">
               ${iconFolder()}
               <span>${escapeHtml(lm.folder_name)}</span>
             </span>`
          : `<span class="local-badge is-none">—</span>`;

        const modVerHtml = wm.mod_version
          ? `<span class="mod-sub-meta">v${escapeHtml(wm.mod_version.replace(/^v/i, ""))}</span>`
          : "";

        return `
          <tr tabindex="0" data-mod-id="${escapeHtml(wm.published_file_id)}">
            <td>
              <div class="mod-title-cell">
                <span class="mod-title-text">${escapeHtml(wm.title || "İsimsiz Mod")}</span>
                ${modVerHtml}
              </div>
            </td>
            <td>
              <button
                type="button"
                class="id-pill"
                data-copy-id="${escapeHtml(wm.published_file_id)}"
                title="Workshop ID'yi kopyala"
              >
                <span>${escapeHtml(wm.published_file_id)}</span>
                ${iconCopy()}
              </button>
            </td>
            <td>
              <span class="version-flow ${statusInfo.flowClass}" title="Desteklenen Sürüm → Güncel ETS2 Sürümü">
                <span class="vf-supported">${escapeHtml(supportedLabel)}</span>
                <span class="vf-arrow" aria-hidden="true">→</span>
                <span class="vf-target">${escapeHtml(targetLabel)}</span>
              </span>
            </td>
            <td>${localHtml}</td>
            <td>
              <div class="date-cell">
                <span class="date-main">${escapeHtml(updated.date)}</span>
                ${updated.relative ? `<span class="date-rel">${escapeHtml(updated.relative)}</span>` : ""}
              </div>
            </td>
            <td>
              <span class="status-badge ${statusInfo.className}">${escapeHtml(statusInfo.label)}</span>
            </td>
            <td>
              <div class="row-actions">
                <button type="button" class="action-btn" data-mod-id="${escapeHtml(wm.published_file_id)}">Detay</button>
                <a
                  class="action-btn"
                  href="${escapeHtml(safeWorkshopUrl(wm))}"
                  target="_blank"
                  rel="noopener noreferrer"
                >Atölye ↗</a>
              </div>
            </td>
          </tr>
        `;
      })
      .join("");

    return `
      <div class="table-wrapper">
        <table class="mod-table">
          <thead>
            <tr>
              <th>Mod Adı</th>
              <th>Workshop ID</th>
              <th>Sürüm</th>
              <th>Yerel Repo</th>
              <th>Son Güncelleme</th>
              <th>Durum</th>
              <th>İşlemler</th>
            </tr>
          </thead>
          <tbody>${rows}</tbody>
        </table>
      </div>
    `;
  }

  function renderCardsHtml(mods) {
    const cards = mods
      .map((item) => {
        const wm = item.workshop_mod;
        const lm = item.local_mod;
        const gv = item.game_version || state.report.game_version;
        const statusInfo = STATUS_META[item.status] || STATUS_META.unknown;
        const supportedLabel = formatSupportedVersion(item);
        const targetLabel = formatShortGameVersion(gv);
        const updated = formatUnixTime(wm.time_updated);

        return `
          <article class="mod-card ${statusInfo.cardClass}" tabindex="0" data-mod-id="${escapeHtml(wm.published_file_id)}">
            <div class="card-top">
              <h3 class="card-title">${escapeHtml(wm.title || "İsimsiz Mod")}</h3>
              <span class="status-badge ${statusInfo.className}">${escapeHtml(statusInfo.label)}</span>
            </div>

            <div class="card-meta-row">
              <button
                type="button"
                class="id-pill"
                data-copy-id="${escapeHtml(wm.published_file_id)}"
                title="Workshop ID'yi kopyala"
              >
                <span>${escapeHtml(wm.published_file_id)}</span>
                ${iconCopy()}
              </button>

              <span class="version-flow ${statusInfo.flowClass}">
                <span class="vf-supported">${escapeHtml(supportedLabel)}</span>
                <span class="vf-arrow" aria-hidden="true">→</span>
                <span class="vf-target">${escapeHtml(targetLabel)}</span>
              </span>
            </div>

            <div class="card-kv-row">
              <div class="card-detail-item">
                <span class="card-detail-label">Yerel Repo</span>
                <span class="card-detail-value" title="${escapeHtml(lm ? lm.path || lm.folder_name : "Eşleşme yok")}">
                  ${lm ? escapeHtml(lm.folder_name) : "—"}
                </span>
              </div>
              <div class="card-detail-item">
                <span class="card-detail-label">Son Güncelleme</span>
                <span class="card-detail-value" title="${escapeHtml(updated.date)}">
                  ${escapeHtml(updated.relative || updated.date)}
                </span>
              </div>
            </div>

            <div class="card-footer">
              <span class="date-main">${escapeHtml(updated.date)}</span>
              <div class="row-actions">
                <button type="button" class="action-btn" data-mod-id="${escapeHtml(wm.published_file_id)}">Detay</button>
                <a
                  class="action-btn"
                  href="${escapeHtml(safeWorkshopUrl(wm))}"
                  target="_blank"
                  rel="noopener noreferrer"
                >Atölye ↗</a>
              </div>
            </div>
          </article>
        `;
      })
      .join("");

    return `<div class="card-grid">${cards}</div>`;
  }

  function renderSkeleton() {
    if (state.viewMode === "cards") {
      const cardSkeletons = Array.from({ length: 6 })
        .map(
          () => `
          <div class="mod-card" aria-hidden="true">
            <div class="card-top">
              <div class="skeleton-shimmer skeleton-line" style="width: 62%;"></div>
              <div class="skeleton-shimmer skeleton-pill"></div>
            </div>
            <div class="card-meta-row">
              <div class="skeleton-shimmer skeleton-line" style="width: 100px;"></div>
              <div class="skeleton-shimmer skeleton-line" style="width: 96px;"></div>
            </div>
            <div class="card-kv-row">
              <div class="skeleton-shimmer skeleton-line" style="width: 80%;"></div>
              <div class="skeleton-shimmer skeleton-line" style="width: 70%;"></div>
            </div>
          </div>
        `
        )
        .join("");
      el.contentArea.innerHTML = `<div class="card-grid">${cardSkeletons}</div>`;
      return;
    }

    const rowSkeletons = Array.from({ length: 6 })
      .map(
        () => `
        <tr aria-hidden="true">
          <td><div class="skeleton-shimmer skeleton-line" style="width: 78%;"></div></td>
          <td><div class="skeleton-shimmer skeleton-line" style="width: 92px;"></div></td>
          <td><div class="skeleton-shimmer skeleton-line" style="width: 88px;"></div></td>
          <td><div class="skeleton-shimmer skeleton-line" style="width: 108px;"></div></td>
          <td><div class="skeleton-shimmer skeleton-line" style="width: 84px;"></div></td>
          <td><div class="skeleton-shimmer skeleton-pill"></div></td>
          <td><div class="skeleton-shimmer skeleton-line" style="width: 110px;"></div></td>
        </tr>
      `
      )
      .join("");

    el.contentArea.innerHTML = `
      <div class="table-wrapper">
        <table class="mod-table">
          <thead>
            <tr>
              <th>Mod Adı</th>
              <th>Workshop ID</th>
              <th>Sürüm</th>
              <th>Yerel Repo</th>
              <th>Son Güncelleme</th>
              <th>Durum</th>
              <th>İşlemler</th>
            </tr>
          </thead>
          <tbody>${rowSkeletons}</tbody>
        </table>
      </div>
    `;
  }

  function renderEmptyStateHtml(title, description, showResetBtn) {
    return `
      <div class="empty-state">
        <h3>${escapeHtml(title)}</h3>
        <p>${escapeHtml(description)}</p>
        ${
          showResetBtn
            ? `<button type="button" class="btn btn-secondary btn-sm" data-reset-filters="true">Filtreleri Temizle</button>`
            : ""
        }
      </div>
    `;
  }

  // =========================================================================
  // Slide-over Detail Drawer
  // =========================================================================

  function openDrawerByModId(modId, triggerElement) {
    if (!state.report || !Array.isArray(state.report.mods)) {
      if (state.activeDrawerModId !== null) closeDrawer();
      return;
    }
    const item = state.report.mods.find(
      (m) => m.workshop_mod && m.workshop_mod.published_file_id === modId
    );
    if (!item) {
      if (state.activeDrawerModId !== null) closeDrawer();
      return;
    }

    const wasClosed = state.activeDrawerModId === null;
    if (wasClosed) {
      state.lastFocusedElement = triggerElement || document.activeElement;
    }
    state.activeDrawerModId = modId;

    const wm = item.workshop_mod;
    const lm = item.local_mod;
    const gv = item.game_version || state.report.game_version;
    const statusInfo = STATUS_META[item.status] || STATUS_META.unknown;
    const supportedLabel = formatSupportedVersion(item);
    const targetLabel = formatShortGameVersion(gv);
    const updated = formatUnixTime(wm.time_updated);

    el.drawerTitle.textContent = wm.title || "İsimsiz Mod";
    el.drawerWorkshopLink.href = safeWorkshopUrl(wm);

    el.drawerHeaderMeta.innerHTML = `
      <span class="status-badge ${statusInfo.className}">${escapeHtml(statusInfo.label)}</span>
      <button
        type="button"
        class="id-pill"
        data-copy-id="${escapeHtml(wm.published_file_id)}"
        title="Workshop ID'yi kopyala"
      >
        <span>${escapeHtml(wm.published_file_id)}</span>
        ${iconCopy()}
      </button>
      <span class="version-flow ${statusInfo.flowClass}">
        <span class="vf-supported">${escapeHtml(supportedLabel)}</span>
        <span class="vf-arrow" aria-hidden="true">→</span>
        <span class="vf-target">${escapeHtml(targetLabel)}</span>
      </span>
    `;

    const allSupported =
      Array.isArray(wm.supported_versions) && wm.supported_versions.length > 0
        ? wm.supported_versions.join(", ")
        : "Belirtilmemiş";

    const tagsHtml =
      Array.isArray(wm.tags) && wm.tags.length > 0
        ? `<div class="tag-list">${wm.tags
            .map((tag) => `<span class="tag-pill">${escapeHtml(tag)}</span>`)
            .join("")}</div>`
        : `<p class="drawer-muted-note">Etiket bulunmuyor.</p>`;

    const localSectionHtml = lm
      ? `
        <dl class="drawer-dl">
          <div class="drawer-dl-item">
            <dt>Klasör Adı</dt>
            <dd class="drawer-kv-value">${escapeHtml(lm.folder_name)}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Yerel Mod Sürümü</dt>
            <dd class="drawer-kv-value">${escapeHtml(lm.mod_version || "Belirtilmemiş")}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Görünen / Paket Adı</dt>
            <dd class="drawer-kv-value">${escapeHtml(lm.display_name || lm.package_name || "—")}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Yerel Uyumlu Sürümler</dt>
            <dd class="drawer-kv-value">${escapeHtml(
              lm.compatible_versions && lm.compatible_versions.length > 0
                ? lm.compatible_versions.join(", ")
                : "Belirtilmemiş"
            )}</dd>
          </div>
          <div class="drawer-dl-item full-span">
            <dt>Yerel Klasör Yolu</dt>
            <dd class="drawer-kv-value">${escapeHtml(lm.path || "—")}</dd>
          </div>
        </dl>
      `
      : `<p class="drawer-muted-note">Yerel repo klasöründe eşleşen mod bulunamadı.</p>`;

    const cleanDescription =
      wm.description && wm.description.trim().length > 0
        ? formatWorkshopDescription(wm.description)
        : "Bu mod için Steam Atölye açıklaması bulunmuyor.";

    el.drawerBody.innerHTML = `
      <section class="drawer-section">
        <h3 class="drawer-section-title">Karşılaştırma Sonucu</h3>
        <div class="drawer-reason-callout ${statusInfo.className}">
          ${escapeHtml(item.reason || "Karşılaştırma açıklaması yok.")}
        </div>
      </section>

      <section class="drawer-section">
        <h3 class="drawer-section-title">Atölye Bilgileri</h3>
        <dl class="drawer-dl">
          <div class="drawer-dl-item">
            <dt>Desteklenen Sürümler</dt>
            <dd class="drawer-kv-value">${escapeHtml(allSupported)}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Güncel ETS2 Sürümü</dt>
            <dd class="drawer-kv-value">${escapeHtml(gv.raw || targetLabel)} (${escapeHtml(gv.source || "API")})</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Mod Sürümü</dt>
            <dd class="drawer-kv-value">${escapeHtml(wm.mod_version || "Belirtilmemiş")}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Son Güncelleme</dt>
            <dd class="drawer-kv-value">${escapeHtml(updated.full)}${updated.relative ? ` (${escapeHtml(updated.relative)})` : ""}</dd>
          </div>
        </dl>
      </section>

      <section class="drawer-section">
        <h3 class="drawer-section-title">Yerel Repo Eşleşmesi</h3>
        ${localSectionHtml}
      </section>

      <section class="drawer-section">
        <h3 class="drawer-section-title">Etiketler</h3>
        ${tagsHtml}
      </section>

      <section class="drawer-section">
        <h3 class="drawer-section-title">Steam Atölye Açıklaması</h3>
        <div class="drawer-description">${escapeHtml(cleanDescription)}</div>
      </section>
    `;

    el.drawerBackdrop.classList.remove("hidden");
    el.detailDrawer.classList.remove("hidden");
    document.body.classList.add("drawer-open");

    requestAnimationFrame(() => {
      el.drawerBackdrop.classList.add("is-open");
      el.detailDrawer.classList.add("is-open");
      if (wasClosed) {
        el.drawerCloseBtn.focus();
      }
    });
  }

  function closeDrawer() {
    state.activeDrawerModId = null;
    el.drawerBackdrop.classList.remove("is-open");
    el.detailDrawer.classList.remove("is-open");
    document.body.classList.remove("drawer-open");

    const focusTarget = state.lastFocusedElement;
    state.lastFocusedElement = null;

    window.setTimeout(() => {
      if (state.activeDrawerModId === null) {
        el.drawerBackdrop.classList.add("hidden");
        el.detailDrawer.classList.add("hidden");
        if (focusTarget && typeof focusTarget.focus === "function" && document.contains(focusTarget)) {
          focusTarget.focus();
        }
      }
    }, 200);
  }

  // =========================================================================
  // Utilities
  // =========================================================================

  function formatShortGameVersion(gv) {
    if (!gv) return "—";
    if (typeof gv.major === "number" && typeof gv.minor === "number") {
      return `${gv.major}.${gv.minor}`;
    }
    return gv.raw || "—";
  }

  function formatSupportedVersion(item) {
    const wm = item.workshop_mod || {};
    const workshopVersions = Array.isArray(wm.supported_versions)
      ? wm.supported_versions
      : [];

    if (workshopVersions.length === 0) return "Belirsiz";

    const sorted = [...workshopVersions].sort((a, b) => compareVersionStrings(a, b));
    return sorted[sorted.length - 1];
  }

  function compareVersionStrings(a, b) {
    const pa = String(a)
      .replace(/[^\d.]/g, "")
      .split(".")
      .map((n) => parseInt(n, 10) || 0);
    const pb = String(b)
      .replace(/[^\d.]/g, "")
      .split(".")
      .map((n) => parseInt(n, 10) || 0);
    const len = Math.max(pa.length, pb.length);
    for (let i = 0; i < len; i += 1) {
      const diff = (pa[i] || 0) - (pb[i] || 0);
      if (diff !== 0) return diff;
    }
    return 0;
  }

  function formatUnixTime(unixSeconds) {
    if (!unixSeconds || !Number.isFinite(unixSeconds)) {
      return { date: "Bilinmiyor", full: "Bilinmiyor", relative: "" };
    }
    const dateObj = new Date(unixSeconds * 1000);
    const date = dateObj.toLocaleDateString("tr-TR", {
      day: "2-digit",
      month: "short",
      year: "numeric",
    });
    const full = dateObj.toLocaleString("tr-TR", {
      day: "2-digit",
      month: "short",
      year: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
    const relative = formatRelativeTime(dateObj);
    return { date, full, relative };
  }

  function formatDateTime(isoString) {
    try {
      const d = new Date(isoString);
      if (Number.isNaN(d.getTime())) return isoString;
      return d.toLocaleString("tr-TR", {
        day: "2-digit",
        month: "short",
        year: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      });
    } catch (_) {
      return isoString;
    }
  }

  function formatRelativeTime(dateObj) {
    const diffSec = Math.floor((Date.now() - dateObj.getTime()) / 1000);
    if (diffSec < 60) return "az önce";
    const diffMin = Math.floor(diffSec / 60);
    if (diffMin < 60) return `${diffMin} dk önce`;
    const diffHour = Math.floor(diffMin / 60);
    if (diffHour < 24) return `${diffHour} saat önce`;
    const diffDay = Math.floor(diffHour / 24);
    if (diffDay < 30) return `${diffDay} gün önce`;
    const diffMonth = Math.floor(diffDay / 30);
    if (diffMonth < 12) return `${diffMonth} ay önce`;
    const diffYear = Math.floor(diffMonth / 12);
    return `${diffYear} yıl önce`;
  }

  function formatWorkshopDescription(raw) {
    return String(raw)
      .replace(/\[\/?(b|i|u|h1|h2|h3|list|olist|quote|code|spoiler|noparse)\]/gi, "")
      .replace(/\[\*\]/g, "• ")
      .replace(/\[url=([^\]]+)\]([^\[]*)\[\/url\]/gi, "$2 ($1)")
      .replace(/\[\/?url\]/gi, "")
      .replace(/\[img\][^\[]*\[\/img\]/gi, "")
      .replace(/\r\n/g, "\n")
      .replace(/\n{3,}/g, "\n\n")
      .trim();
  }

  function safeWorkshopUrl(wm) {
    if (wm && typeof wm.url === "string" && /^https?:\/\//i.test(wm.url)) {
      return wm.url;
    }
    const id = wm && wm.published_file_id ? wm.published_file_id : "";
    return `https://steamcommunity.com/sharedfiles/filedetails/?id=${encodeURIComponent(id)}`;
  }

  function downloadReportJson() {
    if (!state.report) return;
    const jsonText = JSON.stringify(state.report, null, 2);
    const blob = new Blob([jsonText], { type: "application/json;charset=utf-8" });
    const url = URL.createObjectURL(blob);

    const stamp = new Date().toISOString().slice(0, 10);
    const link = document.createElement("a");
    link.href = url;
    link.download = `ets2-mod-report-${stamp}.json`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);

    showToast("Rapor JSON olarak indirildi.", "success");
  }

  async function copyText(text, successMsg) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        const tmp = document.createElement("textarea");
        tmp.value = text;
        tmp.style.position = "fixed";
        tmp.style.opacity = "0";
        document.body.appendChild(tmp);
        tmp.select();
        document.execCommand("copy");
        tmp.remove();
      }
      showToast(successMsg, "success");
    } catch (_) {
      showToast("Kopyalama başarısız oldu.", "error");
    }
  }

  function showToast(message, variant = "info") {
    const toast = document.createElement("div");
    toast.className = `toast toast-${variant}`;
    toast.textContent = message;
    el.toastContainer.appendChild(toast);

    window.setTimeout(() => {
      toast.style.opacity = "0";
      toast.style.transition = "opacity 160ms ease-in";
      window.setTimeout(() => toast.remove(), 180);
    }, 2600);
  }

  function escapeHtml(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function iconCopy() {
    return `<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"></rect><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"></path></svg>`;
  }

  function iconFolder() {
    return `<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"></path></svg>`;
  }

  document.addEventListener("DOMContentLoaded", init);
})();
