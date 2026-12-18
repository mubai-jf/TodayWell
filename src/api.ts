import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type {
  Entry,
  EntryInput,
  EntryPatch,
  ProfileState,
  Title,
  ImportResult,
  AccountState,
  SyncState,
  TraySummary,
} from './types'

export interface BackupExportResult {
  canceled: boolean
  filePath?: string
}

export interface BackupImportResult extends Partial<ImportResult> {
  canceled: boolean
}

export interface FocusEntryPayload {
  entryId?: string
  date?: string
  kind?: 'todo' | 'note'
}

export interface LevelUpPayload {
  level: number
  new_titles: Title[]
}

export interface ReminderFiredItem {
  id: string
  title: string
  date: string
  time: string | null
}

export interface ReminderFiredPayload {
  headline: string
  items: ReminderFiredItem[]
}

export const api = {
  entries: {
    listMonth: (year: number, month: number) =>
      invoke<Entry[]>('entries_list_month', { year, month }),
    listByDate: (date: string) => invoke<Entry[]>('entries_list_by_date', { date }),
    listOverdue: (today: string, nowTime: string) =>
      invoke<Entry[]>('entries_list_overdue', { today, nowTime }),
    create: (input: EntryInput) => invoke<Entry>('entries_create', { input }),
    update: (id: string, patch: EntryPatch) => invoke<Entry>('entries_update', { id, patch }),
    remove: (id: string) => invoke<null>('entries_remove', { id }),
    setDone: (id: string, done: boolean) => invoke<Entry>('entries_set_done', { id, done }),
    onChanged: (cb: () => void): Promise<UnlistenFn> => listen('entries:changed', () => cb()),
  },
  settings: {
    get: <T>(key: string, fallback: T) =>
      invoke<T>('settings_get', { key, fallback }),
    set: (key: string, value: unknown) =>
      invoke<null>('settings_set', { key, value }),
  },
  autostart: {
    get: () => invoke<boolean>('autostart_get'),
    set: (enabled: boolean) => invoke<null>('autostart_set', { enabled }),
  },
  backup: {
    export: () => invoke<BackupExportResult>('backup_export'),
    import: () => invoke<BackupImportResult>('backup_import'),
  },
  profile: {
    get: () => invoke<ProfileState>('profile_get'),
    setTitle: (titleId: string) =>
      invoke<ProfileState>('profile_set_title', { titleId }),
    onChanged: (cb: (s: ProfileState) => void): Promise<UnlistenFn> =>
      listen<ProfileState>('profile:changed', (e) => cb(e.payload)),
    onLevelUp: (cb: (p: LevelUpPayload) => void): Promise<UnlistenFn> =>
      listen<LevelUpPayload>('profile:level-up', (e) => cb(e.payload)),
  },
  widget: {
    setVisible: (visible: boolean) => invoke<null>('widget_set_visible', { visible }),
    pointerInside: () => invoke<boolean>('widget_pointer_inside'),
    openMain: (entryId?: string, date?: string) =>
      invoke<null>('widget_open_main', { entryId, date }),
  },
  account: {
    state: () => invoke<AccountState>('account_state'),
    register: (phone: string, password: string) =>
      invoke<AccountState>('account_register', { phone, password }),
    login: (phone: string, password: string) =>
      invoke<AccountState>('account_login', { phone, password }),
    changePassword: (password: string) =>
      invoke<null>('account_change_password', { password }),
    savedPassword: () => invoke<string>('account_saved_password'),
    logout: () => invoke<AccountState>('account_logout'),
    setSyncEnabled: (enabled: boolean) =>
      invoke<AccountState>('sync_set_enabled', { enabled }),
  },
  sync: {
    state: () => invoke<SyncState>('sync_state'),
    now: () => invoke<SyncState>('sync_now'),
    onChanged: (cb: () => void): Promise<UnlistenFn> => listen('sync:changed', () => cb()),
  },
  reminders: {
    current: () => invoke<ReminderFiredPayload>('reminder_current'),
    show: (height: number) => invoke<null>('reminder_popup_show', { height }),
    dismiss: () => invoke<null>('reminder_dismiss'),
    onFired: (cb: (p: ReminderFiredPayload) => void): Promise<UnlistenFn> =>
      listen<ReminderFiredPayload>('reminder:fired', (e) => cb(e.payload)),
  },
  tray: {
    summary: () => invoke<TraySummary>('tray_summary'),
    action: (action: string) => invoke<null>('tray_action', { action }),
  },
  app: {
    onFocusEntry: (cb: (p: FocusEntryPayload) => void): Promise<UnlistenFn> =>
      listen<FocusEntryPayload>('app:focus-entry', (e) => cb(e.payload)),
  },
}
