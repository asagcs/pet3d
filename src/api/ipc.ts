import { invoke } from '@tauri-apps/api/core'
import type {
  AppPaths,
  MonitorView,
  PetPosition,
  ReminderStatus,
  Settings,
  CharacterView,
  ModelEntry,
  StageResult,
  WorkHours,
  WorkPreview,
  Task,
  TaskFilter,
  TaskPatch,
  Recurrence,
} from './types'

export const appPaths = () => invoke<AppPaths>('app_paths')
export const frameOk = () => invoke<void>('frame_ok')
export const petReady = () => invoke<void>('pet_ready')
export const appQuit = () => invoke<void>('app_quit')

export const settingsGet = () => invoke<Settings>('settings_get')
export const settingsSet = (patch: Record<string, unknown>) =>
  invoke<Settings>('settings_set', { patch })

export const autostartGet = () => invoke<boolean>('autostart_get')
export const autostartSet = (enabled: boolean) =>
  invoke<void>('autostart_set', { enabled })

export const taskCreate = (
  title: string,
  note?: string,
  priority?: number,
  dueAt?: string | null,
  recurrence: Recurrence = 'none',
) => invoke<Task>('task_create', { title, note, priority, dueAt, recurrence })

export const taskList = (filter: TaskFilter = {}) =>
  invoke<Task[]>('task_list', { filter })

export const taskUpdate = (id: number, patch: TaskPatch) =>
  invoke<Task>('task_update', { id, patch })

export const taskSetStatus = (id: number, status: number) =>
  invoke<Task>('task_set_status', { id, status })

export const taskDelete = (id: number) => invoke<void>('task_delete', { id })

export const taskRestore = (id: number) => invoke<Task>('task_restore', { id })

export const taskReorder = (orderedIds: number[]) =>
  invoke<void>('task_reorder', { orderedIds })

export type QuietPreset = '30m' | '1h' | 'tomorrow' | 'resume'
export const reminderQuiet = (preset: QuietPreset) =>
  invoke<void>('reminder_quiet', { preset })
export const reminderStatus = () => invoke<ReminderStatus>('reminder_status')
export const reminderStart = (intervalMinutes: number) =>
  invoke<void>('reminder_start', { intervalMinutes })
export const reminderStop = () => invoke<void>('reminder_stop')
export const reminderSnooze = (minutes: number) =>
  invoke<void>('reminder_snooze', { minutes })
export const reminderReset = () => invoke<void>('reminder_reset')
export const workHoursPreview = (rules: WorkHours) =>
  invoke<WorkPreview>('work_hours_preview', { rules })
export const reminderAck = (id: number) => invoke<void>('reminder_ack', { id })

export const maskShow = () => invoke<void>('mask_show')
export const quickTask = () => invoke<void>('quick_task')
export const maskCloseAll = () => invoke<void>('mask_close_all')

export const petSetHitArea = (cx: number, cy: number, r: number) =>
  invoke<void>('pet_set_hit_area', { cx, cy, r })
export const petSetIgnoreCursor = (ignore: boolean | null) =>
  invoke<void>('pet_set_ignore_cursor', { ignore })
export const petSavePosition = (x: number, y: number) =>
  invoke<PetPosition>('pet_save_position', { x, y })
export const petSetScale = (scale: number) =>
  invoke<void>('pet_set_scale', { scale })
export const petListMonitors = () => invoke<MonitorView[]>('pet_list_monitors')
export const petPlaceOnMonitor = (monitorId: string | null, reset = false) =>
  invoke<PetPosition>('pet_place_on_monitor', { monitorId, reset })
export const petRecover = () => invoke<void>('pet_recover')

export const panelShow = () => invoke<void>('panel_show')

export const characterList = () => invoke<CharacterView[]>('character_list')
export const characterActive = () => invoke<CharacterView>('character_active')
export const characterPickFolder = () => invoke<string | null>('character_pick_folder')
export const characterScan = (path: string) => invoke<ModelEntry[]>('character_scan', { path })
export const characterStage = (path: string, entry: string) =>
  invoke<StageResult>('character_stage', { path, entry })
export const characterCancel = (token: string) => invoke<void>('character_cancel', { token })
export const characterCommitImport = (token: string, name: string) =>
  invoke<CharacterView>('character_commit_import', { token, name })
export const characterSwitch = (id: string) => invoke<CharacterView>('character_switch', { id })
export const characterCommitSwitch = (id: string) => invoke<Settings>('character_commit_switch', { id })
export const characterSwitchFailed = (id: string) => invoke<void>('character_switch_failed', { id })
export const characterRename = (id: string, name: string) =>
  invoke<CharacterView>('character_rename', { id, name })
export const characterRemove = (id: string) => invoke<void>('character_remove', { id })
export const characterRelink = (id: string, path: string, entry: string) =>
  invoke<CharacterView>('character_relink', { id, path, entry })
