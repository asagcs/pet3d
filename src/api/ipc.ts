import { invoke } from '@tauri-apps/api/core'
import type {
  AppPaths,
  ReminderStatus,
  Settings,
  Task,
  TaskFilter,
  TaskPatch,
} from './types'

export const appPaths = () => invoke<AppPaths>('app_paths')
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
) => invoke<Task>('task_create', { title, note, priority, dueAt })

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

export const reminderStatus = () => invoke<ReminderStatus>('reminder_status')
export const reminderStart = (intervalMinutes: number) =>
  invoke<void>('reminder_start', { intervalMinutes })
export const reminderStop = () => invoke<void>('reminder_stop')
export const reminderSnooze = (minutes: number) =>
  invoke<void>('reminder_snooze', { minutes })
export const reminderReset = () => invoke<void>('reminder_reset')
export const reminderAck = () => invoke<void>('reminder_ack')

export const maskShow = (durationSeconds: number) =>
  invoke<void>('mask_show', { durationSeconds })
export const maskCloseAll = () => invoke<void>('mask_close_all')

export const petSetHitArea = (cx: number, cy: number, r: number) =>
  invoke<void>('pet_set_hit_area', { cx, cy, r })
export const petSetIgnoreCursor = (ignore: boolean) =>
  invoke<void>('pet_set_ignore_cursor', { ignore })
export const petSavePosition = (x: number, y: number) =>
  invoke<void>('pet_save_position', { x, y })
export const petSetScale = (scale: number) =>
  invoke<void>('pet_set_scale', { scale })

export const panelShow = () => invoke<void>('panel_show')
