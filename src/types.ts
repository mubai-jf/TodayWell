export type EntryKind = 'todo' | 'note'

export interface Entry {
  id: string
  kind: EntryKind
  date: string
  time: string | null
  title: string
  content: string
  reminder_at: number | null
  reminder_fired: number
  done_at: number | null
  xp_awarded_at: number | null
  deleted_at: number | null
  created_at: number
  updated_at: number
}

export interface EntryInput {
  kind: EntryKind
  date: string
  time?: string | null
  title?: string
  content?: string
  reminder_at?: number | null
}

export type EntryPatch = Partial<
  Pick<Entry, 'date' | 'time' | 'title' | 'content' | 'reminder_at' | 'done_at'>
>

export interface Title {
  id: string
  name: string
  min_level: number
}

export interface ProfileState {
  xp: number
  level: number
  level_start_xp: number
  next_level_xp: number
  is_max_level: boolean
  current_title_id: string
  unlocked_title_ids: string[]
  titles: Title[]
  weekly_done_count: number
  weekly_limit: number
}

export interface BackupProfile {
  xp: number
  selected_title: string | null
  last_record_bonus_date?: string | null
}

export interface BackupFile {
  schemaVersion: 1
  exportedAt: number
  entries: Entry[]
  profile?: BackupProfile
}

export interface ImportResult {
  created: number
  updated: number
  skipped: number
}

export interface AccountState {
  logged_in: boolean
  phone: string | null
  sync_enabled: boolean
}

export interface SyncState {
  enabled: boolean
  syncing: boolean
  last_sync_at: number | null
  last_error: string
  conflicts: number
  server_url: string
}

export interface TraySummary {
  todo_done: number
  todo_total: number
  note_total: number
  widget_visible: boolean
  autostart: boolean
}
