import { PasteTagsDialog } from "./components/PasteTagsDialog";
import { ArtistRepairDialog } from "./components/ArtistRepairDialog";
import { artistsRepairList, type ArtistFix } from "./core/edit";
import { DialogHost } from "./components/DialogHost";
import { splitArtists, withArtist } from "./core/artists";
import { askConfirm } from "./core/dialogs";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AlertTriangle } from "lucide-react";
import {
  getSettings,
  inTauri,
  isCoreError,
  logMessage,
  setSetting,
  startupStatus,
  type StartupStatus,
} from "./core/api";
import { emptyQuery, latinGenerate, libraryAddRoot, libraryRows, rowsFor, DETAIL_ROWS, onEvent, pickFolder, type LibraryQuery, type TrackRow } from "./core/library";
import {
  clipboardImage,
  coverPrepare,
  coverFromUrl,
  cloudFree,
  clipboardImageUrl,
  imageData,
  historyApply,
  isImagePath,
  pickImage,
  tracksEdit,
  tracksEditEach,
  tracksSetLock,
  type Changes,
  type EditableField,
  type EditReport,
} from "./core/edit";
import { useLibrary } from "./core/useLibrary";
import { applyColors, applyTextScale, parseColors } from "./core/appearance";
import { applyTheme, isThemeSetting, resolveTheme, systemPrefersDark, type ThemeSetting } from "./core/theme";
import { LANGUAGES, setLanguage, type Language } from "./i18n";
import { Sidebar, type ViewId } from "./components/Sidebar";
import { TopBar, type MoreAction } from "./components/TopBar";
import { RenameDialog } from "./components/RenameDialog";
import { FolderTree, type FolderTarget } from "./components/FolderTree";
import { MoveDialog, NameDialog } from "./components/FolderDialogs";
import { Onboarding } from "./components/Onboarding";
import { ReviewView, ManualSearchPanel } from "./components/ReviewView";
import { BusyIndicator } from "./components/BusyIndicator";
import { DjEditView, SilenceView, StructureView } from "./components/ToolViews";
import { CamelotView } from "./components/CamelotView";
import { setNowPlaying } from "./core/nowPlaying";
import { InboxView } from "./components/InboxView";
import { CropEditor } from "./components/CropEditor";
import { CommandPalette, type PaletteAction } from "./components/CommandPalette";
import { emptyStatus, onlineSearch, onlineStatus, searchMessage, type OnlineStatus } from "./core/online";
import { databaseExport, databaseImport, dragOutTracks, dragOverOther, folderCreate, folderMove, reveal } from "./core/folders";
import { outgoingDrop, outgoingLeave, outgoingMove, setDragOut } from "./core/dnd";
import { CleanDialog, ParseDialog } from "./components/TagsPreviewDialog";
import { DEFAULT_TEMPLATE, renamePreview, type CleanRules, type SavedTemplate } from "./core/rename";
import { OtherView } from "./components/MainView";
import { LibraryView } from "./components/LibraryView";
import { ContinuousView } from "./components/ContinuousView";
import { SetlistView } from "./components/SetlistView";
import { StudioView } from "./components/StudioView";
import { NewsPanel, TipOfTheDay, Tour, markTourSeen, tourSeen } from "./components/HelpUi";
import { TOURS } from "./core/help";
import { studioOpen } from "./core/studio";
import { ImportPlaylistDialog } from "./components/ImportPlaylistDialog";
import { BugReportDialog, openBugReport } from "./components/BugReportDialog";
import { appQuitConfirmed, continuousAdd, continuousStart, useContinuous } from "./core/continuous";
import { SplitPanel, loadSplit, saveSplit, sourceOf, sourceQuery, type SplitState } from "./components/SplitPanel";
import { LanguagesDialog } from "./components/LanguagesEdit";
import { FoldersView } from "./components/FoldersView";
import { DetailPanel } from "./components/DetailPanel";
import { PlayerBar, type PlayModes } from "./components/PlayerBar";
import { TaskOverlay, useTasks } from "./components/TasksPanel";
import { UpdateDialog } from "./components/UpdateDialog";
import { initialPlayerState, playerCommand, playerLoad, playerState, type PlayerState, openFilePlay, openedFilesTake } from "./core/player";
import { Toast, useToast } from "./components/Toast";
import { DuplicatesView } from "./components/DuplicatesView";
import { QuarantineView } from "./components/QuarantineView";
import { HealthView } from "./components/HealthView";
import { analyzeQualityAndStructure, duplicatesCount, quarantineTracks } from "./core/quality";
import { watchPreview, wishlistCount, type WatchItem } from "./core/watch";
import { WatchView } from "./components/WatchView";
import { PlaylistsView } from "./components/PlaylistsView";
import { AddToPlaylistDialog, ConvertDialog } from "./components/Phase4Dialogs";
import { DatesDialog, TagsDialog, UsbCopyDialog } from "./components/Phase6Dialogs";
import { SimilarDialog, StemsDialog, UsbCheckDialog, prepError } from "./components/PrepDialogs";
import { AnalyzeDialog } from "./components/AnalyzeDialog";
import { Cheatsheet, useShortcutText } from "./components/Shortcuts";
import { setOverridesJson, syncSystemShortcuts, useAction } from "./core/keys";
import { ACTIONS } from "./core/actions";

/** Actions des menus « … » inscrites au registre. */
const MENU_ACTIONS = ACTIONS.filter((a) => a.menu);
import { ExportDialog } from "./components/ExportDialog";
import { catalogGenre, genreProposals, genresList } from "./core/genres";
import { DjEditDialog } from "./components/DjEditDialog";
import { RowContextMenu } from "./components/RowContextMenu";
import { HelpView } from "./components/HelpView";
import { BpmTapDialog } from "./components/BpmTapDialog";
import { similarPlay, transitionPlay, type LyricsReport } from "./core/prep";
import { SetsView } from "./components/SetsView";
import { StatsView } from "./components/StatsView";
import { RemasterView } from "./components/RemasterView";
import { Modal } from "./components/Modal";
import { playlistAdd, playlistInsert, playlistRemove, playlistTrackIds, playlistsList, rekordboxStatus, updateCheck, type Playlist, type UpdateInfo } from "./core/rekordbox";

function isLanguage(v: unknown): v is Language {
  return LANGUAGES.includes(v as Language);
}

