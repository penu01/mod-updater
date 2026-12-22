(() => {
  "use strict";

  const VIEW_STORAGE_KEY = "ets2_mod_updater_view_mode";
  const STEAMCMD_PATH_STORAGE_KEY = "modUpdater.steamcmdPath";
  const STEAM_LOGIN_STORAGE_KEY = "modUpdater.steamLogin";

  const STATUS_META = {
    up_to_date: {
      label: "Up to Date",
      className: "status-up_to_date",
      flowClass: "is-up-to-date",
      cardClass: "card-up_to_date",
    },
    outdated: {
      label: "Outdated",
      className: "status-outdated",
      flowClass: "is-outdated",
      cardClass: "card-outdated",
    },
    unknown: {
      label: "Unknown",
      className: "status-unknown",
      flowClass: "is-unknown",
      cardClass: "card-unknown",
    },
  };

  const XP_KEY_DESCRIPTIONS = {
    free_roam_report_limit: "Free-roam XP reporting distance limit in km (1000 across all mods)",
    exp_cargo_delivery: "Base XP per km for cargo deliveries",
    exp_free_roam: "XP per km while driving without a trailer",
    exp_road_discovery: "XP per km for discovering new roads",
    exp_park_bonus: "Single-trailer manual easy parking bonus (capped at 10X on 100X/1000X)",
    exp_park_bonus_medium: "Single-trailer manual medium parking bonus (capped at 10X on 100X/1000X)",
    exp_park_bonus_hard: "Single-trailer manual hard parking bonus (capped at 10X on 100X/1000X)",
    exp_park_double_bonus: "Double-trailer manual easy parking bonus (capped at 10X on 100X/1000X)",
    exp_park_double_bonus_medium: "Double-trailer manual medium parking bonus (capped at 10X on 100X/1000X)",
    exp_park_double_bonus_hard: "Double-trailer manual hard parking bonus (capped at 10X on 100X/1000X)",
    exp_park_load_bonus: "Manual parking bonus during cargo loading (capped at 10X on 100X/1000X)",
    exp_damaged_cargo: "Fixed XP penalty per 1% cargo damage (divided by multiplier, 10X cap)",
    exp_damaged_cargo_factor: "Percentage XP penalty per 1% cargo damage (divided by multiplier)",
    exp_satisfaction: "Base Bus/Coach XP per satisfaction point above 50% (vanilla: 1.0)",
    exp_satisfaction_factor: "Distance scaling factor for Bus/Coach XP above 50% satisfaction (vanilla: 0.01)",
  };

  const state = {
    report: null,
    loading: false,
    error: null,
    filterStatus: "all",
    searchQuery: "",
    viewMode: loadSavedViewMode(),
    defaultLocalRepo: "",
    defaultGameDir: "",
    defaultExtractorDir: "",
    scsUploaderPath: "",
    steamcmdPath: "",
    configIds: [],
    initialSteamUser: "penu01",
    activeDrawerModId: null,
    updateDrawerOpen: false,
    updatePreview: null,
    selectedModFolders: new Set(),
    updateBusy: false,
    uploadDrawerOpen: false,
    uploadPreview: null,
    selectedUploadFolders: new Set(),
    uploadBusy: false,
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
    openUpdatePanelBtn: document.getElementById("openUpdatePanelBtn"),
    openUploadPanelBtn: document.getElementById("openUploadPanelBtn"),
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

    updateDrawerBackdrop: document.getElementById("updateDrawerBackdrop"),
    updateDrawer: document.getElementById("updateDrawer"),
    updateDrawerCloseBtn: document.getElementById("updateDrawerCloseBtn"),
    updateTargetTag: document.getElementById("updateTargetTag"),
    updateErrorBanner: document.getElementById("updateErrorBanner"),
    updateErrorMessage: document.getElementById("updateErrorMessage"),
    gameDirInput: document.getElementById("gameDirInput"),
    extractorDirInput: document.getElementById("extractorDirInput"),
    extractBtn: document.getElementById("extractBtn"),
    extractResultBox: document.getElementById("extractResultBox"),
    diffBtn: document.getElementById("diffBtn"),
    diffContainer: document.getElementById("diffContainer"),
    applyResultSection: document.getElementById("applyResultSection"),
    applyResultTitle: document.getElementById("applyResultTitle"),
    applyResultBox: document.getElementById("applyResultBox"),
    selectedModsCounter: document.getElementById("selectedModsCounter"),
    updateFooterActions: document.getElementById("updateFooterActions"),
    dryRunBtn: document.getElementById("dryRunBtn"),
    applyUpdateBtn: document.getElementById("applyUpdateBtn"),
    updateConfirmBar: document.getElementById("updateConfirmBar"),
    updateConfirmText: document.getElementById("updateConfirmText"),
    cancelApplyBtn: document.getElementById("cancelApplyBtn"),
    confirmApplyBtn: document.getElementById("confirmApplyBtn"),

    uploadDrawerBackdrop: document.getElementById("uploadDrawerBackdrop"),
    uploadDrawer: document.getElementById("uploadDrawer"),
    uploadDrawerCloseBtn: document.getElementById("uploadDrawerCloseBtn"),
    uploadTargetTag: document.getElementById("uploadTargetTag"),
    uploadErrorBanner: document.getElementById("uploadErrorBanner"),
    uploadErrorMessage: document.getElementById("uploadErrorMessage"),
    scsToolStatus: document.getElementById("scsToolStatus"),
    steamcmdToolStatus: document.getElementById("steamcmdToolStatus"),
    steamLoginInput: document.getElementById("steamLoginInput"),
    steamcmdPathInput: document.getElementById("steamcmdPathInput"),
    changenoteInput: document.getElementById("changenoteInput"),
    copyChangenoteBtn: document.getElementById("copyChangenoteBtn"),
    uploadIncludePreview: document.getElementById("uploadIncludePreview"),
    uploadPreviewBtn: document.getElementById("uploadPreviewBtn"),
    uploadPlanContainer: document.getElementById("uploadPlanContainer"),
    uploadResultSection: document.getElementById("uploadResultSection"),
    uploadResultTitle: document.getElementById("uploadResultTitle"),
    uploadResultBox: document.getElementById("uploadResultBox"),
    selectedUploadModsCounter: document.getElementById("selectedUploadModsCounter"),
    uploadFooterActions: document.getElementById("uploadFooterActions"),
    launchScsBtn: document.getElementById("launchScsBtn"),
    uploadSteamcmdBtn: document.getElementById("uploadSteamcmdBtn"),
    uploadConfirmBar: document.getElementById("uploadConfirmBar"),
    uploadConfirmText: document.getElementById("uploadConfirmText"),
    cancelUploadBtn: document.getElementById("cancelUploadBtn"),
    confirmUploadBtn: document.getElementById("confirmUploadBtn"),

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

  function loadStorageValue(key) {
    try {
      const value = window.localStorage.getItem(key);
      return typeof value === "string" ? value.trim() : "";
    } catch (_) {
      return "";
    }
  }

  function saveStorageValue(key, value) {
    try {
      const trimmed = String(value || "").trim();
      if (trimmed) {
        window.localStorage.setItem(key, trimmed);
      } else {
        window.localStorage.removeItem(key);
      }
    } catch (_) {
      // Ignore storage errors
    }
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
          `Copied Workshop ID: ${state.activeDrawerModId}`
        );
      }
    });

    // Stage 2 Update Panel
    el.openUpdatePanelBtn.addEventListener("click", () => openUpdateDrawer(el.openUpdatePanelBtn));
    el.updateDrawerCloseBtn.addEventListener("click", closeUpdateDrawer);
    el.updateDrawerBackdrop.addEventListener("click", closeUpdateDrawer);
    el.extractBtn.addEventListener("click", runExtract);
    el.diffBtn.addEventListener("click", runDiff);
    el.dryRunBtn.addEventListener("click", () => runApplyUpdates(true));
    el.applyUpdateBtn.addEventListener("click", showApplyConfirmation);
    el.cancelApplyBtn.addEventListener("click", hideApplyConfirmation);
    el.confirmApplyBtn.addEventListener("click", () => runApplyUpdates(false));

    el.diffContainer.addEventListener("change", (event) => {
      const cb = event.target.closest("input[data-diff-folder]");
      if (!cb) return;
      const folder = cb.dataset.diffFolder;
      if (cb.checked) {
        state.selectedModFolders.add(folder);
      } else {
        state.selectedModFolders.delete(folder);
      }
      hideApplyConfirmation();
      updateSelectedModsUI();
    });

    el.diffContainer.addEventListener("click", (event) => {
      const selectAllBtn = event.target.closest("[data-diff-select-all]");
      if (selectAllBtn && state.updatePreview) {
        state.updatePreview.mods.forEach((m) => state.selectedModFolders.add(m.folder_name));
        syncDiffCheckboxes();
        hideApplyConfirmation();
        updateSelectedModsUI();
        return;
      }
      const clearAllBtn = event.target.closest("[data-diff-clear-all]");
      if (clearAllBtn) {
        state.selectedModFolders.clear();
        syncDiffCheckboxes();
        hideApplyConfirmation();
        updateSelectedModsUI();
      }
    });

    // Stage 3 Workshop Upload Panel
    el.openUploadPanelBtn.addEventListener("click", () => openUploadDrawer(el.openUploadPanelBtn));
    el.uploadDrawerCloseBtn.addEventListener("click", closeUploadDrawer);
    el.uploadDrawerBackdrop.addEventListener("click", closeUploadDrawer);
    el.uploadPreviewBtn.addEventListener("click", runUploadPreview);
    el.launchScsBtn.addEventListener("click", runLaunchScsUploader);
    el.uploadSteamcmdBtn.addEventListener("click", showUploadConfirmation);
    el.cancelUploadBtn.addEventListener("click", hideUploadConfirmation);
    el.confirmUploadBtn.addEventListener("click", runSteamcmdUpload);
    el.steamcmdPathInput.addEventListener("input", () => {
      saveStorageValue(STEAMCMD_PATH_STORAGE_KEY, el.steamcmdPathInput.value);
      updateUploadToolStatusUI();
    });
    el.steamLoginInput.addEventListener("input", () => {
      saveStorageValue(STEAM_LOGIN_STORAGE_KEY, el.steamLoginInput.value);
    });
    if (el.uploadIncludePreview) {
      el.uploadIncludePreview.addEventListener("change", () => {
        if (state.uploadPreview && !state.uploadBusy) {
          runUploadPreview();
        }
      });
    }
    el.copyChangenoteBtn.addEventListener("click", () => {
      const note = el.changenoteInput.value.trim();
      if (note) copyText(note, "Copied changenote.");
    });

    el.uploadPlanContainer.addEventListener("change", (event) => {
      const cb = event.target.closest("input[data-upload-folder]");
      if (!cb) return;
      const folder = cb.dataset.uploadFolder;
      if (cb.checked) {
        state.selectedUploadFolders.add(folder);
      } else {
        state.selectedUploadFolders.delete(folder);
      }
      hideUploadConfirmation();
      updateSelectedUploadUI();
    });

    el.uploadPlanContainer.addEventListener("click", (event) => {
      const selectAllBtn = event.target.closest("[data-upload-select-all]");
      if (selectAllBtn && state.uploadPreview) {
        state.uploadPreview.mods.forEach((m) => state.selectedUploadFolders.add(m.folder_name));
        syncUploadCheckboxes();
        hideUploadConfirmation();
        updateSelectedUploadUI();
        return;
      }
      const clearAllBtn = event.target.closest("[data-upload-clear-all]");
      if (clearAllBtn) {
        state.selectedUploadFolders.clear();
        syncUploadCheckboxes();
        hideUploadConfirmation();
        updateSelectedUploadUI();
        return;
      }
      const copyPathBtn = event.target.closest("[data-copy-upload-path]");
      if (copyPathBtn) {
        const mod = findUploadMod(copyPathBtn.dataset.copyUploadPath);
        if (mod) copyText(mod.content_folder, `Copied path for ${mod.folder_name}`);
        return;
      }
      const copyDescBtn = event.target.closest("[data-copy-upload-desc]");
      if (copyDescBtn) {
        const mod = findUploadMod(copyDescBtn.dataset.copyUploadDesc);
        if (mod) copyText(mod.updated_description, `Copied Steam description for ${mod.folder_name}`);
        return;
      }
      const copyVdfBtn = event.target.closest("[data-copy-upload-vdf]");
      if (copyVdfBtn) {
        const mod = findUploadMod(copyVdfBtn.dataset.copyUploadVdf);
        if (mod) copyText(mod.vdf_content, `Copied VDF for ${mod.folder_name}`);
        return;
      }
      const copyIdBtn = event.target.closest("[data-copy-id]");
      if (copyIdBtn) {
        copyText(copyIdBtn.dataset.copyId, `Copied Workshop ID: ${copyIdBtn.dataset.copyId}`);
      }
    });

    // Global Keyboard Shortcuts: Esc, "/", "r"
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        if (state.uploadDrawerOpen) {
          event.preventDefault();
          closeUploadDrawer();
          return;
        }
        if (state.updateDrawerOpen) {
          event.preventDefault();
          closeUpdateDrawer();
          return;
        }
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
          `Copied Workshop ID: ${copyBtn.dataset.copyId}`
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
          `Copied Workshop ID: ${copyBtn.dataset.copyId}`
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

      if (typeof config.game_dir === "string" && config.game_dir.trim().length > 0) {
        state.defaultGameDir = config.game_dir.trim();
        el.gameDirInput.value = state.defaultGameDir;
      }

      if (
        typeof config.extractor_dir === "string" &&
        config.extractor_dir.trim().length > 0
      ) {
        state.defaultExtractorDir = config.extractor_dir.trim();
        el.extractorDirInput.value = state.defaultExtractorDir;
      }

      state.scsUploaderPath =
        typeof config.scs_uploader_path === "string"
          ? config.scs_uploader_path.trim()
          : "";
      const configSteamcmdPath =
        typeof config.steamcmd_path === "string"
          ? config.steamcmd_path.trim()
          : "";
      const savedSteamcmdPath = loadStorageValue(STEAMCMD_PATH_STORAGE_KEY);
      const savedSteamLogin = loadStorageValue(STEAM_LOGIN_STORAGE_KEY);

      state.steamcmdPath = savedSteamcmdPath || configSteamcmdPath;
      el.steamLoginInput.value = savedSteamLogin || steamUser;
      el.steamcmdPathInput.value = state.steamcmdPath;
      updateUploadToolStatusUI();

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
          `Server error (HTTP ${response.status})`;
        throw new Error(message);
      }

      state.report = payload;
      renderAll();

      const nowStr = new Date().toLocaleTimeString("en-US", {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
        hour12: false,
      });
      el.lastSyncInfo.textContent = `Last check: ${nowStr}`;

      if (state.activeDrawerModId !== null) {
        openDrawerByModId(state.activeDrawerModId);
      }
    } catch (err) {
      state.error = err instanceof Error ? err.message : String(err);
      showError(state.error);
      el.versionStatusDot.className = "status-dot is-error";
      if (!state.report) {
        el.gameVersionShort.textContent = "ETS2 —";
        el.gameVersionMeta.textContent = "Connection failed";
        el.contentArea.innerHTML = renderEmptyStateHtml(
          "Unable to load data",
          "Review the error message above and try again.",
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
      ? "Checking..."
      : "Check Now";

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
      ? `ETS2 ${gv.raw} (${gv.source}) · Fetched: ${fetchedAtText}`
      : `ETS2 ${gv.raw} (${gv.source})`;

    if (el.updateTargetTag) {
      el.updateTargetTag.textContent = `Target: ${gv.raw || shortVer}`;
    }
    if (el.uploadTargetTag) {
      el.uploadTargetTag.textContent = `Target: ${gv.raw || shortVer}`;
    }
    if (el.changenoteInput && !el.changenoteInput.value.trim()) {
      el.changenoteInput.value = `Updated for ETS2 ${gv.raw || shortVer}`;
    }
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

    el.kpiTotalSub.textContent = report.steam_user || "ID list";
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
        ? `${allMods.length} ${allMods.length === 1 ? "mod" : "mods"}`
        : `${filtered.length} / ${allMods.length} mods`;

    if (allMods.length === 0) {
      el.contentArea.innerHTML = renderEmptyStateHtml(
        "No mods found",
        "No ETS2 Workshop items were returned for this Steam profile or ID list.",
        false
      );
      return;
    }

    if (filtered.length === 0) {
      el.contentArea.innerHTML = renderEmptyStateHtml(
        "No matching mods",
        "No mods match your current search query or status filter.",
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

        const localInfo = getLocalVersionInfo(lm, gv, item.status);
        const localVerHtml = localInfo.version
          ? `<span class="local-ver-sub ${localInfo.isReady ? "is-ready" : ""}">${escapeHtml(
              localInfo.isReady ? `Local ${localInfo.version} · Ready` : `Local ${localInfo.version}`
            )}</span>`
          : "";

        const localHtml = lm
          ? `<div class="local-cell" title="${escapeHtml(lm.path || lm.folder_name)}">
               <span class="local-badge is-matched">
                 ${iconFolder()}
                 <span>${escapeHtml(lm.folder_name)}</span>
               </span>
               ${localVerHtml}
             </div>`
          : `<span class="local-badge is-none">—</span>`;

        const modVerHtml = wm.mod_version
          ? `<span class="mod-sub-meta">v${escapeHtml(wm.mod_version.replace(/^v/i, ""))}</span>`
          : "";

        return `
          <tr tabindex="0" data-mod-id="${escapeHtml(wm.published_file_id)}">
            <td>
              <div class="mod-title-cell">
                <span class="mod-title-text">${escapeHtml(wm.title || "Untitled Mod")}</span>
                ${modVerHtml}
              </div>
            </td>
            <td>
              <button
                type="button"
                class="id-pill"
                data-copy-id="${escapeHtml(wm.published_file_id)}"
                title="Copy Workshop ID"
              >
                <span>${escapeHtml(wm.published_file_id)}</span>
                ${iconCopy()}
              </button>
            </td>
            <td>
              <span class="version-flow ${statusInfo.flowClass}" title="Supported Version → Current ETS2 Version">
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
                <button type="button" class="action-btn" data-mod-id="${escapeHtml(wm.published_file_id)}">Details</button>
                <a
                  class="action-btn"
                  href="${escapeHtml(safeWorkshopUrl(wm))}"
                  target="_blank"
                  rel="noopener noreferrer"
                >Workshop ↗</a>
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
              <th>Mod Name</th>
              <th>Workshop ID</th>
              <th>Version</th>
              <th>Local Repo</th>
              <th>Last Updated</th>
              <th>Status</th>
              <th>Actions</th>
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

        const localInfo = getLocalVersionInfo(lm, gv, item.status);
        const cardLocalVerHtml = localInfo.version
          ? `<span class="local-ver-sub ${localInfo.isReady ? "is-ready" : ""}">${escapeHtml(
              localInfo.isReady ? `Local ${localInfo.version} · Ready` : `Local ${localInfo.version}`
            )}</span>`
          : "";

        return `
          <article class="mod-card ${statusInfo.cardClass}" tabindex="0" data-mod-id="${escapeHtml(wm.published_file_id)}">
            <div class="card-top">
              <h3 class="card-title">${escapeHtml(wm.title || "Untitled Mod")}</h3>
              <span class="status-badge ${statusInfo.className}">${escapeHtml(statusInfo.label)}</span>
            </div>

            <div class="card-meta-row">
              <button
                type="button"
                class="id-pill"
                data-copy-id="${escapeHtml(wm.published_file_id)}"
                title="Copy Workshop ID"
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
                <span class="card-detail-label">Local Repo</span>
                <span class="card-detail-value" title="${escapeHtml(lm ? lm.path || lm.folder_name : "No match")}">
                  ${lm ? escapeHtml(lm.folder_name) : "—"}
                </span>
                ${cardLocalVerHtml}
              </div>
              <div class="card-detail-item">
                <span class="card-detail-label">Last Updated</span>
                <span class="card-detail-value" title="${escapeHtml(updated.date)}">
                  ${escapeHtml(updated.relative || updated.date)}
                </span>
              </div>
            </div>

            <div class="card-footer">
              <span class="date-main">${escapeHtml(updated.date)}</span>
              <div class="row-actions">
                <button type="button" class="action-btn" data-mod-id="${escapeHtml(wm.published_file_id)}">Details</button>
                <a
                  class="action-btn"
                  href="${escapeHtml(safeWorkshopUrl(wm))}"
                  target="_blank"
                  rel="noopener noreferrer"
                >Workshop ↗</a>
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
              <th>Mod Name</th>
              <th>Workshop ID</th>
              <th>Version</th>
              <th>Local Repo</th>
              <th>Last Updated</th>
              <th>Status</th>
              <th>Actions</th>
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
            ? `<button type="button" class="btn btn-secondary btn-sm" data-reset-filters="true">Clear Filters</button>`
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

    el.drawerTitle.textContent = wm.title || "Untitled Mod";
    el.drawerWorkshopLink.href = safeWorkshopUrl(wm);

    el.drawerHeaderMeta.innerHTML = `
      <span class="status-badge ${statusInfo.className}">${escapeHtml(statusInfo.label)}</span>
      <button
        type="button"
        class="id-pill"
        data-copy-id="${escapeHtml(wm.published_file_id)}"
        title="Copy Workshop ID"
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
        : "Not specified";

    const tagsHtml =
      Array.isArray(wm.tags) && wm.tags.length > 0
        ? `<div class="tag-list">${wm.tags
            .map((tag) => `<span class="tag-pill">${escapeHtml(tag)}</span>`)
            .join("")}</div>`
        : `<p class="drawer-muted-note">No tags.</p>`;

    const localSectionHtml = lm
      ? `
        <dl class="drawer-dl">
          <div class="drawer-dl-item">
            <dt>Folder Name</dt>
            <dd class="drawer-kv-value">${escapeHtml(lm.folder_name)}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Local Mod Version</dt>
            <dd class="drawer-kv-value">${escapeHtml(lm.mod_version || "Not specified")}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Display / Package Name</dt>
            <dd class="drawer-kv-value">${escapeHtml(lm.display_name || lm.package_name || "—")}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Local Compatible Versions</dt>
            <dd class="drawer-kv-value">${escapeHtml(
              lm.compatible_versions && lm.compatible_versions.length > 0
                ? lm.compatible_versions.join(", ")
                : "Not specified"
            )}</dd>
          </div>
          <div class="drawer-dl-item full-span">
            <dt>Local Folder Path</dt>
            <dd class="drawer-kv-value">${escapeHtml(lm.path || "—")}</dd>
          </div>
        </dl>
      `
      : `<p class="drawer-muted-note">No matching mod folder found in the local repository.</p>`;

    const cleanDescription =
      wm.description && wm.description.trim().length > 0
        ? formatWorkshopDescription(wm.description)
        : "No Steam Workshop description available for this mod.";

    el.drawerBody.innerHTML = `
      <section class="drawer-section">
        <h3 class="drawer-section-title">Comparison Result</h3>
        <div class="drawer-reason-callout ${statusInfo.className}">
          ${escapeHtml(item.reason || "No comparison details available.")}
        </div>
      </section>

      <section class="drawer-section">
        <h3 class="drawer-section-title">Workshop Metadata</h3>
        <dl class="drawer-dl">
          <div class="drawer-dl-item">
            <dt>Supported Versions</dt>
            <dd class="drawer-kv-value">${escapeHtml(allSupported)}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Current ETS2 Version</dt>
            <dd class="drawer-kv-value">${escapeHtml(gv.raw || targetLabel)} (${escapeHtml(gv.source || "API")})</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Mod Version</dt>
            <dd class="drawer-kv-value">${escapeHtml(wm.mod_version || "Not specified")}</dd>
          </div>
          <div class="drawer-dl-item">
            <dt>Last Updated</dt>
            <dd class="drawer-kv-value">${escapeHtml(updated.full)}${updated.relative ? ` (${escapeHtml(updated.relative)})` : ""}</dd>
          </div>
        </dl>
      </section>

      <section class="drawer-section">
        <h3 class="drawer-section-title">Local Repository Match</h3>
        ${localSectionHtml}
      </section>

      <section class="drawer-section">
        <h3 class="drawer-section-title">Tags</h3>
        ${tagsHtml}
      </section>

      <section class="drawer-section">
        <h3 class="drawer-section-title">Steam Workshop Description</h3>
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
  // Stage 2: Local Update & Diff Drawer
  // =========================================================================

  function openUpdateDrawer(triggerElement) {
    if (state.activeDrawerModId !== null) {
      closeDrawer();
    }
    if (state.uploadDrawerOpen) {
      closeUploadDrawer();
    }
    state.lastFocusedElement = triggerElement || document.activeElement;
    state.updateDrawerOpen = true;
    hideUpdateError();
    hideApplyConfirmation();

    if (state.report && state.report.game_version) {
      el.updateTargetTag.textContent = `Target: ${state.report.game_version.raw || formatShortGameVersion(state.report.game_version)}`;
    }

    el.updateDrawerBackdrop.classList.remove("hidden");
    el.updateDrawer.classList.remove("hidden");
    document.body.classList.add("drawer-open");

    requestAnimationFrame(() => {
      el.updateDrawerBackdrop.classList.add("is-open");
      el.updateDrawer.classList.add("is-open");
      el.updateDrawerCloseBtn.focus();
    });
  }

  function closeUpdateDrawer() {
    state.updateDrawerOpen = false;
    hideApplyConfirmation();
    el.updateDrawerBackdrop.classList.remove("is-open");
    el.updateDrawer.classList.remove("is-open");
    document.body.classList.remove("drawer-open");

    const focusTarget = state.lastFocusedElement;
    state.lastFocusedElement = null;

    window.setTimeout(() => {
      if (!state.updateDrawerOpen) {
        el.updateDrawerBackdrop.classList.add("hidden");
        el.updateDrawer.classList.add("hidden");
        if (focusTarget && typeof focusTarget.focus === "function" && document.contains(focusTarget)) {
          focusTarget.focus();
        }
      }
    }, 200);
  }

  function showUpdateError(message) {
    el.updateErrorMessage.textContent = message;
    el.updateErrorBanner.classList.remove("hidden");
  }

  function hideUpdateError() {
    el.updateErrorBanner.classList.add("hidden");
    el.updateErrorMessage.textContent = "";
  }

  function setStage2Busy(isBusy, activeBtn) {
    state.updateBusy = isBusy;
    [el.extractBtn, el.diffBtn, el.dryRunBtn, el.applyUpdateBtn, el.confirmApplyBtn].forEach((btn) => {
      btn.disabled = isBusy;
      btn.classList.toggle("is-loading", isBusy && btn === activeBtn);
    });
    if (!isBusy) {
      updateSelectedModsUI();
    }
  }

  async function postJson(url, body) {
    const response = await fetch(url, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Accept: "application/json",
      },
      body: JSON.stringify(body),
    });
    const payload = await response.json().catch(() => ({}));
    if (!response.ok) {
      const msg =
        (payload && typeof payload.error === "string" && payload.error) ||
        `Server error (HTTP ${response.status})`;
      throw new Error(msg);
    }
    return payload;
  }

  async function runExtract() {
    if (state.updateBusy) return;
    hideUpdateError();
    setStage2Busy(true, el.extractBtn);

    const labelEl = el.extractBtn.querySelector(".btn-label");
    const startedAt = Date.now();
    labelEl.textContent = "Extracting... (0s)";
    const timerId = window.setInterval(() => {
      const elapsedSec = Math.floor((Date.now() - startedAt) / 1000);
      labelEl.textContent = `Extracting... (${elapsedSec}s)`;
    }, 1000);

    const payload = {};
    const gameDir = el.gameDirInput.value.trim();
    const extractorDir = el.extractorDirInput.value.trim();
    const localRepo = el.localRepoInput.value.trim();
    if (gameDir) payload.game_dir = gameDir;
    if (extractorDir) payload.extractor_dir = extractorDir;
    if (localRepo) payload.local_repo = localRepo;

    try {
      const result = await postJson("/api/extract", payload);
      const backupText = result.backup_updated
        ? "def.scs backup updated"
        : "def.scs backup already up to date";
      const bytesText = Number.isFinite(result.extracted_bytes)
        ? `${result.extracted_bytes.toLocaleString("en-US")} bytes`
        : "—";

      el.extractResultBox.innerHTML = `
        <div class="step-result-meta">
          <strong>Extraction complete</strong>
          <span>${escapeHtml(backupText)}</span>
          <span>economy_data.sii: ${escapeHtml(bytesText)}</span>
        </div>
        <div class="step-result-path">${escapeHtml(result.extracted_economy_path || "")}</div>
      `;
      el.extractResultBox.classList.remove("hidden");
      showToast("def.scs extracted successfully.", "success");
    } catch (err) {
      showUpdateError(err instanceof Error ? err.message : String(err));
    } finally {
      window.clearInterval(timerId);
      labelEl.textContent = "Extract def.scs";
      setStage2Busy(false, null);
    }
  }

  async function fetchDiffPreviewData() {
    const payload = {};
    const localRepo = el.localRepoInput.value.trim();
    const extractorDir = el.extractorDirInput.value.trim();
    if (localRepo) payload.local_repo = localRepo;
    if (extractorDir) payload.extractor_dir = extractorDir;
    if (state.report && state.report.game_version && state.report.game_version.raw) {
      payload.target_version = state.report.game_version.raw;
    }

    const preview = await postJson("/api/diff", payload);
    if (Array.isArray(preview.mods)) {
      preview.mods = sortDiffModsNaturally(preview.mods);
    }
    state.updatePreview = preview;
    state.selectedModFolders = new Set(
      (preview.mods || []).filter((m) => m.needs_update).map((m) => m.folder_name)
    );
    if (state.selectedModFolders.size === 0 && Array.isArray(preview.mods)) {
      preview.mods.forEach((m) => state.selectedModFolders.add(m.folder_name));
    }
    if (preview.target_version) {
      el.updateTargetTag.textContent = `Target: ${preview.target_version}`;
    }
    renderDiffPreview(preview);
    updateSelectedModsUI();
  }

  async function runDiff() {
    if (state.updateBusy) return;
    hideUpdateError();
    hideApplyConfirmation();
    setStage2Busy(true, el.diffBtn);

    const labelEl = el.diffBtn.querySelector(".btn-label");
    labelEl.textContent = "Comparing...";

    try {
      await fetchDiffPreviewData();
    } catch (err) {
      showUpdateError(err instanceof Error ? err.message : String(err));
    } finally {
      labelEl.textContent = "Compare Diff";
      setStage2Busy(false, null);
    }
  }

  function sortDiffModsNaturally(mods) {
    return [...mods].sort((a, b) => {
      const na = extractMultiplierNumber(a.folder_name);
      const nb = extractMultiplierNumber(b.folder_name);
      if (na !== null && nb !== null && na !== nb) {
        return na - nb;
      }
      return String(a.folder_name || "").localeCompare(String(b.folder_name || ""), "en", {
        numeric: true,
        sensitivity: "base",
      });
    });
  }

  function extractMultiplierNumber(folderName) {
    const match = String(folderName || "").match(/(\d+)x\b/i) || String(folderName || "").match(/(\d+)/);
    return match ? parseInt(match[1], 10) : null;
  }

  function extractVersionFromDescLine(line) {
    const match = String(line || "").match(/ETS2\s+([0-9]+(?:\.[0-9]+)+(?:[a-z0-9._-]*)?)/i);
    return match ? match[1] : null;
  }

  function renderVanillaChangesTableHtml(vanillaChanges) {
    if (!Array.isArray(vanillaChanges) || vanillaChanges.length === 0) {
      return `<p class="drawer-muted-note">No vanilla economy_data.sii changes.</p>`;
    }

    return `
      <table class="diff-table">
        <thead>
          <tr>
            <th>Kind</th>
            <th>Key</th>
            <th>Old → New</th>
          </tr>
        </thead>
        <tbody>
          ${vanillaChanges
            .map((ch) => {
              const kindLabel =
                ch.kind === "added"
                  ? "+ Added"
                  : ch.kind === "removed"
                    ? "- Removed"
                    : "~ Changed";
              const kindClass =
                ch.kind === "added"
                  ? "diff-kind-added"
                  : ch.kind === "removed"
                    ? "diff-kind-removed"
                    : "diff-kind-changed";
              const valHtml =
                ch.kind === "added"
                  ? `<span class="diff-new-val">${escapeHtml(ch.new_value ?? "")}</span>`
                  : ch.kind === "removed"
                    ? `<span class="diff-old-val">${escapeHtml(ch.old_value ?? "")}</span>`
                    : `<span class="diff-old-val">${escapeHtml(ch.old_value ?? "")}</span> → <span class="diff-new-val">${escapeHtml(ch.new_value ?? "")}</span>`;
              return `
                <tr>
                  <td><span class="diff-kind ${kindClass}">${kindLabel}</span></td>
                  <td>${escapeHtml(ch.key)}</td>
                  <td>${valHtml}</td>
                </tr>
              `;
            })
            .join("")}
        </tbody>
      </table>
    `;
  }

  function summarizeVanillaKinds(changes) {
    let added = 0;
    let changed = 0;
    let removed = 0;
    changes.forEach((ch) => {
      if (ch.kind === "added") added += 1;
      else if (ch.kind === "removed") removed += 1;
      else changed += 1;
    });
    const parts = [];
    if (added > 0) parts.push(`+${added} added`);
    if (changed > 0) parts.push(`~${changed} changed`);
    if (removed > 0) parts.push(`-${removed} removed`);
    return parts.join(" · ");
  }

  function renderDiffPreview(preview) {
    const mods = Array.isArray(preview.mods) ? preview.mods : [];
    if (mods.length === 0) {
      el.diffContainer.innerHTML = `<p class="drawer-muted-note">No updatable ETS2 mods found in the local repository.</p>`;
      return;
    }

    const firstVanilla = Array.isArray(mods[0].vanilla_changes) ? mods[0].vanilla_changes : [];
    const firstSig = JSON.stringify(firstVanilla);
    const hasSharedVanilla =
      mods.length > 1 &&
      firstVanilla.length > 0 &&
      mods.every((m) => JSON.stringify(m.vanilla_changes || []) === firstSig);

    const sharedVanillaHtml = hasSharedVanilla
      ? `
        <details class="shared-vanilla-details" open>
          <summary class="shared-vanilla-summary">
            <span>Shared Vanilla Changes (${firstVanilla.length})</span>
            <span class="shared-vanilla-counts">${escapeHtml(summarizeVanillaKinds(firstVanilla))}</span>
          </summary>
          <div class="shared-vanilla-body">
            ${renderVanillaChangesTableHtml(firstVanilla)}
          </div>
        </details>
      `
      : "";

    const itemsHtml = mods
      .map((mod) => {
        const checked = state.selectedModFolders.has(mod.folder_name) ? "checked" : "";
        const vanillaChanges = Array.isArray(mod.vanilla_changes) ? mod.vanilla_changes : [];
        const xpOverrides = Array.isArray(mod.preserved_xp_overrides) ? mod.preserved_xp_overrides : [];
        const busXpOverrides = Array.isArray(mod.bus_xp_overrides) ? mod.bus_xp_overrides : [];
        const busVanillaChanges = Array.isArray(mod.bus_vanilla_changes) ? mod.bus_vanilla_changes : [];
        const busStatus = mod.bus_economy_status || "unavailable";
        const newXpKeys = Array.isArray(mod.new_vanilla_xp_keys) ? mod.new_vanilla_xp_keys : [];
        const descChange = mod.description_change || null;

        const statusBadge = mod.needs_update
          ? `<span class="status-badge status-outdated">Outdated</span>`
          : `<span class="status-badge status-up_to_date">Up to Date</span>`;

        let busBadgeHtml = "";
        if (busStatus === "create") {
          busBadgeHtml = `<span class="bus-badge-inline is-action">New Bus XP</span>`;
        } else if (busStatus === "update") {
          busBadgeHtml = `<span class="bus-badge-inline is-action">Bus Update</span>`;
        } else if (busStatus === "up_to_date") {
          busBadgeHtml = `<span class="bus-badge-inline is-ok">Bus Up to Date</span>`;
        }

        const oldVer = descChange ? extractVersionFromDescLine(descChange.old_line) : null;
        const newVer = descChange ? extractVersionFromDescLine(descChange.new_line) : null;
        const verDeltaHtml =
          oldVer && newVer
            ? `<span class="diff-ver-delta">${escapeHtml(oldVer)} → ${escapeHtml(newVer)}</span>`
            : "";

        const cargoXp = xpOverrides.find((xp) => xp.key === "exp_cargo_delivery");
        const cargoXpHtml = cargoXp
          ? `<span class="diff-xp-cargo">Cargo XP: ${escapeHtml(cargoXp.mod_value)}</span>`
          : `<span>${xpOverrides.length} XP</span>`;

        const rowStatsParts = [verDeltaHtml, cargoXpHtml].filter(Boolean).join("<span>·</span>");

        const perModVanillaHtml = !hasSharedVanilla
          ? `
            <div>
              <h4 class="diff-subhead">Vanilla economy_data.sii Changes (${vanillaChanges.length})</h4>
              ${renderVanillaChangesTableHtml(vanillaChanges)}
            </div>
          `
          : "";

        const busVanillaHtml =
          busVanillaChanges.length > 0
            ? `
              <div>
                <h4 class="diff-subhead">Vanilla bus_economy_data.sii Changes (${busVanillaChanges.length})</h4>
                ${renderVanillaChangesTableHtml(busVanillaChanges)}
              </div>
            `
            : "";

        const descHtml = descChange
          ? `
            <div>
              <h4 class="diff-subhead">description.txt Version Line</h4>
              <div class="diff-desc-line">
                <span class="diff-desc-old">- ${escapeHtml(descChange.old_line)}</span>
                <span class="diff-desc-new">+ ${escapeHtml(descChange.new_line)}</span>
              </div>
            </div>
          `
          : "";

        const newXpWarnHtml =
          newXpKeys.length > 0
            ? `<div class="diff-xp-warning">New vanilla XP keys detected (manual review recommended): ${escapeHtml(newXpKeys.join(", "))}</div>`
            : "";

        const xpTableHtml =
          xpOverrides.length > 0
            ? `
              <div>
                <h4 class="diff-subhead">Truck XP Values (${xpOverrides.length})</h4>
                <table class="diff-table">
                  <thead>
                    <tr>
                      <th>Key</th>
                      <th>Vanilla → Mod</th>
                    </tr>
                  </thead>
                  <tbody>
                    ${xpOverrides
                      .map((xp) => {
                        const desc = XP_KEY_DESCRIPTIONS[xp.key] || "";
                        return `
                        <tr>
                          <td>
                            <div class="xp-key-name">${escapeHtml(xp.key)}</div>
                            ${desc ? `<div class="xp-key-desc">${escapeHtml(desc)}</div>` : ""}
                          </td>
                          <td><span class="diff-old-val">${escapeHtml(xp.vanilla_value)}</span> → <span class="diff-new-val">${escapeHtml(xp.mod_value)}</span></td>
                        </tr>
                      `;
                      })
                      .join("")}
                  </tbody>
                </table>
              </div>
            `
            : "";

        const busXpTableHtml =
          busXpOverrides.length > 0
            ? `
              <div>
                <h4 class="diff-subhead">Bus XP Values (${busXpOverrides.length})</h4>
                <table class="diff-table">
                  <thead>
                    <tr>
                      <th>Key</th>
                      <th>Vanilla → Mod</th>
                    </tr>
                  </thead>
                  <tbody>
                    ${busXpOverrides
                      .map((xp) => {
                        const desc = XP_KEY_DESCRIPTIONS[xp.key] || "";
                        return `
                        <tr>
                          <td>
                            <div class="xp-key-name">${escapeHtml(xp.key)}</div>
                            ${desc ? `<div class="xp-key-desc">${escapeHtml(desc)}</div>` : ""}
                          </td>
                          <td><span class="diff-old-val">${escapeHtml(xp.vanilla_value)}</span> → <span class="diff-new-val">${escapeHtml(xp.mod_value)}</span></td>
                        </tr>
                      `;
                      })
                      .join("")}
                  </tbody>
                </table>
              </div>
            `
            : "";

        const busPart = busXpOverrides.length > 0 ? ` · Bus XP (${busXpOverrides.length})` : "";
        const summaryLabel = hasSharedVanilla
          ? `Truck XP (${xpOverrides.length})${busPart}${descChange ? " · description.txt" : ""}`
          : `Diff details (${vanillaChanges.length} vanilla · ${xpOverrides.length} Truck XP${busPart})`;

        return `
          <div class="diff-mod-item">
            <div class="diff-mod-row">
              <label class="diff-mod-check">
                <input type="checkbox" data-diff-folder="${escapeHtml(mod.folder_name)}" ${checked} />
                <span>${escapeHtml(mod.folder_name)}</span>
              </label>
              <div class="diff-mod-stats">
                ${rowStatsParts}
                ${busBadgeHtml}
                ${statusBadge}
              </div>
            </div>
            <details class="diff-details">
              <summary>${escapeHtml(summaryLabel)}</summary>
              <div class="diff-details-body">
                ${newXpWarnHtml}
                ${descHtml}
                ${perModVanillaHtml}
                ${busVanillaHtml}
                ${busXpTableHtml}
                ${xpTableHtml}
              </div>
            </details>
          </div>
        `;
      })
      .join("");

    el.diffContainer.innerHTML = `
      ${sharedVanillaHtml}
      <div class="diff-select-bar">
        <span class="result-counter">${mods.length} local ${mods.length === 1 ? "mod" : "mods"} analyzed</span>
        <div class="diff-select-actions">
          <button type="button" class="action-btn" data-diff-select-all="true">Select All</button>
          <button type="button" class="action-btn" data-diff-clear-all="true">Clear</button>
        </div>
      </div>
      <div class="diff-mod-list">${itemsHtml}</div>
    `;
  }

  function syncDiffCheckboxes() {
    el.diffContainer.querySelectorAll("input[data-diff-folder]").forEach((cb) => {
      cb.checked = state.selectedModFolders.has(cb.dataset.diffFolder);
    });
  }

  function updateSelectedModsUI() {
    const total = state.updatePreview && Array.isArray(state.updatePreview.mods)
      ? state.updatePreview.mods.length
      : 0;
    const count = state.selectedModFolders.size;
    el.selectedModsCounter.textContent = total > 0
      ? `${count} / ${total} mods selected`
      : "0 mods selected";

    const canRun = !state.updateBusy && count > 0;
    el.dryRunBtn.disabled = !canRun;
    el.applyUpdateBtn.disabled = !canRun;
  }

  function showApplyConfirmation() {
    const count = state.selectedModFolders.size;
    if (count === 0) return;
    el.updateConfirmText.textContent = `Update ${count} local ${count === 1 ? "mod" : "mods"}?`;
    el.updateFooterActions.classList.add("hidden");
    el.updateConfirmBar.classList.remove("hidden");
    el.confirmApplyBtn.focus();
  }

  function hideApplyConfirmation() {
    el.updateConfirmBar.classList.add("hidden");
    el.updateFooterActions.classList.remove("hidden");
  }

  async function runApplyUpdates(dryRun) {
    if (state.updateBusy || state.selectedModFolders.size === 0) return;
    hideUpdateError();

    const activeBtn = dryRun ? el.dryRunBtn : el.confirmApplyBtn;
    const labelEl = activeBtn.querySelector(".btn-label");
    const origLabel = labelEl.textContent;
    labelEl.textContent = dryRun ? "Previewing..." : "Updating...";
    setStage2Busy(true, activeBtn);

    const payload = {
      mods: Array.from(state.selectedModFolders),
      dry_run: dryRun,
    };
    const localRepo = el.localRepoInput.value.trim();
    const extractorDir = el.extractorDirInput.value.trim();
    if (localRepo) payload.local_repo = localRepo;
    if (extractorDir) payload.extractor_dir = extractorDir;
    if (state.updatePreview && state.updatePreview.target_version) {
      payload.target_version = state.updatePreview.target_version;
    } else if (state.report && state.report.game_version && state.report.game_version.raw) {
      payload.target_version = state.report.game_version.raw;
    }

    try {
      const result = await postJson("/api/update", payload);
      hideApplyConfirmation();
      renderApplyResult(result);

      if (dryRun) {
        showToast(`Dry run complete: ${result.updated_count} mods ready to update.`, "info");
      } else {
        if (result.updated_count === 0 && result.skipped_count > 0) {
          showToast("All selected local mods are already up to date.", "info");
        } else {
          showToast(
            `Updated ${result.updated_count} local ${result.updated_count === 1 ? "mod" : "mods"} successfully.`,
            "success"
          );
        }
        await Promise.allSettled([fetchDiffPreviewData(), fetchReport()]);
      }
    } catch (err) {
      showUpdateError(err instanceof Error ? err.message : String(err));
    } finally {
      labelEl.textContent = origLabel;
      setStage2Busy(false, null);
    }
  }

  function formatOutcomeMessage(outcome, dryRun) {
    if (!outcome || !outcome.updated) {
      return "No changes required";
    }
    const prefix = dryRun ? "Would update" : "Updated";
    const files = [];
    if (outcome.economy_updated) files.push("economy_data.sii");
    if (outcome.bus_economy_updated) files.push("bus_economy_data.sii");
    if (outcome.description_updated) files.push("description.txt");

    if (files.length === 1) {
      return `${prefix} ${files[0]}`;
    }
    if (files.length === 2) {
      return `${prefix} ${files[0]} and ${files[1]}`;
    }
    if (files.length === 3) {
      return `${prefix} ${files[0]}, ${files[1]}, and ${files[2]}`;
    }
    return outcome.message || (dryRun ? "Update planned" : "Updated");
  }

  function renderApplyResult(result) {
    el.applyResultTitle.textContent = result.dry_run
      ? "Preview (Dry Run) Result — No Files Written"
      : "Updates Applied";

    const outcomes = Array.isArray(result.outcomes)
      ? sortDiffModsNaturally(result.outcomes)
      : [];
    const rowsHtml = outcomes
      .map(
        (o) => `
        <div class="outcome-row">
          <div>
            <div class="outcome-name">${escapeHtml(o.folder_name)}</div>
            <div class="outcome-msg">${escapeHtml(formatOutcomeMessage(o, Boolean(result.dry_run)))}</div>
          </div>
          <span class="status-badge ${o.updated ? "status-up_to_date" : "status-unknown"}">
            ${o.updated ? (result.dry_run ? "Planned" : "Updated") : "Skipped"}
          </span>
        </div>
      `
      )
      .join("");

    el.applyResultBox.innerHTML = `
      <div class="step-result">
        <div class="step-result-meta">
          <span>Target: ${escapeHtml(result.target_version || "—")}</span>
          <span>Updated: ${escapeHtml(String(result.updated_count ?? 0))}</span>
          <span>Skipped: ${escapeHtml(String(result.skipped_count ?? 0))}</span>
        </div>
      </div>
      <div class="outcome-list">${rowsHtml}</div>
    `;
    el.applyResultSection.classList.remove("hidden");
    el.applyResultSection.scrollIntoView({ behavior: "smooth", block: "nearest" });
  }

  // =========================================================================
  // Stage 3: Steam Workshop Upload Drawer
  // =========================================================================

  function openUploadDrawer(triggerElement) {
    if (state.activeDrawerModId !== null) {
      closeDrawer();
    }
    if (state.updateDrawerOpen) {
      closeUpdateDrawer();
    }
    state.lastFocusedElement = triggerElement || document.activeElement;
    state.uploadDrawerOpen = true;
    hideUploadError();
    hideUploadConfirmation();

    if (state.report && state.report.game_version) {
      const ver = state.report.game_version.raw || formatShortGameVersion(state.report.game_version);
      el.uploadTargetTag.textContent = `Target: ${ver}`;
      if (!el.changenoteInput.value.trim()) {
        el.changenoteInput.value = `Updated for ETS2 ${ver}`;
      }
    }
    if (!el.steamLoginInput.value.trim()) {
      el.steamLoginInput.value =
        loadStorageValue(STEAM_LOGIN_STORAGE_KEY) || el.steamUserInput.value.trim();
    }
    updateUploadToolStatusUI();

    el.uploadDrawerBackdrop.classList.remove("hidden");
    el.uploadDrawer.classList.remove("hidden");
    document.body.classList.add("drawer-open");

    requestAnimationFrame(() => {
      el.uploadDrawerBackdrop.classList.add("is-open");
      el.uploadDrawer.classList.add("is-open");
      el.uploadDrawerCloseBtn.focus();
    });
  }

  function closeUploadDrawer() {
    state.uploadDrawerOpen = false;
    hideUploadConfirmation();
    el.uploadDrawerBackdrop.classList.remove("is-open");
    el.uploadDrawer.classList.remove("is-open");
    document.body.classList.remove("drawer-open");

    const focusTarget = state.lastFocusedElement;
    state.lastFocusedElement = null;

    window.setTimeout(() => {
      if (!state.uploadDrawerOpen) {
        el.uploadDrawerBackdrop.classList.add("hidden");
        el.uploadDrawer.classList.add("hidden");
        if (focusTarget && typeof focusTarget.focus === "function" && document.contains(focusTarget)) {
          focusTarget.focus();
        }
      }
    }, 200);
  }

  function showUploadError(message) {
    el.uploadErrorMessage.textContent = message;
    el.uploadErrorBanner.classList.remove("hidden");
  }

  function hideUploadError() {
    el.uploadErrorBanner.classList.add("hidden");
    el.uploadErrorMessage.textContent = "";
  }

  function updateUploadToolStatusUI() {
    const hasScs = Boolean(state.scsUploaderPath);
    el.scsToolStatus.textContent = hasScs ? "Installed" : "Not Found";
    el.scsToolStatus.className = `status-badge ${hasScs ? "status-up_to_date" : "status-unknown"}`;
    el.scsToolStatus.title = hasScs ? state.scsUploaderPath : "SCS Workshop Uploader not detected";

    const cmdPath = el.steamcmdPathInput.value.trim() || state.steamcmdPath;
    const hasSteamcmd = Boolean(cmdPath);
    el.steamcmdToolStatus.textContent = hasSteamcmd ? "Installed" : "Not Found";
    el.steamcmdToolStatus.className = `status-badge ${hasSteamcmd ? "status-up_to_date" : "status-unknown"}`;
    el.steamcmdToolStatus.title = hasSteamcmd
      ? cmdPath
      : "SteamCMD not found. Install steamcmd.exe or specify its path above.";

    updateSelectedUploadUI();
  }

  function setStage3Busy(isBusy, activeBtn) {
    state.uploadBusy = isBusy;
    [el.uploadPreviewBtn, el.launchScsBtn, el.uploadSteamcmdBtn, el.confirmUploadBtn].forEach((btn) => {
      btn.disabled = isBusy;
      btn.classList.toggle("is-loading", isBusy && btn === activeBtn);
    });
    if (!isBusy) {
      updateSelectedUploadUI();
    }
  }

  function findUploadMod(folderName) {
    if (!state.uploadPreview || !Array.isArray(state.uploadPreview.mods)) return null;
    return state.uploadPreview.mods.find((m) => m.folder_name === folderName) || null;
  }

  async function runUploadPreview() {
    if (state.uploadBusy) return;
    hideUploadError();
    hideUploadConfirmation();
    setStage3Busy(true, el.uploadPreviewBtn);

    const labelEl = el.uploadPreviewBtn.querySelector(".btn-label");
    labelEl.textContent = "Preparing...";

    const payload = {
      include_preview: Boolean(el.uploadIncludePreview && el.uploadIncludePreview.checked),
    };
    const steamUser = el.steamUserInput.value.trim();
    const steamLogin = el.steamLoginInput.value.trim();
    const localRepo = el.localRepoInput.value.trim();
    const changenote = el.changenoteInput.value.trim();
    const steamcmdPath = el.steamcmdPathInput.value.trim();
    if (steamcmdPath) saveStorageValue(STEAMCMD_PATH_STORAGE_KEY, steamcmdPath);
    if (steamLogin) saveStorageValue(STEAM_LOGIN_STORAGE_KEY, steamLogin);
    if (steamUser) payload.steam_user = steamUser;
    if (localRepo) payload.local_repo = localRepo;
    if (state.configIds.length > 0) payload.ids = state.configIds;
    if (changenote) payload.changenote = changenote;
    if (steamcmdPath) payload.steamcmd_path = steamcmdPath;
    if (state.report && state.report.game_version && state.report.game_version.raw) {
      payload.target_version = state.report.game_version.raw;
    }

    try {
      const preview = await postJson("/api/upload/preview", payload);
      if (Array.isArray(preview.mods)) {
        preview.mods = sortDiffModsNaturally(preview.mods);
      }
      state.uploadPreview = preview;
      if (typeof preview.scs_uploader_path === "string") {
        state.scsUploaderPath = preview.scs_uploader_path.trim();
      }
      if (typeof preview.steamcmd_path === "string" && !el.steamcmdPathInput.value.trim()) {
        state.steamcmdPath = preview.steamcmd_path.trim();
        el.steamcmdPathInput.value = state.steamcmdPath;
      }
      if (preview.target_version) {
        el.uploadTargetTag.textContent = `Target: ${preview.target_version}`;
      }
      if (preview.changenote && !el.changenoteInput.value.trim()) {
        el.changenoteInput.value = preview.changenote;
      }
      state.selectedUploadFolders = new Set(
        (preview.mods || []).map((m) => m.folder_name)
      );
      renderUploadPreview(preview);
      updateUploadToolStatusUI();
    } catch (err) {
      showUploadError(err instanceof Error ? err.message : String(err));
    } finally {
      labelEl.textContent = "Prepare Upload Plan";
      setStage3Busy(false, null);
    }
  }

  function renderUploadPreview(preview) {
    const mods = Array.isArray(preview.mods) ? preview.mods : [];
    if (mods.length === 0) {
      el.uploadPlanContainer.innerHTML = `<p class="drawer-muted-note">No matched local + Steam Workshop mods found to upload.</p>`;
      return;
    }

    const localRepoParam = preview.local_repo || el.localRepoInput.value.trim();
    const itemsHtml = mods
      .map((mod) => {
        const checked = state.selectedUploadFolders.has(mod.folder_name) ? "checked" : "";
        const verHtml =
          mod.current_workshop_version && mod.local_version
            ? `<span class="diff-ver-delta">${escapeHtml(mod.current_workshop_version)} → ${escapeHtml(mod.local_version)}</span>`
            : "";

        let thumbHtml = "";
        if (mod.preview_file) {
          const imgParams = new URLSearchParams({
            folder: mod.folder_name,
            t: String(Date.now()),
          });
          if (localRepoParam) imgParams.set("local_repo", localRepoParam);
          const imgUrl = `/api/preview-image?${imgParams.toString()}`;
          thumbHtml = `
            <div class="upload-preview-thumb-wrap" title="${escapeHtml(mod.preview_file)}">
              <img class="upload-preview-thumb" src="${escapeHtml(imgUrl)}" alt="${escapeHtml(mod.folder_name)} preview" loading="lazy" />
            </div>
          `;
        }

        return `
          <div class="diff-mod-item">
            <div class="diff-mod-row">
              <label class="diff-mod-check">
                <input type="checkbox" data-upload-folder="${escapeHtml(mod.folder_name)}" ${checked} />
                <span>${escapeHtml(mod.folder_name)}</span>
              </label>
              <div class="diff-mod-stats">
                <button type="button" class="id-pill" data-copy-id="${escapeHtml(mod.published_file_id)}" title="Copy Workshop ID">
                  <span>${escapeHtml(mod.published_file_id)}</span>
                  ${iconCopy()}
                </button>
                ${verHtml}
              </div>
            </div>

            <div class="upload-mod-content">
              <div class="upload-mod-actions">
                <button type="button" class="action-btn" data-copy-upload-path="${escapeHtml(mod.folder_name)}" title="${escapeHtml(mod.content_folder)}">Copy Path</button>
                <button type="button" class="action-btn" data-copy-upload-desc="${escapeHtml(mod.folder_name)}">Copy Description</button>
                <button type="button" class="action-btn" data-copy-upload-vdf="${escapeHtml(mod.folder_name)}">Copy VDF</button>
              </div>
              ${thumbHtml}
            </div>

            <details class="diff-details">
              <summary>VDF &amp; Description Preview</summary>
              <div class="diff-details-body">
                <div>
                  <div class="upload-preview-header">
                    <h4 class="diff-subhead">Rebased Steam Description${mod.description_changed ? " (Updated)" : ""}</h4>
                    <button type="button" class="action-btn" data-copy-upload-desc="${escapeHtml(mod.folder_name)}">Copy</button>
                  </div>
                  <pre class="upload-code-block">${escapeHtml(mod.updated_description || "")}</pre>
                </div>
                <div>
                  <div class="upload-preview-header">
                    <h4 class="diff-subhead">SteamCMD VDF</h4>
                    <button type="button" class="action-btn" data-copy-upload-vdf="${escapeHtml(mod.folder_name)}">Copy VDF</button>
                  </div>
                  <pre class="upload-code-block">${escapeHtml(mod.vdf_content || "")}</pre>
                </div>
              </div>
            </details>
          </div>
        `;
      })
      .join("");

    el.uploadPlanContainer.innerHTML = `
      <div class="diff-select-bar">
        <span class="result-counter">${mods.length} matched ${mods.length === 1 ? "mod" : "mods"} ready</span>
        <div class="diff-select-actions">
          <button type="button" class="action-btn" data-upload-select-all="true">Select All</button>
          <button type="button" class="action-btn" data-upload-clear-all="true">Clear</button>
        </div>
      </div>
      <div class="diff-mod-list">${itemsHtml}</div>
    `;
  }

  function syncUploadCheckboxes() {
    el.uploadPlanContainer.querySelectorAll("input[data-upload-folder]").forEach((cb) => {
      cb.checked = state.selectedUploadFolders.has(cb.dataset.uploadFolder);
    });
  }

  function updateSelectedUploadUI() {
    const total = state.uploadPreview && Array.isArray(state.uploadPreview.mods)
      ? state.uploadPreview.mods.length
      : 0;
    const count = state.selectedUploadFolders.size;
    el.selectedUploadModsCounter.textContent = total > 0
      ? `${count} / ${total} mods selected`
      : "0 mods selected";

    const hasScs = Boolean(state.scsUploaderPath);
    el.launchScsBtn.disabled = state.uploadBusy || !hasScs;
    el.launchScsBtn.title = hasScs
      ? `Launch ${state.scsUploaderPath}`
      : "SCS Workshop Uploader not found on this machine";

    const hasSteamcmd = Boolean(el.steamcmdPathInput.value.trim() || state.steamcmdPath);
    el.uploadSteamcmdBtn.disabled = state.uploadBusy || count === 0 || !hasSteamcmd;
    el.uploadSteamcmdBtn.title = !hasSteamcmd
      ? "SteamCMD not found — enter SteamCMD path above or use Launch SCS Uploader"
      : count === 0
        ? "Prepare upload plan and select at least one mod"
        : "Upload selected mods via SteamCMD";
  }

  function showUploadConfirmation() {
    const count = state.selectedUploadFolders.size;
    if (count === 0) return;
    el.uploadConfirmText.textContent = `Upload ${count} ${count === 1 ? "mod" : "mods"} to Steam Workshop via SteamCMD?`;
    el.uploadFooterActions.classList.add("hidden");
    el.uploadConfirmBar.classList.remove("hidden");
    el.confirmUploadBtn.focus();
  }

  function hideUploadConfirmation() {
    el.uploadConfirmBar.classList.add("hidden");
    el.uploadFooterActions.classList.remove("hidden");
  }

  async function runLaunchScsUploader() {
    if (state.uploadBusy) return;
    hideUploadError();
    setStage3Busy(true, el.launchScsBtn);

    const payload = {};
    if (state.scsUploaderPath) payload.scs_uploader_path = state.scsUploaderPath;

    try {
      await postJson("/api/upload/launch-scs", payload);
      showToast("SCS Workshop Uploader launched.", "success");
    } catch (err) {
      showUploadError(err instanceof Error ? err.message : String(err));
    } finally {
      setStage3Busy(false, null);
    }
  }

  async function runSteamcmdUpload() {
    if (state.uploadBusy || state.selectedUploadFolders.size === 0) return;
    hideUploadError();
    hideUploadConfirmation();

    const labelEl = el.confirmUploadBtn.querySelector(".btn-label");
    labelEl.textContent = "Uploading...";
    setStage3Busy(true, el.confirmUploadBtn);

    const steamUser = el.steamUserInput.value.trim();
    const steamLogin = el.steamLoginInput.value.trim();
    const localRepo = el.localRepoInput.value.trim();
    const changenote = el.changenoteInput.value.trim();
    const steamcmdPath = el.steamcmdPathInput.value.trim();
    if (steamcmdPath) saveStorageValue(STEAMCMD_PATH_STORAGE_KEY, steamcmdPath);
    if (steamLogin) saveStorageValue(STEAM_LOGIN_STORAGE_KEY, steamLogin);

    const basePayload = {
      dry_run: false,
      include_preview: Boolean(el.uploadIncludePreview && el.uploadIncludePreview.checked),
    };
    if (steamUser) basePayload.steam_user = steamUser;
    if (steamLogin) basePayload.steam_login = steamLogin;
    if (localRepo) basePayload.local_repo = localRepo;
    if (state.configIds.length > 0) basePayload.ids = state.configIds;
    if (changenote) basePayload.changenote = changenote;
    if (steamcmdPath) basePayload.steamcmd_path = steamcmdPath;
    if (state.uploadPreview && state.uploadPreview.target_version) {
      basePayload.target_version = state.uploadPreview.target_version;
    }

    const targetVersion =
      (state.uploadPreview && state.uploadPreview.target_version) ||
      (state.report && state.report.game_version && state.report.game_version.raw) ||
      "—";

    const sortedFolders = sortDiffModsNaturally(
      Array.from(state.selectedUploadFolders).map((folder_name) => ({ folder_name }))
    );

    const queue = sortedFolders.map((entry, idx) => {
      const mod = findUploadMod(entry.folder_name);
      return {
        folder_name: entry.folder_name,
        published_file_id: mod ? mod.published_file_id : "",
        queuePos: idx + 1,
        status: "queued",
        message: "Waiting in queue...",
        output_excerpt: null,
        elapsedSec: 0,
      };
    });

    el.uploadResultSection.classList.remove("hidden");
    renderUploadQueue(queue, targetVersion, -1, false);
    el.uploadResultSection.scrollIntoView({ behavior: "smooth", block: "nearest" });

    let succeeded = 0;
    let failed = 0;
    let authAborted = false;

    try {
      for (let i = 0; i < queue.length; i += 1) {
        const item = queue[i];
        item.status = "uploading";
        item.message = "Running SteamCMD upload...";
        item.elapsedSec = 0;
        const startedAt = Date.now();
        renderUploadQueue(queue, targetVersion, i, false);

        const timerId = window.setInterval(() => {
          item.elapsedSec = Math.floor((Date.now() - startedAt) / 1000);
          renderUploadQueue(queue, targetVersion, i, false);
        }, 1000);

        try {
          const result = await postJson("/api/upload/steamcmd", {
            ...basePayload,
            mods: [item.folder_name],
          });
          const outcome =
            Array.isArray(result.outcomes) && result.outcomes.length > 0
              ? result.outcomes[0]
              : null;

          if (outcome) {
            item.published_file_id = outcome.published_file_id || item.published_file_id;
            item.status = outcome.status || "failed";
            item.message = outcome.message || "";
            item.output_excerpt = outcome.output_excerpt || null;
          } else {
            item.status = "failed";
            item.message = "No outcome returned for this mod.";
          }

          if (item.status === "success" || item.status === "dry_run") {
            succeeded += 1;
          } else if (item.status === "auth_required") {
            failed += 1;
            authAborted = true;
            for (let j = i + 1; j < queue.length; j += 1) {
              queue[j].status = "cancelled";
              queue[j].message = "Cancelled (Auth Required)";
            }
          } else {
            failed += 1;
          }
        } catch (err) {
          item.status = "failed";
          item.message = err instanceof Error ? err.message : String(err);
          failed += 1;
        } finally {
          window.clearInterval(timerId);
        }

        renderUploadQueue(queue, targetVersion, i, false);
        if (authAborted) break;
      }

      renderUploadQueue(queue, targetVersion, -1, true);

      if (authAborted) {
        showToast("SteamCMD authentication required. Remaining uploads cancelled.", "error");
      } else if (succeeded > 0 && failed === 0) {
        showToast(
          `Uploaded ${succeeded} ${succeeded === 1 ? "mod" : "mods"} to Steam Workshop.`,
          "success"
        );
      } else if (succeeded > 0) {
        showToast(`Upload queue finished: ${succeeded} succeeded, ${failed} failed.`, "info");
      } else {
        showToast("No mods were uploaded. Review outcomes below.", "error");
      }

      if (succeeded > 0) {
        await fetchReport();
      }
    } finally {
      labelEl.textContent = "Confirm & Upload";
      setStage3Busy(false, null);
    }
  }

  function renderUploadQueue(queue, targetVersion, activeIndex, isFinished) {
    const total = queue.length;
    const succeededCount = queue.filter((q) => q.status === "success" || q.status === "dry_run").length;
    const failedCount = queue.filter((q) => q.status === "failed" || q.status === "auth_required").length;
    const queuedCount = queue.filter((q) => q.status === "queued").length;
    const completedCount = queue.filter(
      (q) => q.status !== "queued" && q.status !== "uploading"
    ).length;
    const progressPct = total > 0 ? Math.round((completedCount / total) * 100) : 0;

    el.uploadResultTitle.textContent = isFinished
      ? "SteamCMD Upload Result"
      : "SteamCMD Upload Queue (Sequential)";

    let headerTitle = "";
    if (!isFinished && activeIndex >= 0 && queue[activeIndex]) {
      headerTitle = `Uploading ${activeIndex + 1} of ${total}: ${queue[activeIndex].folder_name}`;
    } else if (isFinished) {
      headerTitle = `Queue Complete — ${completedCount} of ${total} processed`;
    } else {
      headerTitle = `Starting sequential upload (${total} ${total === 1 ? "mod" : "mods"})...`;
    }

    const headerStateClass = isFinished
      ? failedCount > 0
        ? "has-failures"
        : "is-complete"
      : "";

    const rowsHtml = queue
      .map((item, idx) => {
        let badgeHtml = `<span class="status-badge status-unknown">Queued (#${idx + 1})</span>`;
        if (item.status === "uploading") {
          badgeHtml = `
            <span class="status-badge status-uploading">
              <span class="btn-spinner btn-spinner-light" aria-hidden="true"></span>
              <span>Uploading... (${item.elapsedSec}s)</span>
            </span>
          `;
        } else if (item.status === "success") {
          badgeHtml = `<span class="status-badge status-up_to_date">Success</span>`;
        } else if (item.status === "dry_run") {
          badgeHtml = `<span class="status-badge status-unknown">Dry Run</span>`;
        } else if (item.status === "auth_required") {
          badgeHtml = `<span class="status-badge status-outdated">Auth Required</span>`;
        } else if (item.status === "failed") {
          badgeHtml = `<span class="status-badge status-failed">Failed</span>`;
        } else if (item.status === "cancelled") {
          badgeHtml = `<span class="status-badge status-unknown">Cancelled (Auth Required)</span>`;
        }

        const idLabel = item.published_file_id ? ` (${escapeHtml(item.published_file_id)})` : "";
        const excerptHtml = item.output_excerpt
          ? `<pre class="upload-code-block">${escapeHtml(item.output_excerpt)}</pre>`
          : "";

        return `
          <div class="outcome-row">
            <div>
              <div class="outcome-name">${escapeHtml(item.folder_name)}${idLabel}</div>
              <div class="outcome-msg">${escapeHtml(item.message || "")}</div>
              ${excerptHtml}
            </div>
            ${badgeHtml}
          </div>
        `;
      })
      .join("");

    el.uploadResultBox.innerHTML = `
      <div class="queue-header-bar ${headerStateClass}">
        <div class="queue-header-title">${escapeHtml(headerTitle)}</div>
        <div class="step-result-meta">
          <span>Target: ${escapeHtml(targetVersion)}</span>
          <span>Succeeded: ${succeededCount}</span>
          <span>Failed: ${failedCount}</span>
          <span>Queued: ${queuedCount}</span>
        </div>
        <div class="queue-progress-track" aria-hidden="true">
          <div class="queue-progress-fill" style="width: ${progressPct}%;"></div>
        </div>
      </div>
      <div class="outcome-list">${rowsHtml}</div>
    `;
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

    if (workshopVersions.length === 0) return "Unknown";

    const sorted = [...workshopVersions].sort((a, b) => compareVersionStrings(a, b));
    return sorted[sorted.length - 1];
  }

  function getLocalVersionInfo(localMod, gameVersion, workshopStatus) {
    if (!localMod || !Array.isArray(localMod.compatible_versions) || localMod.compatible_versions.length === 0) {
      return { version: null, isReady: false };
    }
    const sorted = [...localMod.compatible_versions].sort((a, b) => compareVersionStrings(a, b));
    const version = sorted[sorted.length - 1];
    let matchesGame = false;
    if (gameVersion && typeof gameVersion.major === "number" && typeof gameVersion.minor === "number") {
      const m = String(version).match(/(\d+)\.(\d+)/);
      if (m) {
        matchesGame = parseInt(m[1], 10) === gameVersion.major && parseInt(m[2], 10) === gameVersion.minor;
      }
    }
    return {
      version,
      isReady: matchesGame && workshopStatus !== "up_to_date",
    };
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
      return { date: "Unknown", full: "Unknown", relative: "" };
    }
    const dateObj = new Date(unixSeconds * 1000);
    const date = dateObj.toLocaleDateString("en-US", {
      month: "short",
      day: "2-digit",
      year: "numeric",
    });
    const full = dateObj.toLocaleString("en-US", {
      month: "short",
      day: "2-digit",
      year: "numeric",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    });
    const relative = formatRelativeTime(dateObj);
    return { date, full, relative };
  }

  function formatDateTime(isoString) {
    try {
      const d = new Date(isoString);
      if (Number.isNaN(d.getTime())) return isoString;
      return d.toLocaleString("en-US", {
        month: "short",
        day: "2-digit",
        year: "numeric",
        hour: "2-digit",
        minute: "2-digit",
        hour12: false,
      });
    } catch (_) {
      return isoString;
    }
  }

  function formatRelativeTime(dateObj) {
    const diffSec = Math.floor((Date.now() - dateObj.getTime()) / 1000);
    if (diffSec < 60) return "just now";
    const diffMin = Math.floor(diffSec / 60);
    if (diffMin < 60) return `${diffMin}m ago`;
    const diffHour = Math.floor(diffMin / 60);
    if (diffHour < 24) return `${diffHour}h ago`;
    const diffDay = Math.floor(diffHour / 24);
    if (diffDay < 30) return `${diffDay}d ago`;
    const diffMonth = Math.floor(diffDay / 30);
    if (diffMonth < 12) return `${diffMonth}mo ago`;
    const diffYear = Math.floor(diffMonth / 12);
    return `${diffYear}y ago`;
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

    showToast("Report exported as JSON.", "success");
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
      showToast("Copy failed.", "error");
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
