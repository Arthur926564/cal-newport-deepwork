// The only module that talks to the backend.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { BlockEntry } from "../bindings/BlockEntry";
import type { Calendar } from "../bindings/Calendar";
import type { DayPlan } from "../bindings/DayPlan";
import type { Enforcement } from "../bindings/Enforcement";
import type { EntryKind } from "../bindings/EntryKind";
import type { Draft } from "../bindings/Draft";
import type { Goal } from "../bindings/Goal";
import type { ImportResult } from "../bindings/ImportResult";
import type { ItemText } from "../bindings/ItemText";
import type { Preview } from "../bindings/Preview";
import type { ReviewData } from "../bindings/ReviewData";
import type { ReviewInput } from "../bindings/ReviewInput";
import type { ShutdownItem } from "../bindings/ShutdownItem";
import type { ShutdownState } from "../bindings/ShutdownState";
import type { WeeklyReview } from "../bindings/WeeklyReview";
import type { Scoreboard } from "../bindings/Scoreboard";
import type { WeekTarget } from "../bindings/WeekTarget";
import type { EndedSession } from "../bindings/EndedSession";
import type { NewSession } from "../bindings/NewSession";
import type { OpenSession } from "../bindings/OpenSession";
import type { Session } from "../bindings/Session";
import type { SessionLog } from "../bindings/SessionLog";
import type { Settings } from "../bindings/Settings";
import type { Recurring } from "../bindings/Recurring";
import type { RecurringChange } from "../bindings/RecurringChange";
import type { Repeat } from "../bindings/Repeat";

export interface AppInfo {
  version: string;
  dataDir: string;
  /** Built from the repo: separate data and dry-run blocking. */
  dev: boolean;
}

export interface SavedSettings {
  settings: Settings;
  hotkeyErrors: string[];
}

/** Topics the backend emits after writes, plus UI requests coming from the tray or CLI. */
export type ChangeTopic =
  | "sessions"
  | "settings"
  | "scoreboard"
  | "plan"
  | "shutdown"
  | "review"
  | "blocking"
  | "mini"
  | "focus-start"
  | "focus-end";

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<SavedSettings>("save_settings", { settings }),

  currentSession: () => invoke<OpenSession | null>("session_current"),
  startSession: (session: NewSession) => invoke<OpenSession>("session_start", { session }),
  pauseSession: () => invoke<OpenSession>("session_pause"),
  resumeSession: () => invoke<OpenSession>("session_resume"),
  endSession: (abandoned: boolean) => invoke<EndedSession>("session_end", { abandoned }),
  logSession: (id: string, entry: SessionLog) => invoke<Session>("session_log", { id, entry }),
  awaitingLog: () => invoke<EndedSession[]>("session_awaiting_log"),
  recentSessions: (limit: number) => invoke<Session[]>("session_recent", { limit }),
  deleteSession: (id: string) => invoke<null>("session_delete", { id }),
  recordDistraction: (note = "") => invoke<null>("distraction_record", { note }),

  scoreboard: () => invoke<Scoreboard>("scoreboard_load"),
  setGoal: (statement: string) => invoke<Goal>("goal_set", { statement }),
  goalHistory: () => invoke<Goal[]>("goal_history"),
  setTarget: (minutes: number, weekOf?: string) =>
    invoke<WeekTarget>("target_set", { minutes, weekOf: weekOf ?? null }),

  loadPlan: (date?: string, revision?: number) =>
    invoke<DayPlan>("plan_load", { date: date ?? null, revision: revision ?? null }),
  savePlan: (date: string, blocks: Draft[]) => invoke<null>("plan_save", { date, blocks }),
  replan: () => invoke<number>("plan_replan"),
  startBlock: (blockId: string) => invoke<OpenSession>("plan_start_block", { blockId }),
  addBlock: (date: string, block: Draft) => invoke<null>("plan_add_block", { date, block }),
  removeBlock: (date: string, blockId: string) =>
    invoke<null>("plan_remove_block", { date, blockId }),

  /** Imported timetables (D29). `calendarId` previews or applies an update of that one. */
  calendarList: () => invoke<Calendar[]>("calendar_list"),
  calendarPreview: (content: string, fileName: string, calendarId?: string) =>
    invoke<Preview>("calendar_preview", { content, fileName, calendarId }),
  calendarImport: (content: string, fileName: string, calendarId?: string) =>
    invoke<ImportResult>("calendar_import", { content, fileName, calendarId }),
  calendarRemove: (id: string) => invoke<void>("calendar_remove", { id }),
  recurringList: () => invoke<Recurring[]>("recurring_list"),
  /** Make a block of `date`'s plan repeat weekly from that day. */
  recurringCreate: (date: string, blockId: string, repeat: Repeat) =>
    invoke<RecurringChange>("recurring_create", { date, blockId, repeat }),
  /** Give the rule this block's title, kind and times; upcoming untouched copies follow. */
  recurringUpdate: (id: string, date: string, blockId: string, repeat: Repeat) =>
    invoke<RecurringChange>("recurring_update", { id, date, blockId, repeat }),
  /** Stop repeating from `from` on (that day's copy goes too). */
  recurringStop: (id: string, from: string) =>
    invoke<RecurringChange>("recurring_stop", { id, from }),

  shutdownState: () => invoke<ShutdownState>("shutdown_state"),
  shutdownCheck: (itemId: string, checked: boolean) =>
    invoke<null>("shutdown_check", { itemId, checked }),
  shutdownComplete: () => invoke<null>("shutdown_complete"),
  shutdownReopen: () => invoke<null>("shutdown_reopen"),
  shutdownSetItems: (items: ItemText[]) => invoke<ShutdownItem[]>("shutdown_set_items", { items }),

  review: () => invoke<ReviewData>("review_load"),
  saveReview: (input: ReviewInput, complete: boolean) =>
    invoke<WeeklyReview>("review_save", { input, complete }),
  blockingStatus: () => invoke<Enforcement | null>("blocking_status"),
  /** Turn the site-blocking helper on; the system asks for the password. */
  helperEnable: () => invoke<void>("helper_enable"),
  blocklist: () => invoke<BlockEntry[]>("blocklist_list"),
  addBlockEntry: (kind: EntryKind, value: string) =>
    invoke<BlockEntry>("blocklist_add", { kind, value }),
  setBlockEntryEnabled: (id: string, enabled: boolean) =>
    invoke<null>("blocklist_set_enabled", { id, enabled }),
  removeBlockEntry: (id: string) => invoke<null>("blocklist_remove", { id }),
  exportJson: () => invoke<string>("data_export_json"),
  exportCsv: () => invoke<string>("data_export_csv"),
  importJson: (content: string) =>
    invoke<{ rows: number; backup: string }>("data_import_json", { content }),
  /** Which window this page runs in: "main" or "mini". */
  windowLabel: () => getCurrentWindow().label,
  toggleMini: () => invoke<boolean>("mini_toggle"),
  miniVisible: () => invoke<boolean>("mini_visible"),
  showMain: () => invoke<null>("show_main"),

  /** Subscribe to backend changes; returns an unsubscribe function. */
  onChanged(handler: (topic: ChangeTopic) => void): () => void {
    const pending = listen<ChangeTopic>("changed", (e) => handler(e.payload));
    return () => void pending.then((stop) => stop());
  },
};