export default function App() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<StartupStatus | null>(null);
  const [theme, setThemeState] = useState<ThemeSetting>("light");
  const [systemDark, setSystemDark] = useState(systemPrefersDark());
  const [language, setLanguageState] = useState<Language>("fr");
  const [density, setDensity] = useState<"compact" | "comfortable">("compact");
  const [keyNotation, setKeyNotation] = useState<"camelot" | "musical">("camelot");
  // Aperçu navigateur : « ?view=duplicates » ouvre directement un écran (captures du guide).
  const [view, setView] = useState<ViewId>(() => (!inTauri && new URLSearchParams(location.search).get("view")) as ViewId || "library");
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [detailOpen, setDetailOpen] = useState(true);
  const [query, setQuery] = useState<LibraryQuery>(emptyQuery);
  // Vue partagée (lot C1) : chaque panneau a sa sélection ; le détail et les actions suivent
  // le panneau actif.
  const [selA, setSelA] = useState<Set<number>>(new Set());
  const [selB, setSelB] = useState<Set<number>>(new Set());
  const [activePanel, setActivePanel] = useState<"a" | "b">("a");
  const [split, setSplitState] = useState<SplitState>(loadSplit);
  const setSplit = useCallback((s: SplitState) => {
    setSplitState(s);
    saveSplit(s);
  }, []);
  const splitOn = split.open;
  const selection = splitOn && activePanel === "b" ? selB : selA;
  const setSelection = splitOn && activePanel === "b" ? setSelB : setSelA;
  const toast = useToast();
  const lib = useLibrary(query);
  const tasks = useTasks();

  const resolved = resolveTheme(theme, systemDark);
  const isMac = status?.platform === "macos" || (!inTauri && navigator.userAgent.includes("Mac"));
  const modKey = isMac ? "Cmd" : "Ctrl";

  // Chargement initial : état du cœur et réglages enregistrés.
  useEffect(() => {
    startupStatus().then(setStatus).catch((e) => logMessage("error", `startup_status : ${String(e)}`));
    getSettings()
      .then((s) => {
        if (isThemeSetting(s.theme)) setThemeState(s.theme);
        if (isLanguage(s.language)) setLanguageState(s.language);
        if (s.table_density === "comfortable" || s.table_density === "compact") setDensity(s.table_density);
        if (s.key_notation === "camelot" || s.key_notation === "musical") setKeyNotation(s.key_notation);
        setSettingsValues(s);
        if (s.onboarding_done !== "true") setOnboarding(true);
      })
      .catch((e) => logMessage("warn", `get_settings : ${isCoreError(e) ? e.detail : String(e)}`));
  }, []);
  const [settingsValues, setSettingsValues] = useState<Record<string, string>>({});
  // Aide intégrée (lot F) : visite en cours, rubrique de la notice à ouvrir, astuce du jour.
  const [tour, setTour] = useState<string | null>(null);
  const [helpAnchor, setHelpAnchor] = useState<string | null>(null);
  const [tipReady, setTipReady] = useState(false);
  const [onboarding, setOnboarding] = useState(false);

  useEffect(() => {
    const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!mq) return;
    const onChange = () => setSystemDark(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    applyTheme(resolved);
    applyColors(parseColors(settingsValues.colors), resolved);
  }, [resolved, settingsValues.colors]);
  useEffect(() => {
    if (settingsValues.text_scale) void applyTextScale(settingsValues.text_scale).catch((e) => logMessage("warn", `Taille du texte : ${String(e)}`));
  }, [settingsValues.text_scale]);
  useEffect(() => setLanguage(language), [language]);

  const save = useCallback(
    (key: string, value: string) => {
      setSetting(key, value).catch((e) => {
        logMessage("error", `set_setting ${key} : ${isCoreError(e) ? e.detail : String(e)}`);
        toast.show(t("errors.settingNotSaved"));
      });
    },
    [t, toast],
  );

  const changeTheme = useCallback(
    (next: ThemeSetting) => {
      setThemeState(next);
      try {
        localStorage.setItem("theme", next);
      } catch {
        /* simple confort */
      }
      save("theme", next);
    },
    [save],
  );

  const changeLanguage = useCallback(
    (next: Language) => {
      setLanguageState(next);
      save("language", next);
    },
    [save],
  );

  const changeSetting = useCallback(
    (key: string, value: string) => {
      if (key === "table_density") setDensity(value as "compact" | "comfortable");
      if (key === "key_notation") setKeyNotation(value as "camelot" | "musical");
      setSettingsValues((s) => ({ ...s, [key]: value }));
      save(key, value);
    },
    [save],
  );

  const addFolder = useCallback(
    async (path?: string) => {
      const chosen = path ?? (await pickFolder(t("views.library.pickTitle")));
      if (!chosen) return;
      try {
        await libraryAddRoot(chosen);
        toast.show(t("library.folderAdded"));
        setView("library");
        void lib.refresh();
      } catch (e) {
        logMessage("warn", `Ajout de dossier : ${isCoreError(e) ? e.detail : String(e)}`);
        toast.show(isCoreError(e) && e.code === "io" ? t("library.notAFolder") : t("errors.internal"));
      }
    },
    [t, toast, lib],
  );

  // Glisser-déposer depuis l'Explorateur ou le Finder : images → pochette de la sélection,
  // dossiers → ajoutés à la bibliothèque.
  const onDropRef = useRef<(paths: string[]) => void>(() => {});
  useEffect(() => {
    if (!inTauri) return;
    let un: (() => void) | undefined;
    let cancelled = false;
    void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          // Nos propres morceaux, sortis puis revenus : dépôt interne, jamais un ajout de fichiers.
          if (e.payload.type === "leave") return outgoingLeave();
          const { x, y } = e.payload.position.toLogical(window.devicePixelRatio);
          if (e.payload.type !== "drop") return void outgoingMove(x, y);
          if (outgoingDrop(x, y)) return;
          onDropRef.current(e.payload.paths);
        })
        .then((f) => {
          if (cancelled) f();
          else un = f;
        }),
    );
    return () => {
      cancelled = true;
      un?.();
    };
  }, []);

  // Morceaux glissés hors de la fenêtre (Explorateur, clé USB…) : le système les copie (0.9.45).
  useEffect(() => {
    if (!inTauri) return;
    setDragOut({
      isOutside: dragOverOther,
      start: async (ids) => {
        try {
          const r = await dragOutTracks(ids);
          if (r.missing) toast.show(t("table.dragOutMissing", { count: r.missing }), undefined, "error");
        } catch (e) {
          logMessage("warn", `Glisser vers une autre application : ${JSON.stringify(e)}`);
          toast.show(t("table.dragOutFailed"), undefined, "error");
        }
      },
    });
    return () => setDragOut(null);
  }, [toast, t]);

  // Raccourci (registre) : afficher ou masquer le panneau de détail.
  useAction("general.toggleDetail", () => setDetailOpen((o) => !o));

  // La sélection ne garde que les morceaux encore affichés.
  useEffect(() => {
    setSelA((sel) => {
      if (sel.size === 0) return sel;
      const visible = new Set(lib.ids);
      const next = new Set([...sel].filter((id) => visible.has(id)));
      return next.size === sel.size ? sel : next;
    });
  }, [lib.ids]);

  // ---------- Modification des tags, annulation ----------
  const [revision, setRevision] = useState(0);
  // Liste stable des morceaux sélectionnés (évite de relancer les aperçus à chaque affichage).
  const selectedIdList = useMemo(() => [...selection], [selection]);

  // Le panneau de détail charge lui-même les morceaux sélectionnés (ils peuvent être hors de l'écran).
  const [selectedRows, setSelectedRows] = useState<TrackRow[]>([]);
  useEffect(() => {
    const wanted = [...selection].slice(0, DETAIL_ROWS);
    if (wanted.length === 0) {
      setSelectedRows([]);
      return;
    }
    let stale = false;
    rowsFor(wanted, () => stale)
      .then((r) => {
        if (!stale) setSelectedRows(r);
      })
      .catch((e) => logMessage("warn", `Sélection : ${JSON.stringify(e)}`));
    return () => {
      stale = true;
    };
  }, [selection, lib.ids, revision]);
  const [genres, setGenres] = useState<string[]>([]);
  useEffect(() => {
    const load = () => void genresList().then((l) => setGenres(l.map((g) => g.name))).catch(() => {});
    load();
    // Liste modifiée dans Réglages › Genres.
    window.addEventListener("genres:changed", load);
    return () => window.removeEventListener("genres:changed", load);
  }, [lib.ids]);

  const describeFailures = useCallback(
    (r: EditReport) => {
      const f = r.failures[0];
      const reason = t(`writeErrors.${f.code}`, { defaultValue: f.message });
      return r.failures.length === 1
        ? t("edit.failedOne", { file: f.fileName, reason })
        : t("edit.failedMany", { count: r.failures.length, reason });
    },
    [t],
  );

  const runHistory = useCallback(
    async (redo: boolean, batch?: number) => {
      try {
        const r = await historyApply(redo, batch);
        if (!r.label) {
          toast.show(redo ? t("edit.nothingToRedo") : t("edit.nothingToUndo"));
          return;
        }
        setRevision((n) => n + 1);
        // Annulé en partie : seul ce qui reste est retenté (disque rebranché, fichier libéré…).
        const left = r.report.batchId;
        const retry = !redo && left != null ? { label: t("common.retry"), run: () => void runHistory(false, left) } : undefined;
        if (r.report.failures.length) toast.show(r.report.ok > 0 ? t("edit.undonePartly", { count: r.report.failures.length, reason: describeFailures(r.report) }) : describeFailures(r.report), retry, "error");
        else toast.show(redo ? t("edit.redone", { what: t(r.label) }) : t("edit.undone", { what: t(r.label) }));
      } catch (e) {
        logMessage("error", `Historique : ${JSON.stringify(e)}`);
        toast.show(t("errors.internal"), undefined, "error");
      }
    },
    [t, toast, describeFailures],
  );

  // Échec d'une action que l'écran concerné n'a pas signalé lui-même.
  useEffect(() => {
    const onFailed = (e: Event) => {
      const code = (e as CustomEvent<string>).detail;
      toast.show(t("errors.actionFailed", { reason: code ? t(`errors.${code}`, { defaultValue: "" }) : "" }).trim(), undefined, "error");
    };
    window.addEventListener("app:failed", onFailed);
    return () => window.removeEventListener("app:failed", onFailed);
  }, [t, toast]);

  const applyEdit = useCallback(
    async (ids: number[], changes: Changes) => {
      if (ids.length === 0) return;
      try {
        const r = await tracksEdit(ids, changes);
        setRevision((n) => n + 1);
        const undo = r.batchId != null ? { label: t("common.undo"), run: () => void runHistory(false, r.batchId!) } : undefined;
        if (r.failures.length) toast.show(describeFailures(r), r.ok > 0 ? undo : undefined, "error");
        else toast.show(t("edit.saved", { count: r.ok }), undo);
      } catch (e) {
        logMessage("error", `Modification : ${JSON.stringify(e)}`);
        toast.show(t("errors.internal"), undefined, "error");
      }
    },
    [t, toast, runHistory, describeFailures],
  );

  /** Modification directe d'une cellule du tableau : même chemin que le panneau de détail (verrous, historique). */
  const editCell = useCallback(
    (id: number, column: string, raw: string) => {
      const value = raw.trim();
      const row = lib.rows.get(id);
      const changes: Changes = {};
      const text = value === "" ? null : value;
      switch (column) {
        case "title": changes.title = text; break;
        case "version": changes.version = text; break;
        case "album": changes.album = text; break;
        case "genre": changes.genre = text; break;
        case "artists": changes.artists = splitArtists(value); break;
        case "mainArtist": {
          const others = (row?.artists ?? []).filter((a) => a !== row?.mainArtist);
          changes.artists = text ? [text, ...others.filter((a) => a !== text)] : others;
          break;
        }
        case "year": {
          const y = Number.parseInt(value, 10);
          if (value !== "" && (!Number.isFinite(y) || y < 1000 || y > 2999)) { toast.show(t("edit.badYear"), undefined, "error"); return; }
          changes.year = value === "" ? null : y;
          break;
        }
        case "bpm": {
          const b = Number.parseFloat(value.replace(",", "."));
          if (value !== "" && (!Number.isFinite(b) || b < 20 || b > 400)) { toast.show(t("edit.badBpm"), undefined, "error"); return; }
          changes.bpm = value === "" ? null : Math.round(b * 100) / 100;
          break;
        }
        default: return;
      }
      // Rien de changé : pas d'écriture inutile dans le fichier.
      if (row) {
        const same =
          (column === "title" && (row.title ?? null) === changes.title) ||
          (column === "version" && (row.version ?? null) === changes.version) ||
          (column === "album" && (row.album ?? null) === changes.album) ||
          (column === "genre" && (row.genre ?? null) === changes.genre) ||
          (column === "year" && (row.year ?? null) === changes.year) ||
          (column === "bpm" && (row.bpm ?? null) === changes.bpm) ||
          ((column === "artists" || column === "mainArtist") && JSON.stringify(row.artists) === JSON.stringify(changes.artists));
        if (same) return;
      }
      void applyEdit([id], changes);
    },
    [lib.rows, applyEdit, toast, t],
  );

  const selectedIds = useCallback(() => [...selection], [selection]);
  const [cropRequest, setCropRequest] = useState<{ src: string; ids: number[] } | null>(null);

  // Archive ZIP (Bandcamp…) ouverte automatiquement dans le dossier d'arrivée.
  useEffect(
    () => onEvent<[string, number]>("inbox:zip-opened", ([name, count]) => toast.show(t("inbox.zipOpened", { name, count }), { label: t("online.view"), run: () => setView("inbox") })),
    [t, toast],
  );

  // ---------- Recherche en ligne ----------
  const [online, setOnline] = useState<OnlineStatus>(emptyStatus);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [manualSearch, setManualSearch] = useState(false);
  useEffect(() => {
    void onlineStatus().then(setOnline).catch(() => {});
    const a = onEvent<OnlineStatus>("online:status", setOnline);
    const b = onEvent<number>("online:caught-up", (n) => toast.show(t("online.caughtUp", { count: n })));
    // Bilan d'une série de recherches, avec un accès direct à la file « À valider ».
    const c = onEvent<{ auto: number; review: number; unidentified: number; error: number }>("online:batch-done", (s) =>
      toast.show(
        t("online.batchDone", { auto: s.auto, review: s.review, unidentified: s.unidentified + s.error }),
        s.review + s.unidentified + s.error > 0 ? { label: t("online.view"), run: () => setView("review") } : undefined,
      ),
    );
    // Playlists suivies (0.9.40) : [nom, morceaux ajoutés, nouveaux morceaux de la source].
    const d = onEvent<[string, number, number][]>("imports:followed", (list) => {
      for (const [name, added, fresh] of list) {
        if (added > 0) toast.show(t("plImport.followedNews", { name, count: added }));
        else if (fresh > 0) toast.show(t("plImport.followedNew", { name, count: fresh }));
      }
    });
    return () => {
      a();
      b();
      c();
      d();
    };
  }, [toast, t]);

  const searchOnline = useCallback(async () => {
    const ids = [...selection];
    if (ids.length === 0) {
      toast.show(t("edit.selectFirst"));
      return;
    }
    toast.show(searchMessage(t, await onlineSearch(ids)));
  }, [selection, toast, t]);

  const setCoverFrom = useCallback(
    async (source: { path?: string; data?: string }) => {
      const ids = selectedIds();
      if (ids.length === 0) {
        toast.show(t("edit.selectFirst"));
        return;
      }
      try {
        const prepared = await coverPrepare(source);
        if (prepared.notSquare) {
          // Image nettement rectangulaire : l'éditeur de recadrage s'ouvre.
          const src = source.path ? await imageData(source.path) : `data:image/*;base64,${source.data}`;
          setCropRequest({ src, ids });
          return;
        }
        await applyEdit(ids, { cover: prepared.cover });
      } catch (e) {
        logMessage("warn", `Pochette : ${JSON.stringify(e)}`);
        toast.show(t("edit.coverUnreadable"), undefined, "error");
      }
    },
    [selectedIds, applyEdit, toast, t],
  );

  const pickCover = useCallback(async () => {
    const path = await pickImage(t("detail.coverPick"));
    if (path) await setCoverFrom({ path });
  }, [setCoverFrom, t]);

  const pasteCover = useCallback(async () => {
    const data = await clipboardImage();
    if (data) return void (await setCoverFrom({ data }));
    // Adresse d'image copiée depuis un navigateur : l'image est téléchargée.
    const url = await clipboardImageUrl();
    if (!url) return void toast.show(t("edit.noImageInClipboard"));
    try {
      await setCoverFrom({ data: await coverFromUrl(url) });
    } catch (e) {
      logMessage("warn", `Pochette depuis une adresse : ${JSON.stringify(e)}`);
      toast.show(t("edit.coverUrlFailed"), undefined, "error");
    }
  }, [setCoverFrom, toast, t]);

  // ---------- Renommage, nettoyage, tags depuis le nom ----------
  const [dialog, setDialog] = useState<null | "rename" | "clean" | "parse">(null);
  /** Renommage demandé depuis « Santé de la bibliothèque » (morceaux hors sélection). */
  const [renameIds, setRenameIds] = useState<number[] | null>(null);
  const [playlistDialog, setPlaylistDialog] = useState<number[] | null>(null);
  const [convertIds, setConvertIds] = useState<number[] | null>(null);
  // Phase 6 : étiquettes, copie USB, réparation des dates.
  const [tagsRows, setTagsRows] = useState<TrackRow[] | null>(null);
  const [usbIds, setUsbIds] = useState<number[] | null>(null);
  // Phase 8 : outils de préparation.
  const [prepDialog, setPrepDialog] = useState<{ kind: "similar" | "djedit" | "stems"; row: TrackRow | null } | null>(null);
  const [analyzeIds, setAnalyzeIds] = useState<number[] | null>(null);
  const [exportIds, setExportIds] = useState<number[] | null>(null);
  const [usbCheckOpen, setUsbCheckOpen] = useState(false);
  const [bpmTapOpen, setBpmTapOpen] = useState(false);
  // Fichiers créés (DJ edit, séparation) : sélectionnés et montrés dans la bibliothèque.
  const [revealed, setRevealed] = useState<{ id: number } | null>(null);
  const clearRevealed = useCallback(() => setRevealed(null), []);
  const idsRef = useRef<number[]>([]);
  idsRef.current = lib.ids;
  const viewRef = useRef(view);
  viewRef.current = view;
  const selectCreated = useCallback(
    (ids: number[]) => {
      if (ids.length === 0) return;
      setSelection(new Set(ids));
      setView("library");
      setRevealed({ id: ids[0] });
      // Masqués par un filtre ou une recherche : on propose de tout afficher.
      window.setTimeout(() => {
        if (!ids.some((id) => idsRef.current.includes(id))) {
          toast.show(t("prep.createdHidden", { count: ids.length }), { label: t("prep.showAll"), run: () => setQuery(emptyQuery) });
        }
      }, 1500);
    },
    [toast, t],
  );
  /** Clic sur le titre du lecteur : le montre dans la bibliothèque (0.9.44). S'il est masqué par une
   * recherche, un filtre ou une playlist, tout est affiché et « Revenir » remet la liste d'avant. */
  const showPlaying = (id: number) => {
    setActivePanel("a");
    setSelA(new Set([id]));
    setView("library");
    setRevealed({ id });
    if (lib.ids.includes(id)) return;
    const before = query;
    setQuery({ ...emptyQuery, sort: query.sort });
    toast.show(t("player.shownAll"), { label: t("player.backToList"), run: () => setQuery(before) });
  };
  useEffect(
    () =>
      onEvent<number[]>("tracks:created", (ids) => {
        // Dans Remaster, on reste sur l'écran (le message propose « Voir »).
        if (viewRef.current !== "remaster") selectCreated(ids);
      }),
    [selectCreated],
  );
  // Bilan des paroles : morceaux retranscrits, morceaux sans paroles trouvables.
  useEffect(
    () =>
      onEvent<LyricsReport>("lyrics:report", (r) => {
        if (r.offline) return toast.show(t("prep.lyricsOffline"), undefined, "error");
        const parts = [t("prep.lyricsReport", { count: r.written.length })];
        if (r.instrumental.length) parts.push(t("prep.lyricsInstrumental", { count: r.instrumental.length }));
        if (r.notFound.length) parts.push(t("prep.lyricsNotFound", { count: r.notFound.length }));
        toast.show(parts.join(" "), r.notFound.length ? { label: t("analysis.reportShow"), run: () => selectCreated(r.notFound) } : undefined);
      }),
    [], // eslint-disable-line react-hooks/exhaustive-deps
  );
  // Bilan d'une analyse : valeurs écrites, morceaux sans BPM ou tonalité trouvables.
  useEffect(
    () =>
      onEvent<{ bpmWritten: number; keyWritten: number; bpmMissing: number[]; keyMissing: number[]; withKey: boolean }>("analysis:report", (r) => {
        const missing = r.bpmMissing.length + r.keyMissing.length;
        const head = r.withKey ? t("analysis.report", { bpm: r.bpmWritten, key: r.keyWritten }) : t("analysis.reportStructure", { bpm: r.bpmWritten });
        if (missing === 0) return toast.show(head);
        const tail = r.withKey ? t("analysis.reportMissing", { bpm: r.bpmMissing.length, key: r.keyMissing.length }) : t("analysis.reportUnsure", { count: r.bpmMissing.length });
        const ids = [...new Set([...r.bpmMissing, ...r.keyMissing])];
        toast.show(`${head} ${tail}`, { label: t("analysis.reportShow"), run: () => selectCreated(ids) });
      }),
    [toast, t, selectCreated],
  );
  // Menu du clic droit sur les morceaux.
  const [rowMenu, setRowMenu] = useState<{ x: number; y: number } | null>(null);
  const [datesIds, setDatesIds] = useState<number[] | null>(null);
  const [quarantineAsk, setQuarantineAsk] = useState<{ ids: number[]; inRekordbox: number } | null>(null);
  const [openPlaylist, setOpenPlaylist] = useState<Playlist | null>(null);
  // Playlists montrées dans la barre latérale (glisser des morceaux dessus pour les ajouter).
  const [sidePlaylists, setSidePlaylists] = useState<Playlist[]>([]);
  useEffect(() => {
    const load = () => void playlistsList().then(setSidePlaylists).catch(() => {});
    load();
    return onEvent("library:changed", load);
  }, [view, revision]);
  const openPlaylistById = (id: number) => {
    const p = sidePlaylists.find((x) => x.id === id);
    if (!p) return;
    setOpenPlaylist(p);
    setQuery({ ...emptyQuery, playlist: p.id });
    setView("library");
  };
  const dropOnPlaylist = async (id: number, ids: number[]) => {
    const p = sidePlaylists.find((x) => x.id === id);
    if (!p || !ids.length) return;
    try {
      const n = await playlistAdd(id, ids);
      toast.show(t("split.added", { count: n, name: p.name }));
      setSidePlaylists(await playlistsList());
      if (query.playlist === id) setRevision((r) => r + 1);
    } catch (e) {
      logMessage("error", `Playlist : ${JSON.stringify(e)}`);
      toast.show(t("errors.internal"), undefined, "error");
    }
  };
  // Au démarrage : export Rekordbox trop ancien, nouvelle version disponible (si activé).
  useEffect(() => {
    if (!inTauri) return;
    void rekordboxStatus()
      .then((s) => {
        if (s.stale) toast.show(t("rekordbox.staleToast"), { label: t("rekordbox.reimport"), run: () => setView("settings") });
      })
      .catch(() => {});
    // Rappel de sauvegarde (phase 6, désactivé par défaut).
    void getSettings().then((s) => {
      const days = Number(s.backup_remind);
      if (!days || !s.backup_dest) return;
      const last = s.backup_last ? new Date(s.backup_last).getTime() : 0;
      if (Date.now() - last > days * 86_400_000) toast.show(t("backup.reminder"), { label: t("backup.openSettings"), run: () => setView("settings") });
    });
    void getSettings().then((s) => {
      if (s.update_check === "false") return;
      void updateCheck()
        .then((u) => {
          if (!u.newer) return;
          setUpdateFound(u);
          toast.show(t("update.available", { version: u.latest }), { label: t("update.see"), run: () => setUpdateOpen(true) });
        })
        .catch(() => {});
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // Propositions de rattachement de genres à valider (lot A3) : badge sur Réglages.
  const [genreProps, setGenreProps] = useState(0);
  const [languagesIds, setLanguagesIds] = useState<number[] | null>(null);
  // Lecture continue (lot C2).
  const cont = useContinuous();
  const contActiveRef = useRef(false);
  contActiveRef.current = cont.active;
  const [contPrompt, setContPrompt] = useState<number | null>(null);
  // Import de playlists externes (lot D1) : null = fermé, "" = ouvert sans lien.
  const [importUrl, setImportUrl] = useState<string | null>(null);
  const [importAccount, setImportAccount] = useState<{ service: string; id: string } | null>(null);
  const [bugOpen, setBugOpen] = useState(false);
  useEffect(() => {
    const h = () => setBugOpen(true);
    window.addEventListener("noise:bug-report", h);
    return () => window.removeEventListener("noise:bug-report", h);
  }, []);
  useEffect(() => {
    const h = (e: Event) => {
      const d = (e as CustomEvent<{ service: string; id: string }>).detail;
      setImportAccount(d);
      setImportUrl("");
    };
    window.addEventListener("noise:import-account", h);
    return () => window.removeEventListener("noise:import-account", h);
  }, []);
  // Studio (lot E) : paire de morceaux à tester.
  const [studioPair, setStudioPair] = useState<[number, number] | null>(null);
  // « Ouvrir dans le Studio » depuis le panneau de détail (transition enregistrée).
  useEffect(() => {
    const on = (e: Event) => {
      const id = (e as CustomEvent<number>).detail;
      setView("studio");
      void studioOpen(id).catch(() => {});
    };
    window.addEventListener("studio:open", on);
    return () => window.removeEventListener("studio:open", on);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    const offs = [
      onEvent<{ kind: string; id?: number; reason?: string }>("continuous:notice", (n) => {
        if (n.kind === "skipped") toast.show(t("continuous.skipped", { reason: n.reason ?? "" }), undefined, "error");
        else if (n.kind === "fallback") toast.show(t("continuous.fallback"), undefined, "error");
        else if (n.kind === "no_output") toast.show(t("continuous.noOutput"), undefined, "error");
      }),
      onEvent("continuous:quit-confirm", () => {
        void askConfirm({ title: t("continuous.quitTitle"), text: t("continuous.quitConfirm"), okLabel: t("continuous.quitOk"), danger: true }).then((ok) => {
          if (ok) void appQuitConfirmed();
        });
      }),
      // Fichier audio ouvert depuis l'ordinateur (lecteur par défaut, « Ouvrir avec »).
      onEvent("open-files", () => void playOpenedFiles()),
    ];
    return () => offs.forEach((o) => o());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    const refresh = () => void genreProposals().then((p) => setGenreProps(p.length)).catch(() => {});
    refresh();
    const offs = [onEvent("library:changed", refresh), onEvent("settings:changed", refresh)];
    window.addEventListener("genres:changed", refresh);
    return () => {
      offs.forEach((o) => o());
      window.removeEventListener("genres:changed", refresh);
    };
  }, []);
  const [dupCount, setDupCount] = useState(0);
  useEffect(() => {
    const refresh = () => void duplicatesCount().then(setDupCount).catch(() => {});
    refresh();
    return onEvent("library:changed", refresh);
  }, []);
  const [wishCount, setWishCount] = useState(0);
  const refreshWish = useCallback(() => void wishlistCount().then(setWishCount).catch(() => {}), []);
  useEffect(() => {
    refreshWish();
    return onEvent("library:changed", refreshWish);
  }, [refreshWish]);
  const [renameTemplate, setRenameTemplate] = useState(DEFAULT_TEMPLATE);
  const [savedTemplates, setSavedTemplates] = useState<SavedTemplate[]>([]);
  const [parsePattern, setParsePattern] = useState("");
  const [cleanRules, setCleanRules] = useState<CleanRules | null>(null);
  const [copiedTags, setCopiedTags] = useState<Changes | null>(null);
  const [pasteOpen, setPasteOpen] = useState(false);
  // Artistes abîmés par un défaut corrigé en 0.9.46 : proposés une fois au démarrage, et dans Santé.
  const [artistFixes, setArtistFixes] = useState<ArtistFix[] | null>(null);
  useEffect(() => {
    if (!inTauri) return;
    const h = window.setTimeout(() => {
      void artistsRepairList()
        .then((l) => {
          // Une seule annonce ; la liste reste ensuite dans Santé de la bibliothèque.
          if (!l.length || localStorage.getItem("artistRepair.told")) return;
          localStorage.setItem("artistRepair.told", "1");
          toast.show(t("artistRepair.found", { count: l.length }), { label: t("artistRepair.see"), run: () => setArtistFixes(l) });
        })
        .catch(() => {});
    }, 6000);
    return () => window.clearTimeout(h);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    getSettings()
      .then((s) => {
        if (s.rename_template) setRenameTemplate(s.rename_template);
        try {
          setSavedTemplates(JSON.parse(s.rename_templates || "[]"));
        } catch {
          /* réglage abîmé : liste vide */
        }
        if (s.parse_pattern) setParsePattern(s.parse_pattern);
        try {
          if (s.clean_rules) setCleanRules(JSON.parse(s.clean_rules));
        } catch {
          /* idem */
        }
      })
      .catch(() => {});
  }, []);

  const reportDone = useCallback(
    (r: EditReport, okKey: string) => {
      setRevision((n) => n + 1);
      const undo = r.batchId != null ? { label: t("common.undo"), run: () => void runHistory(false, r.batchId!) } : undefined;
      if (r.failures.length) toast.show(describeFailures(r), r.ok > 0 ? undo : undefined, "error");
      else toast.show(t(okKey, { count: r.ok }), undo);
    },
    [t, toast, runHistory, describeFailures],
  );

  const swapArtistTitle = useCallback(async () => {
    const items: [number, Changes][] = (await rowsFor([...selection])).map((r) => [
      r.id,
      { title: r.artists.join(", ") || null, artists: r.title ? [r.title] : [] },
    ]);
    if (items.length) reportDone(await tracksEditEach(items, "history.swap"), "edit.saved");
  }, [selection, reportDone]);

  /** Ajoute un artiste à chaque morceau sélectionné, sans toucher à ceux qu'il a déjà. */
  const addArtist = useCallback(
    async (name: string) => {
      const items = (await rowsFor([...selection]))
        .map((r): [number, Changes] => [r.id, { artists: withArtist(r.artists, name) }]);
      if (items.length) reportDone(await tracksEditEach(items, "history.editTags"), "edit.saved");
    },
    [selection, reportDone],
  );

  const copyTags = useCallback(() => {
    const r = selectedRows[0];
    if (!r) return;
    setCopiedTags({ title: r.title, version: r.version, artists: r.artists, album: r.album, year: r.year, genre: r.genre, bpm: r.bpm, key: r.key, rating: r.rating });
    toast.show(t("edit.tagsCopied"));
  }, [selectedRows, toast, t]);

  // Mises à jour : fenêtre « Rechercher une mise à jour » et nouvelle version trouvée au démarrage.
  const [updateOpen, setUpdateOpen] = useState(false);
  const [updateFound, setUpdateFound] = useState<UpdateInfo | null>(null);
  const moreActions: MoreAction[] = [
    { id: "clean", label: t("actions.clean"), disabled: selection.size === 0, run: () => setDialog("clean") },
    { id: "parse", label: t("actions.parse"), disabled: selection.size === 0, run: () => setDialog("parse") },
    { id: "swap", label: t("actions.swap"), disabled: selection.size === 0, run: () => void swapArtistTitle() },
    { id: "copy", label: t("actions.copyTags"), disabled: selection.size !== 1, run: copyTags },
    { id: "paste", label: t("actions.pasteTags"), disabled: selection.size === 0 || !copiedTags, run: () => setPasteOpen(true) },
    { id: "reveal", label: t("actions.reveal"), disabled: selection.size !== 1, run: () => void revealSelected() },
    {
      id: "cloud-free",
      label: t("actions.cloudFree"),
      disabled: selection.size === 0,
      run: async () => {
        const n = await cloudFree([...selection]).catch(() => 0);
        toast.show(n > 0 ? t("actions.cloudFreed", { count: n }) : t("actions.cloudFreeNone"));
      },
    },
    {
      id: "quarantine",
      label: t("actions.quarantine"),
      disabled: selection.size === 0,
      run: async () => {
        const ids = [...selection];
        // Alerte avant de déplacer un morceau présent dans Rekordbox.
        const inRekordbox = (await rowsFor(ids)).filter((r) => r.inRekordbox).length;
        if (inRekordbox > 0) return setQuarantineAsk({ ids, inRekordbox });
        const r = await quarantineTracks(ids);
        setSelection(new Set());
        reportDone(r, "quarantine.done");
      },
    },
    { id: "playlist-add", label: t("actions.addToPlaylist"), disabled: selection.size === 0, run: () => setPlaylistDialog([...selection]) },
    ...(openPlaylist?.kind === "static" && query.playlist === openPlaylist.id
      ? [
          {
            id: "playlist-remove",
            label: t("actions.removeFromPlaylist", { name: openPlaylist.name }),
            disabled: selection.size === 0,
            run: async () => {
              await playlistRemove(openPlaylist.id, [...selection]);
              setSelection(new Set());
            },
          },
        ]
      : []),
    { id: "export-to", label: t("actions.exportTo"), disabled: selection.size === 0, run: () => setExportIds([...selection]) },
    {
      id: "convert",
      label: t("actions.convertLossless"),
      disabled: !selectedRows.some((r) => ["wav", "aiff", "aif", "flac", "m4a"].includes(r.format)),
      run: async () => setConvertIds((await rowsFor([...selection])).filter((r) => ["wav", "aiff", "aif", "flac", "m4a"].includes(r.format)).map((r) => r.id)),
    },
    // ---------- Phase 6 ----------
    { id: "tags", label: t("actions.tags"), disabled: selection.size === 0, run: async () => setTagsRows(await rowsFor([...selection])) },
    { id: "usb", label: t("actions.usbCopy"), disabled: selection.size === 0, run: () => setUsbIds([...selection]) },
    { id: "analyze", label: t("actions.analyzeAll"), disabled: selection.size === 0, run: () => setAnalyzeIds([...selection]) },
    {
      id: "analyze-qs",
      label: t("actions.analyzeQS"),
      disabled: selection.size === 0,
      run: () => {
        const ids = [...selection];
        void analyzeQualityAndStructure(ids)
          .then((started) => toast.show(started ? t("analysis.started", { count: ids.length }) : t("analysis.already")))
          .catch((e) => toast.show(String(e), undefined, "error"));
      },
    },
    { id: "languages", label: t("actions.languages"), disabled: selection.size === 0, run: () => setLanguagesIds([...selection]) },
    { id: "import-playlist", label: t("actions.importPlaylist"), run: () => setImportUrl("") },
    { id: "bug-report", label: t("bug.menu"), run: () => openBugReport() },
    { id: "tour", label: t("help.tour.again"), run: () => setTour(splitOn && view === "library" ? "split" : view) },
    { id: "continuous", label: t("actions.continuous"), disabled: lib.ids.length === 0 && selection.size === 0, run: () => void startContinuous() },
    {
      id: "latin",
      label: t("actions.latin"),
      disabled: selection.size === 0,
      run: async () => {
        toast.show(t("latin.working"));
        try {
          const r = await latinGenerate([...selection]);
          toast.show(r.musicbrainz + r.automatic === 0 ? t("latin.none") : t("latin.done", { mb: r.musicbrainz, auto: r.automatic }));
        } catch (e) {
          logMessage("warn", "Noms latins : " + (isCoreError(e) ? e.detail : String(e)));
          toast.show(t("errors.internal"), undefined, "error");
        }
      },
    },
    { id: "remaster", label: t("actions.remaster"), disabled: selection.size === 0, run: () => setView("remaster") },
    { id: "dates", label: t("actions.repairDates"), disabled: selection.size === 0, run: () => setDatesIds([...selection]) },
    // ---------- Phase 8 ----------
    { id: "similar", label: t("actions.similar"), disabled: selection.size !== 1, run: () => setPrepDialog({ kind: "similar", row: selectedRows[0] ?? null }) },
    {
      id: "transition",
      label: t("actions.transition"),
      disabled: selection.size !== 2,
      run: async () => {
        // Ordre du tableau : le premier affiché enchaîne sur le second.
        const [a, b] = [...selection].sort((x, y) => lib.ids.indexOf(x) - lib.ids.indexOf(y));
        try {
          await transitionPlay(a, b, 16);
          toast.show(t("prep.transitionStarted"));
        } catch (e) {
          toast.show(prepError(t, e), undefined, "error");
        }
      },
    },
    { id: "djedit", label: t("actions.djedit"), disabled: selection.size !== 1, run: () => setPrepDialog({ kind: "djedit", row: selectedRows[0] ?? null }) },
    { id: "stems", label: t("actions.stems"), disabled: selection.size !== 1, run: () => setPrepDialog({ kind: "stems", row: selectedRows[0] ?? null }) },
    { id: "usbcheck", label: t("actions.usbCheck"), run: () => setUsbCheckOpen(true) },
    { id: "bpmtap", label: t("actions.bpmTap"), run: () => setBpmTapOpen(true) },
    { id: "update", label: t("actions.update"), run: () => setUpdateOpen(true) },
  ];

  // ---------- Dossiers ----------
  const [folderRevision, setFolderRevision] = useState(0);
  const [moveRequest, setMoveRequest] = useState<{ ids: number[]; target: FolderTarget } | null>(null);
  const [nameRequest, setNameRequest] = useState<{ title: string; initial: string; submit: (n: string) => Promise<void> } | null>(null);

  async function revealSelected() {
    const id = [...selection][0];
    if (id == null) return;
    await reveal({ id }).catch(() => toast.show(t("errors.offlineFile"), undefined, "error"));
  }

  const folderDone = useCallback(
    (r: EditReport, okKey: string) => {
      setFolderRevision((n) => n + 1);
      reportDone(r, okKey);
    },
    [reportDone],
  );

  const folderTree = (
    <FolderTree
      roots={lib.roots}
      current={query.folder ? { volumeId: query.folder[0], relPath: query.folder[1], name: "" } : null}
      revision={folderRevision + revision}
      onOpen={(f) => {
        setQuery((q) => ({ ...q, folder: [f.volumeId, f.relPath] }));
        setView("library");
      }}
      onDropTracks={(ids, f) => setMoveRequest({ ids, target: f })}
      onCreate={(parent) =>
        setNameRequest({
          title: t("folders.newSubIn", { name: parent.name }),
          initial: "",
          submit: async (n) => folderDone(await folderCreate(parent.volumeId, parent.relPath, n), "folders.created"),
        })
      }
      onRename={(f) =>
        setNameRequest({
          title: t("folders.renameTitle", { name: f.name }),
          initial: f.name,
          submit: async (n) => {
            const parent = f.relPath.includes("/") ? f.relPath.slice(0, f.relPath.lastIndexOf("/")) : "";
            folderDone(await folderMove(f.volumeId, f.relPath, parent ? `${parent}/${n}` : n), "folders.renamed");
          },
        })
      }
      onReveal={(f) => void reveal({ volumeId: f.volumeId, rel: f.relPath })}
    />
  );

  // Aperçu du futur nom de fichier dans le panneau de détail.
  const [futureName, setFutureName] = useState<string | null>(null);
  useEffect(() => {
    const r = selectedRows.length === 1 ? selectedRows[0] : null;
    if (!r || !r.online) {
      setFutureName(null);
      return;
    }
    let stale = false;
    renamePreview([r.id], renameTemplate, "suffix")
      .then((p) => !stale && setFutureName(p[0]?.newName ?? null))
      .catch(() => !stale && setFutureName(null));
    return () => {
      stale = true;
    };
  }, [selectedRows, renameTemplate]);

  // ---------- Lecteur ----------
  const [player, setPlayer] = useState<PlayerState>(initialPlayerState);
  const [playingRow, setPlayingRow] = useState<TrackRow | null>(null);
  useEffect(() => {
    void playerState().then(setPlayer);
    return onEvent<PlayerState>("player:state", setPlayer);
  }, []);
  useEffect(() => {
    if (player.trackId == null) {
      setPlayingRow(null);
      return;
    }
    let stale = false;
    void libraryRows([player.trackId]).then((r) => !stale && setPlayingRow(r[0] ?? null));
    return () => {
      stale = true;
    };
  }, [player.trackId, revision]);

  // Fenêtre étroite : la vue partagée s'empile automatiquement.
  const [narrow, setNarrow] = useState(() => window.innerWidth < 1280);
  // Fenêtre très étroite (ou texte agrandi) : barre latérale réduite aux icônes.
  const [tight, setTight] = useState(() => window.innerWidth < 900);
  // Le détail se pose alors par-dessus l'écran : seulement s'il y a un morceau à montrer.
  const [overlay, setOverlay] = useState(() => window.innerWidth <= 1000);
  useEffect(() => {
    const on = () => {
      setNarrow(window.innerWidth < 1280);
      setTight(window.innerWidth < 900);
      setOverlay(window.innerWidth <= 1000);
    };
    window.addEventListener("resize", on);
    return () => window.removeEventListener("resize", on);
  }, []);
  useAction("split.toggle", () => {
    setSplit({ ...split, open: !splitOn });
    setActivePanel("a");
  });
  useAction("split.switch", () => setActivePanel((a) => (a === "a" ? "b" : "a")), splitOn);
  useAction("split.stack", () => setSplit({ ...split, stacked: !split.stacked }), splitOn);

  /** Dépôt de morceaux dans un panneau (vue partagée) : playlist ou set → ajout à l'endroit visé
   * (réordonne dans la même playlist) ; dossier → déplacement après confirmation. */
  const dropTracks = async (ids: number[], index: number, ev: MouseEvent, from: string | undefined, target: LibraryQuery, shown: number[], panel: "a" | "b") => {
    if (!ids.length) return;
    const same = from === panel;
    if (target.playlist != null) {
      const pls = await playlistsList();
      const pl = pls.find((x) => x.id === target.playlist);
      if (!pl || pl.kind === "smart") {
        toast.show(t("split.dropSmart"), undefined, "error");
        return;
      }
      if (same && target.sort.length > 0) {
        toast.show(t("split.reorderSorted"), panel === "a" ? { label: t("split.clearSort"), run: () => setQuery((q) => ({ ...q, sort: [] })) } : undefined);
        return;
      }
      const order = await playlistTrackIds(pl.id);
      // Endroit visé : avant le morceau affiché à cette ligne (ordre de la playlist).
      const beforeId = shown[index];
      const at = beforeId != null && order.includes(beforeId) ? order.indexOf(beforeId) : order.length;
      const dup = ids.filter((id) => order.includes(id));
      let move = same;
      if (!same && dup.length) {
        move = await askConfirm({ title: t("split.dupTitle"), text: t("split.dupConfirm", { count: dup.length, name: pl.name }), okLabel: t("split.dupMove"), cancelLabel: t("split.dupKeep") });
      }
      const n = await playlistInsert(pl.id, ids, at, move);
      toast.show(same ? t("split.reordered") : t("split.added", { count: n, name: pl.name }));
      return;
    }
    if (target.folder) {
      if (same) return;
      if (ev.altKey) toast.show(t("split.copyNotAvailable"));
      const [volumeId, relPath] = target.folder;
      setMoveRequest({ ids, target: { volumeId, relPath, name: relPath.split("/").pop() || "/" } });
      return;
    }
    if (!same) toast.show(t("split.dropWhere"));
  };

  /** Écran d'une visite de fonction (pour « Lancer la visite » des Nouveautés). */
  const TOUR_VIEW: Record<string, string> = { split: "library", universal: "library", import: "library", genres: "settings", shortcuts: "settings" };
  useEffect(() => {
    if (settingsValues.tours_off === "true" || settingsValues.onboarding_done !== "true") return;
    const id = splitOn && view === "library" && !tourSeen("split") ? "split" : view;
    if (!TOURS[id] || tourSeen(id)) return;
    const h = setTimeout(() => setTour((cur) => cur ?? id), 700);
    return () => clearTimeout(h);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, splitOn, settingsValues.tours_off, settingsValues.onboarding_done]);
  useEffect(() => {
    if (Object.keys(settingsValues).length && !tipReady) setTipReady(settingsValues.onboarding_done === "true");
  }, [settingsValues, tipReady]);
  useEffect(() => {
    const on = (e: Event) => {
      setHelpAnchor((e as CustomEvent<string>).detail || null);
      setView("help");
    };
    window.addEventListener("help:goto", on);
    return () => window.removeEventListener("help:goto", on);
  }, []);
  useAction("help.tour", () => setTour(splitOn && view === "library" ? "split" : view));
  // « Essayer » du centre d'aide : ouvrir un écran.
  useEffect(() => {
    const on = (e: Event) => setView((e as CustomEvent<string>).detail as ViewId);
    window.addEventListener("app:view", on);
    return () => window.removeEventListener("app:view", on);
  }, []);

  // Fichiers ouverts depuis l'ordinateur : le premier est lu (dans la bibliothèque : comme d'habitude ;
  // sinon lecture directe, sans rien modifier ni ajouter).
  const playOpenedFilesRef = useRef<() => Promise<void>>(async () => {});
  const playOpenedFiles = () => playOpenedFilesRef.current();
  useEffect(() => {
    void playOpenedFiles();
  }, []);
  useEffect(() => setNowPlaying(player.trackId ?? null, !!player.playing), [player.trackId, player.playing]);
  // Dossiers cloud (0.9.40, en option) : le morceau écouté redevient « en ligne seulement »
  // quand on passe au suivant.
  const prevTrack = useRef<number | null>(null);
  useEffect(() => {
    const prev = prevTrack.current;
    prevTrack.current = player.trackId ?? null;
    if (prev != null && prev !== player.trackId && settingsValues.cloud_free_after_play === "true") void cloudFree([prev]).catch(() => {});
  }, [player.trackId, settingsValues.cloud_free_after_play]);
  const playTrack = useCallback(
    async (id: number) => {
      // Lecture continue active : rien ne la coupe ; un petit menu propose de l'ajouter à la file.
      if (contActiveRef.current) {
        setContPrompt(id);
        return;
      }
      try {
        await playerLoad(id, true);
      } catch (e) {
        logMessage("warn", `Lecture : ${JSON.stringify(e)}`);
        toast.show(t("player.errors.offline"), undefined, "error");
      }
    },
    [toast, t],
  );
  playOpenedFilesRef.current = async () => {
    const files = await openedFilesTake().catch(() => [] as string[]);
    if (!files.length) return;
    try {
      const r = await openFilePlay(files[0]);
      if (r.id != null) {
        setSelection(new Set([r.id]));
        await playTrack(r.id);
      } else if (contActiveRef.current) {
        toast.show(t("openWith.duringContinuous", { title: r.title }));
      } else {
        toast.show(t("openWith.outside", { title: r.title }));
      }
      if (files.length > 1) toast.show(t("openWith.onlyFirst", { count: files.length }));
    } catch (e) {
      logMessage("warn", `Ouverture d'un fichier : ${JSON.stringify(e)}`);
      toast.show(t("openWith.error"), undefined, "error");
    }
  };

  /** Sélection dans l'ordre du tableau. */
  const orderedSelection = () => {
    const sel = selection;
    const inOrder = lib.ids.filter((id) => sel.has(id));
    return inOrder.length === sel.size ? inOrder : [...sel];
  };
  /** « Lancer en lecture continue » : la sélection, sinon toute la liste affichée. */
  const startContinuous = async () => {
    const ids = selection.size ? orderedSelection() : lib.ids;
    if (!ids.length) return;
    try {
      await continuousStart(ids);
      setView("continuous");
    } catch {
      toast.show(t("continuous.noOutput"), undefined, "error");
    }
  };

  /** Morceau voisin dans l'ordre du tableau (le morceau en cours, sinon la sélection). */
  /** « Titres similaires » : cette liste remplace le tableau pour la suite de la lecture. */
  const [similarQueue, setSimilarQueue] = useState<number[] | null>(null);
  // Un autre son est lancé (titre hors de la liste, extrait…) : retour à la liste affichée.
  useEffect(() => {
    if (similarQueue && (player.trackId == null || !similarQueue.includes(player.trackId))) setSimilarQueue(null);
  }, [player.trackId, similarQueue]);
  const playIds = similarQueue ?? lib.ids;

  const neighbour = useCallback(
    (delta: number): number | null => {
      const ref = player.trackId ?? [...selection][0];
      const i = ref == null ? -1 : playIds.indexOf(ref);
      const j = i + delta;
      return j >= 0 && j < playIds.length ? playIds[j] : null;
    },
    [player.trackId, selection, playIds],
  );

  // ---------- Extraits de l'écran Sorties, lus dans le même lecteur ----------
  const previewQueue = useRef<{ items: WatchItem[]; keys: string[] }>({ items: [], keys: [] });
  /** Lance l'extrait `index` de la liste affichée. `auto` : passe aux suivants (sens `dir`) si
   * un titre n'a pas d'extrait (enchaînement, précédent / suivant). */
  const playPreview = useCallback(
    async (items: WatchItem[], keys: string[], index: number, auto = false, dir = 1): Promise<boolean> => {
      previewQueue.current = { items, keys };
      for (let i = index, tries = 0; i >= 0 && i < items.length && tries < 6; i += dir, tries++) {
        try {
          if (await watchPreview(items[i], keys[i])) return true;
        } catch (e) {
          toast.show(isCoreError(e) ? t(`watch.errors.${e.code}`, { defaultValue: e.detail }) : t("errors.internal"), undefined, "error");
          return false;
        }
        if (!auto) {
          toast.show(t("watch.preview.none"));
          return false;
        }
      }
      return false;
    },
    [toast, t],
  );
  const stepPreview = useCallback(
    (delta: number) => {
      const q = previewQueue.current;
      const i = player.external ? q.keys.indexOf(player.external.key) : -1;
      if (i >= 0) void playPreview(q.items, q.keys, i + delta, true, delta < 0 ? -1 : 1);
    },
    [player.external, playPreview],
  );

  const togglePlay = useCallback(() => {
    if (player.trackId == null && !player.external) {
      const first = [...selection][0];
      if (first != null) void playTrack(first);
      return;
    }
    playerCommand(player.playing ? "pause" : "play");
  }, [player.trackId, player.external, player.playing, selection, playTrack]);

  // ---------- Modes de lecture : répétition, aléatoire, à la suite (gardés dans les réglages) ----------
  const modes: PlayModes = {
    repeat: settingsValues.player_repeat === "all" || settingsValues.player_repeat === "one" ? settingsValues.player_repeat : "off",
    shuffle: settingsValues.player_shuffle === "true",
    autoNext: settingsValues.player_autonext !== "false",
  };
  const setMode = useCallback((key: "player_repeat" | "player_shuffle" | "player_autonext", value: string) => {
    setSettingsValues((v) => ({ ...v, [key]: value }));
    void setSetting(key, value).catch(() => {});
  }, []);
  /** Aléatoire : morceaux déjà joués (pour « précédent » et pour ne pas rejouer le même). */
  const shuffleHistory = useRef<number[]>([]);
  const shufflePlayed = useRef<Set<number>>(new Set());
  useEffect(() => {
    if (player.trackId != null && shuffleHistory.current[shuffleHistory.current.length - 1] !== player.trackId) {
      shuffleHistory.current = [...shuffleHistory.current.slice(-199), player.trackId];
      shufflePlayed.current.add(player.trackId);
    }
  }, [player.trackId]);

  /** Morceau suivant selon les modes ; null = fin de la liste. */
  const nextId = useCallback(
    (delta: number): number | null => {
      const ids = playIds;
      if (ids.length === 0) return null;
      if (modes.shuffle) {
        if (delta < 0) {
          const h = shuffleHistory.current;
          if (h.length < 2) return null;
          // Le morceau précédent sera remis dans l'historique quand il démarrera.
          shuffleHistory.current = h.slice(0, -2);
          return h[h.length - 2];
        }
        let pool = ids.filter((id) => !shufflePlayed.current.has(id));
        if (pool.length === 0) {
          // Tout a été joué : on recommence seulement en « répéter tout ».
          if (modes.repeat !== "all") return null;
          shufflePlayed.current = new Set(player.trackId != null ? [player.trackId] : []);
          pool = ids.filter((id) => id !== player.trackId);
          if (pool.length === 0) pool = ids;
        }
        return pool[Math.floor(Math.random() * pool.length)];
      }
      const id = neighbour(delta);
      if (id != null || modes.repeat !== "all") return id;
      // « Répéter tout » : après le dernier, le premier (et inversement).
      return delta > 0 ? ids[0] : ids[ids.length - 1];
    },
    [playIds, modes.shuffle, modes.repeat, neighbour, player.trackId],
  );

  /** Bouton « Titres similaires » du lecteur : les joue tout de suite ; un second appui rend la
   * suite à la liste affichée, sans couper le titre en cours. */
  const playSimilar = useCallback(async () => {
    const seed = player.trackId;
    if (seed == null) return;
    if (similarQueue) {
      setSimilarQueue(null);
      toast.show(t("player.similarStopped"));
      return;
    }
    const ids = await similarPlay(seed).catch((e) => {
      logMessage("warn", `Titres similaires : ${JSON.stringify(e)}`);
      return null;
    });
    if (ids == null) return toast.show(t("errors.internal"), undefined, "error");
    if (ids.length === 0) return toast.show(t("player.similarNone"));
    // Le titre de départ reste en tête : « précédent » y revient.
    setSimilarQueue([seed, ...ids]);
    shufflePlayed.current = new Set([seed]);
    toast.show(t("player.similarStarted", { count: ids.length }));
    void playTrack(ids[0]);
  }, [player.trackId, similarQueue, toast, t, playTrack]);

  /** Précédent / suivant : dans la liste des extraits, sinon dans le tableau. */
  const step = useCallback(
    (delta: number) => {
      if (player.external) return stepPreview(delta);
      const id = nextId(delta);
      if (id != null) void playTrack(id);
    },
    [player.external, stepPreview, nextId, playTrack],
  );

  // Fin du morceau : répéter, enchaîner ou s'arrêter, selon les modes choisis.
  const endedRef = useRef(false);
  useEffect(() => {
    if (player.ended && !endedRef.current) {
      endedRef.current = true;
      if (modes.repeat === "one") {
        if (player.external) stepPreview(0);
        else if (player.trackId != null) void playTrack(player.trackId);
      } else if (modes.autoNext || modes.repeat === "all" || similarQueue) {
        step(1);
      }
    } else if (!player.ended) {
      endedRef.current = false;
    }
  }, [player.ended, step, modes.repeat, modes.autoNext, similarQueue, player.external, player.trackId, stepPreview, playTrack]);

  // Raccourcis du lecteur (registre d'actions ; inactifs quand une fenêtre est ouverte).
  const hasTrack = player.trackId != null || !!player.external;
  const seekBy = (d: number) => playerCommand("seek", Math.min(Math.max(0, player.positionMs + d), player.durationMs));
  // Barre Espace désactivée pendant la lecture continue (réglable).
  useAction("player.playPause", togglePlay, !dialog && !(cont.active && settingsValues.continuous_space_lock !== "false"));
  useAction("player.next", () => step(1), !dialog);
  useAction("player.prev", () => step(-1), !dialog);
  useAction("player.seekBack", () => seekBy(-10_000), !dialog && hasTrack);
  useAction("player.seekFwd", () => seekBy(10_000), !dialog && hasTrack);

  // ---------- Palette de commandes ----------
  const go = (v: ViewId) => () => setView(v);
  const sc = useShortcutText();
  const paletteActions: PaletteAction[] = [
    { id: "search-online", label: t("topbar.searchOnline"), hint: sc("search.online"), run: () => void searchOnline() },
    { id: "rename", label: t("topbar.rename"), hint: sc("library.rename"), run: () => selection.size && setDialog("rename") },
    ...moreActions.filter((a) => !a.disabled).map((a) => ({ id: a.id, label: a.label, hint: sc(`menu.${a.id}`) || undefined, run: a.run })),
    { id: "add-folder", label: t("views.library.action"), run: () => void addFolder() },
    { id: "theme", label: resolved === "dark" ? t("topbar.themeToLight") : t("topbar.themeToDark"), run: () => changeTheme(resolved === "dark" ? "light" : "dark") },
    { id: "detail", label: t("topbar.toggleDetail"), hint: sc("general.toggleDetail"), run: () => setDetailOpen((o) => !o) },
    { id: "undo", label: t("palette.undo"), hint: sc("general.undo"), run: () => void runHistory(false) },
    { id: "redo", label: t("palette.redo"), hint: sc("general.redo"), run: () => void runHistory(true) },
    { id: "cheatsheet", label: t("shortcuts.actions.help.cheatsheet"), hint: sc("help.cheatsheet"), run: () => setCheatOpen(true) },
    ...(["library", "inbox", "review", "folders", "settings"] as ViewId[]).map((v) => ({ id: `go-${v}`, label: t("palette.goTo", { screen: t(`nav.${v}`) }), run: go(v) })),
  ];

  onDropRef.current = (paths: string[]) => {
    const images = paths.filter(isImagePath);
    if (images.length > 0) void setCoverFrom({ path: images[0] });
    for (const p of paths.filter((x) => !isImagePath(x))) void addFolder(p);
  };

  const lockFields = useCallback(
    async (field: EditableField, locked: boolean) => {
      await tracksSetLock([...selection], field, locked);
      setRevision((n) => n + 1);
      toast.show(locked ? t("edit.locked", { field: t(`fields.${field}`) }) : t("edit.unlocked", { field: t(`fields.${field}`) }));
    },
    [selection, toast, t],
  );

  // Raccourcis (registre d'actions) : général, bibliothèque, aide.
  const editTitle = () => {
    if (selection.size === 0) return;
    setDetailOpen(true);
    window.setTimeout(() => {
      const el = document.getElementById("f-title") as HTMLInputElement | null;
      el?.focus();
      el?.select();
    }, 50);
  };
  const inLibrary = view === "library";
  useAction("general.palette", () => setPaletteOpen(true));
  useAction("general.undo", () => void runHistory(false));
  useAction("general.redo", () => void runHistory(true));
  useAction("general.goLibrary", () => setView("library"));
  useAction("general.goInbox", () => setView("inbox"));
  useAction("general.goReview", () => setView("review"));
  useAction("general.goSets", () => setView("sets"));
  useAction("general.goSettings", () => setView("settings"));
  useAction("general.toggleTheme", () => changeTheme(resolved === "dark" ? "light" : "dark"));
  useAction("general.addFolder", () => void addFolder());
  useAction("search.online", () => void searchOnline());
  useAction("library.rename", () => selection.size > 0 && setDialog("rename"), inLibrary);
  useAction("library.reveal", () => void revealSelected(), inLibrary);
  useAction("library.pasteCover", () => void pasteCover(), inLibrary);
  useAction("library.editTitle", editTitle, inLibrary);
  for (const n of [0, 1, 2, 3, 4, 5]) {
    // eslint-disable-next-line react-hooks/rules-of-hooks -- liste fixe : l'ordre des appels ne change jamais
    useAction(`library.rate${n}`, () => selection.size > 0 && void applyEdit([...selection], { rating: n }), inLibrary && selection.size > 0);
  }
  // Actions des menus « … » : raccourci facultatif, même règle que le menu (désactivée = rien).
  for (const a of MENU_ACTIONS) {
    // eslint-disable-next-line react-hooks/rules-of-hooks -- liste fixe
    useAction(a.id, () => {
      const m = moreActions.find((x) => x.id === a.menu);
      if (m && !m.disabled) m.run();
    });
  }
  const [cheatOpen, setCheatOpen] = useState(false);
  useAction("help.cheatsheet", () => setCheatOpen((o) => !o));
  useAction("help.open", () => setView("help"));
  // Raccourcis modifiés (réglage partagé) et raccourcis système.
  useEffect(() => setOverridesJson(settingsValues.shortcuts), [settingsValues.shortcuts]);
  useEffect(() => {
    void syncSystemShortcuts(settingsValues.shortcuts_system === "true").then((refused) => {
      if (refused.length) toast.show(t("shortcuts.systemRefused", { list: refused.join(", ") }), undefined, "error");
    });
  }, [settingsValues.shortcuts_system, settingsValues.shortcuts]); // eslint-disable-line react-hooks/exhaustive-deps
  // Réglages repris d'un autre ordinateur : relus.
  useEffect(() => onEvent("settings:changed", () => void getSettings().then(setSettingsValues).catch(() => {})), []);



  const platformClass = isMac ? "platform-macos" : "platform-other";
  const dbError = status && !status.database_ok ? status.database_error : null;

  return (
    <div className={`app ${platformClass} ${sidebarCollapsed || tight ? "sidebar-collapsed" : ""}`}>
      <Sidebar current={view === "setlist" ? "sets" : view} onSelect={setView} collapsed={sidebarCollapsed || tight} onToggleCollapsed={() => setSidebarCollapsed((c) => !c)} tree={folderTree} badges={{ inbox: online.inbox, review: online.review, duplicates: dupCount, watch: wishCount, settings: genreProps }}
        onDropTracks={(ids) => setPlaylistDialog(ids)}
        playlists={sidePlaylists}
        openPlaylistId={query.playlist ?? null}
        onOpenPlaylist={openPlaylistById}
        onDropOnPlaylist={(id, ids) => void dropOnPlaylist(id, ids)} />
      <TopBar
        onSearchOnline={() => void searchOnline()}
        onlineQueued={online.queued}
        onlineCoreOffline={online.offline}
        onRename={() => setDialog("rename")}
        renameDisabled={selection.size === 0}
        moreActions={moreActions}
        updateVersion={updateFound?.latest ?? null}
        onOpenUpdate={() => setUpdateOpen(true)}
        search={query.search}
        onSearchChange={(search) => {
          setQuery((q) => ({ ...q, search }));
          if (view !== "library") setView("library");
        }}
        resolvedTheme={resolved}
        onToggleTheme={() => changeTheme(resolved === "dark" ? "light" : "dark")}
        detailOpen={detailOpen}
        onToggleDetail={() => setDetailOpen((o) => !o)}
        tasks={tasks.list}
        runningTasks={tasks.running.length}
        modKey={modKey}
        onPlayTrack={(id) => void playTrack(id)}
        onToast={toast.show}
        previewBlocked={() => cont.active && !settingsValues.audio_headphone_output}
        onImportLink={(u) => setImportUrl(u)}
        onApplyFilters={(patch) => {
          setQuery((q) => ({ ...q, ...patch }));
          if (view !== "library") setView("library");
        }}
      />
      <div className="workspace">
        <main className="main" id="main">
          {dbError && (
            <div className="banner-error" role="alert">
              <AlertTriangle size={20} aria-hidden />
              <div>
                <strong>{t("errors.title")}</strong>
                <div>{t(`errors.${dbError.code}`, { defaultValue: t("errors.internal") })}</div>
              </div>
            </div>
          )}
          {view === "library" ? (
            <div
              className={`split${splitOn ? " on" : ""}${splitOn && (split.stacked || narrow) ? " stacked" : ""}`}
              style={splitOn ? ({ "--split-a": `${split.ratio * 100}%` } as React.CSSProperties) : undefined}
            >
            <div className={`split-a${splitOn && activePanel === "a" ? " active" : ""}`} onMouseDown={() => setActivePanel("a")}>
            <LibraryView
              splitOpen={splitOn}
              onToggleSplit={() => setSplit({ ...split, open: !splitOn })}
              onDropTracks={(ids, index, ev, from) => dropTracks(ids, index, ev, from, query, lib.ids, "a")}
              playlistName={query.playlist != null && openPlaylist?.id === query.playlist ? openPlaylist.name : null}
              query={query}
              onQueryChange={setQuery}
              ids={lib.ids}
              rows={lib.rows}
              staleRows={lib.staleRows}
              rowsVersion={lib.rowsVersion}
              needRows={lib.needRows}
              loading={lib.loading}
              roots={lib.roots}
              volumes={lib.volumes}
              selection={selA}
              onSelectionChange={(s) => {
                setActivePanel("a");
                setSelA(s);
              }}
              onActivate={(id) => void playTrack(id)}
              onRowContextMenu={(x, y) => setRowMenu({ x, y })}
              onEditCell={editCell}
              genres={genres}
              reveal={revealed}
              onRevealed={clearRevealed}
              onAddFolder={() => void addFolder()}
              density={density}
              keyNotation={keyNotation}
              onToast={toast.show}
            />
            </div>
            {splitOn && (
              <>
                <div
                  className="split-sep"
                  role="separator"
                  aria-orientation={split.stacked || narrow ? "horizontal" : "vertical"}
                  title={t("split.sepHint")}
                  onDoubleClick={() => setSplit({ ...split, ratio: 0.5 })}
                  onMouseDown={(e) => {
                    const box = (e.currentTarget.parentElement as HTMLElement).getBoundingClientRect();
                    const vertical = split.stacked || narrow;
                    const move = (ev: MouseEvent) => {
                      const r = vertical ? (ev.clientY - box.top) / box.height : (ev.clientX - box.left) / box.width;
                      setSplitState((s) => ({ ...s, ratio: Math.max(0.2, Math.min(0.8, r)) }));
                    };
                    const up = () => {
                      window.removeEventListener("mousemove", move);
                      window.removeEventListener("mouseup", up);
                      setSplitState((s) => {
                        saveSplit(s);
                        return s;
                      });
                    };
                    window.addEventListener("mousemove", move);
                    window.addEventListener("mouseup", up);
                  }}
                />
                <SplitPanel
                  state={split}
                  onChange={setSplit}
                  roots={lib.roots}
                  active={activePanel === "b"}
                  onFocus={() => setActivePanel("b")}
                  selection={selB}
                  onSelectionChange={(s) => {
                    setActivePanel("b");
                    setSelB(s);
                  }}
                  onPlay={(id) => void playTrack(id)}
                  onRowContextMenu={(x, y) => setRowMenu({ x, y })}
                  density={density}
                  keyNotation={keyNotation}
                  onDropTracks={(ids, index, ev, from, q, shown) => dropTracks(ids, index, ev, from, q, shown, "b")}
                  onSwap={() => {
                    const other = sourceQuery(split.source, split.query, lib.roots);
                    void playlistsList().then((pls) => {
                      setSplit({ ...split, source: sourceOf(query, pls, lib.roots), query: { ...query, playlist: null, folder: null, rootId: null } });
                      setQuery(other);
                    });
                  }}
                  onShowInOther={() => setQuery(sourceQuery(split.source, split.query, lib.roots))}
                  onClose={() => {
                    setSplit({ ...split, open: false });
                    setActivePanel("a");
                  }}
                  onToast={toast.show}
                />
              </>
            )}
            </div>
          ) : view === "folders" ? (
            <FoldersView roots={lib.roots} onAddFolder={() => void addFolder()} onChanged={() => void lib.refresh()} onToast={toast.show} />
          ) : view === "review" ? (
            <ReviewView onToast={toast.show} onDone={(r) => reportDone(r, "edit.saved")} playingId={player.trackId} playing={player.playing} onPlay={(id) => void playTrack(id)} onToggle={togglePlay} />
          ) : view === "duplicates" ? (
            <DuplicatesView
              playingId={player.trackId}
              playing={player.playing}
              onPlay={(id) => void playTrack(id)}
              onToggle={togglePlay}
              onDone={reportDone}
              onToast={(text) => toast.show(text)}
            />
          ) : view === "playlists" ? (
            <PlaylistsView
              selection={selectedIdList}
              onToast={toast.show}
              onOpen={(p) => {
                setOpenPlaylist(p);
                setQuery({ ...emptyQuery, playlist: p.id });
                setView("library");
              }}
            />
          ) : view === "studio" ? (
            <StudioView pair={studioPair} selection={orderedSelection()} keyNotation={keyNotation} onToast={toast.show} />
          ) : view === "sets" || view === "setlist" ? (
            <div className="sets-hub">
              <div className="segmented sets-hub-tabs" role="tablist" aria-label={t("setsHub.title")}>
                {(["sets", "setlist"] as const).map((k) => (
                  <button key={k} role="tab" aria-pressed={view === k} aria-selected={view === k} onClick={() => setView(k)}>
                    {t(`setsHub.${k}`)}
                  </button>
                ))}
                <span className="muted small">{t(`setsHub.hint.${view}`)}</span>
              </div>
              {view === "setlist" ? (
                <SetlistView
                  selection={orderedSelection()}
                  keyNotation={keyNotation}
                  onPlay={(id) => void playTrack(id)}
                  onContinuous={(ids) => void continuousStart(ids).then(() => setView("continuous"))}
                  onExport={(ids) => setExportIds(ids)}
                  onTestTransition={(a, b) => {
                    setStudioPair([a, b]);
                    setView("studio");
                  }}
                  onToast={toast.show}
                />
                  ) : (
                <SetsView pool={lib.ids} selection={selectedIdList} keyNotation={keyNotation} values={settingsValues} onPlay={(id) => void playTrack(id)} onToast={toast.show} />
              )}
            </div>
          ) : view === "continuous" ? (
            <ContinuousView
              selection={orderedSelection()}
              locked={settingsValues.continuous_locked !== "false"}
              onLockedChange={(v) => changeSetting("continuous_locked", v ? "true" : "false")}
              onStart={() => void startContinuous()}
              onToast={toast.show}
              values={settingsValues}
              onSettingChange={changeSetting}
              keyNotation={keyNotation}
            />
          ) : view === "djedit" ? (
            <DjEditView selection={selectedIdList} onToast={toast.show} onCreated={(tid) => selectCreated([tid])} />
          ) : view === "silence" ? (
            <SilenceView selection={selectedIdList} player={player} onToast={toast.show} onOpenTrack={(id) => { setView("library"); selectCreated([id]); }} />
          ) : view === "camelot" ? (
            <CamelotView
              selection={selectedIdList}
              onPlay={(id) => void playTrack(id)}
              onShowInLibrary={(keys) => {
                setQuery({ ...emptyQuery, keys });
                setView("library");
              }}
              onToast={toast.show}
            />
          ) : view === "structure" ? (
            <StructureView selection={selectedIdList} player={player} onToast={toast.show} />
          ) : view === "remaster" ? (
            <RemasterView
              selection={selectedIdList}
              playingId={player.trackId}
              onToast={toast.show}
              onOpenTrack={(tid) => {
                setSelection(new Set([tid]));
                setView("library");
              }}
            />
          ) : view === "help" ? (
            <HelpView anchor={helpAnchor} />
          ) : view === "stats" ? (
            <StatsView />
          ) : view === "watch" ? (
            <WatchView
              values={settingsValues}
              onSettingChange={changeSetting}
              onToast={toast.show}
              onOpenSettings={() => setView("settings")}
              onWishlistChanged={refreshWish}
              playingKey={player.external?.key ?? null}
              playing={player.playing}
              onPlayPreview={(items, keys, index) => playPreview(items, keys, index)}
              onTogglePlay={togglePlay}
            />
          ) : view === "quarantine" ? (
            <QuarantineView onDone={reportDone} onToast={toast.show} />
          ) : view === "health" ? (
            <HealthView
              onOpen={(key) => {
                setQuery({ ...emptyQuery, health: key });
                setView("library");
              }}
              onGo={setView}
              onRename={(ids) => {
                setRenameIds(ids);
                setDialog("rename");
              }}
              onDone={reportDone}
              onToast={toast.show}
            />
          ) : view === "inbox" ? (
            <InboxView
              onToast={(m) => toast.show(m)}
              roots={lib.roots}
              lastTarget={settingsValues.inbox_last_target ?? ""}
              autoTarget={settingsValues.inbox_auto_target ?? ""}
              onAutoTarget={(v) => {
                save("inbox_auto_target", v);
                setSettingsValues((s) => ({ ...s, inbox_auto_target: v }));
              }}
              onAddInbox={async () => {
                const p = await pickFolder(t("onboarding.inboxPick"));
                if (p) {
                  await libraryAddRoot(p, "inbox").catch(() => toast.show(t("library.notAFolder"), undefined, "error"));
                  void lib.refresh();
                }
              }}
              onDone={(r, key) => {
                reportDone(r, key);
                void getSettings().then(setSettingsValues);
              }}
            />
          ) : (
            <OtherView
              view={view}
              settings={{
                onOpenUpdate: () => setUpdateOpen(true),
                theme,
                resolvedTheme: resolved,
                onThemeChange: changeTheme,
                language,
                onLanguageChange: changeLanguage,
                density,
                keyNotation,
                onSettingChange: changeSetting,
                values: settingsValues,
                onExport: async () => {
                  try {
                    if (await databaseExport(t("settings.export"))) toast.show(t("settings.exported"));
                  } catch {
                    toast.show(t("errors.internal"), undefined, "error");
                  }
                },
                onImport: async () => {
                  try {
                    if (await databaseImport(t("settings.import"))) toast.show(t("settings.imported"));
                  } catch (e) {
                    toast.show(isCoreError(e) ? t(`errors.${e.code}`, { defaultValue: e.detail }) : t("errors.internal"), undefined, "error");
                  }
                },
                version: status?.version ?? "",
                onToast: toast.show,
                selection: selectedIdList,
                onOpenRekordboxList: (kind) => {
                  setQuery({ ...emptyQuery, rekordbox: kind });
                  setView("library");
                },
              }}
            />
          )}
        </main>
        {detailOpen && view !== "studio" && view !== "continuous" && (!overlay || (selection.size > 0 && (view === "library" || view === "inbox"))) && (
          <DetailPanel
            selected={selectedRows}
            selectionSize={selection.size}
            keyNotation={keyNotation}
            genres={genres}
            onEdit={(c) => {
              // Genre saisi : écriture du catalogue ; genre inconnu : proposé à l'ajout, pas écrit.
              if (typeof c.genre === "string") {
                const known = catalogGenre(c.genre, genres);
                if (!known) {
                  // La liste des genres se modifie uniquement dans Réglages › Genres.
                  toast.show(t("genres.unknown", { name: c.genre.trim() }), undefined, "error");
                  return;
                }
                c = { ...c, genre: known };
              }
              void applyEdit([...selection], c);
            }}
            onAddArtist={(name) => void addArtist(name)}
            onLock={(f, l) => void lockFields(f, l)}
            onPickCover={() => void pickCover()}
            onPasteCover={() => void pasteCover()}
            revision={revision}
            futureName={futureName}
            onManualSearch={() => setManualSearch(true)}
            onPrepTool={(kind) => selectedRows[0] && setPrepDialog({ kind, row: selectedRows[0] })}
            onConvert={() => selectedRows[0] && setConvertIds([selectedRows[0].id])}
          />
        )}
      </div>
      {manualSearch && selectedRows.length === 1 && (
        <ManualSearchPanel
          trackId={selectedRows[0].id}
          current={selectedRows[0]}
          hasCover={selectedRows[0].coverCount > 0}
          onClose={() => setManualSearch(false)}
          onDone={(r) => reportDone(r, "edit.saved")}
        />
      )}
      {cropRequest && (
        <CropEditor
          src={cropRequest.src}
          onCancel={() => setCropRequest(null)}
          onConfirm={async (edit) => {
            const req = cropRequest;
            setCropRequest(null);
            try {
              const p = await coverPrepare({ data: req.src.split(",")[1] }, edit);
              await applyEdit(req.ids, { cover: p.cover });
            } catch {
              toast.show(t("edit.coverUnreadable"), undefined, "error");
            }
          }}
        />
      )}
      {paletteOpen && (
        <CommandPalette
          actions={paletteActions}
          onClose={() => setPaletteOpen(false)}
          onTrack={(r) => {
            setView("library");
            setQuery((q) => ({ ...q, search: "", folder: null }));
            setSelection(new Set([r.id]));
          }}
        />
      )}
      {dialog === "rename" && (
        <RenameDialog
          ids={renameIds ?? selectedIdList}
          template={renameTemplate}
          saved={savedTemplates}
          onSaveTemplates={(tpl, list) => {
            setRenameTemplate(tpl);
            setSavedTemplates(list);
            save("rename_template", tpl);
            save("rename_templates", JSON.stringify(list));
          }}
          onClose={() => {
            setDialog(null);
            setRenameIds(null);
          }}
          onDone={(r) => reportDone(r, "rename.done")}
        />
      )}
      {dialog === "clean" && (
        <CleanDialog
          ids={selectedIdList}
          initial={cleanRules}
          onSaveRules={(r) => {
            setCleanRules(r);
            save("clean_rules", JSON.stringify(r));
          }}
          onClose={() => setDialog(null)}
          onDone={(r) => reportDone(r, "edit.saved")}
        />
      )}
      {dialog === "parse" && (
        <ParseDialog
          ids={selectedIdList}
          initial={parsePattern}
          onSavePattern={(p) => {
            setParsePattern(p);
            save("parse_pattern", p);
          }}
          onClose={() => setDialog(null)}
          onDone={(r) => reportDone(r, "edit.saved")}
        />
      )}
      <PlayerBar
        keyNotation={keyNotation}
        state={player}
        track={playingRow}
        onToggle={togglePlay}
        onPrev={() => {
          // Comme sur les lecteurs habituels : après 3 s, « précédent » revient au début.
          if (player.positionMs > 3000) playerCommand("seek", 0);
          else step(-1);
        }}
        onNext={() => step(1)}
        modes={modes}
        onRepeat={() => setMode("player_repeat", modes.repeat === "off" ? "all" : modes.repeat === "all" ? "one" : "off")}
        onShuffle={() => {
          shufflePlayed.current = new Set(player.trackId != null ? [player.trackId] : []);
          setMode("player_shuffle", modes.shuffle ? "false" : "true");
        }}
        onAutoNext={() => setMode("player_autonext", modes.autoNext ? "false" : "true")}
        similar={similarQueue != null}
        onSimilar={player.trackId != null && !player.external && !cont.active ? () => void playSimilar() : undefined}
        onBpmTap={() => setBpmTapOpen(true)}
        onShowTrack={showPlaying}
        onSeek={(ms) => playerCommand("seek", ms)}
        onVolume={(v) => playerCommand("volume", v)}
      />
      {moreActions.length > 0 && moveRequest && (
        <MoveDialog ids={moveRequest.ids} target={moveRequest.target} onClose={() => setMoveRequest(null)} onDone={(r) => folderDone(r, "move.done")} />
      )}
      {playlistDialog && <AddToPlaylistDialog ids={playlistDialog} onClose={() => setPlaylistDialog(null)} onDone={(text) => toast.show(text)} />}
      {convertIds && <ConvertDialog ids={convertIds} onClose={() => setConvertIds(null)} onDone={(r) => reportDone(r, "convert.done")} />}
      {pasteOpen && copiedTags && <PasteTagsDialog tags={copiedTags} count={selection.size} onClose={() => setPasteOpen(false)} onPaste={(c) => void applyEdit([...selection], c)} />}
      {artistFixes && <ArtistRepairDialog items={artistFixes} onClose={() => setArtistFixes(null)} onDone={(r) => reportDone(r, "edit.saved")} />}
      {tagsRows && <TagsDialog rows={tagsRows} onClose={() => setTagsRows(null)} onToast={toast.show} />}
      {rowMenu && (
        <RowContextMenu
          x={rowMenu.x}
          y={rowMenu.y}
          onClose={() => setRowMenu(null)}
          items={[
            { id: "play", label: t("rowMenu.play"), disabled: selection.size !== 1, run: () => void playTrack([...selection][0]) },
            { id: "search-online", label: t("topbar.searchOnline"), disabled: selection.size === 0, run: () => void searchOnline() },
            "sep",
            ...["playlist-add", "tags", "usb", "reveal", "cloud-free"].map((id) => moreActions.find((a) => a.id === id)!),
            "sep",
            moreActions.find((a) => a.id === "analyze-qs")!,
            ...["similar", "transition", "remaster", "djedit", "stems"].map((id) => moreActions.find((a) => a.id === id)!),
            "sep",
            { ...moreActions.find((a) => a.id === "quarantine")!, danger: true },
          ]}
        />
      )}
      {tour && (
        <Tour
          key={tour}
          id={tour}
          onClose={() => {
            markTourSeen(tour);
            setTour(null);
          }}
          onNeverAgain={() => {
            markTourSeen(tour);
            setTour(null);
            changeSetting("tours_off", "true");
          }}
        />
      )}
      {tipReady && settingsValues.tips_off !== "true" && <TipOfTheDay onNeverAgain={() => changeSetting("tips_off", "true")} />}
      <NewsPanel onTour={(id) => { const v = TOUR_VIEW[id]; if (v) setView(v as ViewId); setTimeout(() => setTour(id), 400); }} />
      {bugOpen && <BugReportDialog onClose={() => setBugOpen(false)} onToast={toast.show} />}
      {importUrl != null && <ImportPlaylistDialog initialUrl={importUrl || undefined} initialAccount={importAccount ?? undefined} onClose={() => { setImportUrl(null); setImportAccount(null); }} onToast={toast.show} />}
      {contPrompt != null && (
        <Modal title={t("continuous.activeTitle")} onClose={() => setContPrompt(null)}>
          <p>{t("continuous.activeText")}</p>
          <div className="dialog-actions">
            <button className="btn" onClick={() => setContPrompt(null)}>{t("common.cancel")}</button>
            <button className="btn" onClick={() => void continuousAdd([contPrompt], null).then(() => { toast.show(t("continuous.addedEnd")); setContPrompt(null); })}>{t("continuous.addEnd")}</button>
            <button className="btn btn-primary" autoFocus onClick={() => void continuousAdd([contPrompt], 0).then(() => { toast.show(t("continuous.addedNext")); setContPrompt(null); })}>{t("continuous.playNext")}</button>
          </div>
        </Modal>
      )}
      {languagesIds && (
        <LanguagesDialog ids={languagesIds} onClose={() => setLanguagesIds(null)} onDone={(n) => toast.show(t("languages.done", { count: n }))} />
      )}
      {prepDialog?.kind === "similar" && prepDialog.row && (
        <SimilarDialog id={prepDialog.row.id} onClose={() => setPrepDialog(null)} onPlay={(id) => void playTrack(id)} onToast={toast.show} />
      )}
      {prepDialog?.kind === "djedit" && prepDialog.row && (
        <DjEditDialog
          row={prepDialog.row}
          onClose={() => setPrepDialog(null)}
          onToast={toast.show}
          onCreated={(tid) => selectCreated([tid])}
        />
      )}
      {prepDialog?.kind === "stems" && <StemsDialog row={prepDialog.row} onClose={() => setPrepDialog(null)} onToast={toast.show} />}
      {exportIds && (
        <ExportDialog
          ids={exportIds}
          values={settingsValues}
          onClose={() => setExportIds(null)}
          onToast={toast.show}
          onSettings={() => {
            setExportIds(null);
            setView("settings");
          }}
        />
      )}
      {cheatOpen && <Cheatsheet onClose={() => setCheatOpen(false)} />}
      {analyzeIds && (
        <AnalyzeDialog
          ids={analyzeIds}
          onClose={() => setAnalyzeIds(null)}
          onToast={toast.show}
          onNeedStems={() => {
            setAnalyzeIds(null);
            setPrepDialog({ kind: "stems", row: null });
          }}
        />
      )}
      {usbCheckOpen && <UsbCheckDialog onClose={() => setUsbCheckOpen(false)} />}
      {bpmTapOpen && (
        <BpmTapDialog
          track={playingRow}
          onClose={() => setBpmTapOpen(false)}
          onSave={async (bpm) => {
            if (player.trackId != null) await applyEdit([player.trackId], { bpm });
          }}
        />
      )}
      {usbIds && <UsbCopyDialog ids={usbIds} defaultName={t("usb.defaultName")} onClose={() => setUsbIds(null)} onToast={toast.show} />}
      {datesIds && <DatesDialog ids={datesIds} onClose={() => setDatesIds(null)} onDone={(r) => reportDone(r, "dates.repaired")} />}
      {quarantineAsk && (
        <Modal
          title={t("rekordbox.quarantineTitle")}
          onClose={() => setQuarantineAsk(null)}
          footer={
            <>
              <button className="btn" onClick={() => setQuarantineAsk(null)}>{t("common.cancel")}</button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  const ids = quarantineAsk.ids;
                  setQuarantineAsk(null);
                  const r = await quarantineTracks(ids);
                  setSelection(new Set());
                  reportDone(r, "quarantine.done");
                }}
              >
                {t("actions.quarantine")}
              </button>
            </>
          }
        >
          <p className="rekordbox-alert" role="alert">{t("rekordbox.quarantineAlertSelection", { count: quarantineAsk.inRekordbox })}</p>
        </Modal>
      )}
      {nameRequest && <NameDialog title={nameRequest.title} initial={nameRequest.initial} onClose={() => setNameRequest(null)} onSubmit={nameRequest.submit} />}
      {onboarding && (
        <Onboarding
          theme={theme}
          onThemeChange={changeTheme}
          language={language}
          onLanguageChange={changeLanguage}
          onFinish={() => {
            setOnboarding(false);
            changeSetting("onboarding_done", "true");
            void lib.refresh();
          }}
        />
      )}
      {settingsValues.task_overlay !== "false" && <TaskOverlay running={tasks.running} />}
      <BusyIndicator beside={settingsValues.task_overlay !== "false" && tasks.running.length > 0} />
      {updateOpen && <UpdateDialog initial={updateFound} onClose={() => setUpdateOpen(false)} />}
      <DialogHost />
      <Toast toast={toast.toast} onHide={toast.hide} />
    </div>
  );
}
