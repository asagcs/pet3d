export interface AppPaths {
  exeDir: string
  dataDir: string
  dbPath: string
  settingsPath: string
  writable: boolean
  fallback: boolean
}

export interface PetPosition {
  x: number | null
  y: number | null
}

export interface Settings {
  schemaVersion: number
  reminder: {
    detectIdle: boolean
    quietFullscreen: boolean
    advanceNotice: boolean
    enabled: boolean
    intervalMinutes: number
    durationSeconds: number
    snoozeMinutes: number
    sound: boolean
    systemNotify: boolean
  }
  lock: {
    maskOnRemind: boolean
    requireHoldToSkip: boolean
    maskAllDisplays: boolean
  }
  pet: {
    renderMode: 'live2d' | '3d'
    scale: number
    position: PetPosition
    alwaysOnTop: boolean
    clickThrough: boolean
    frameMode: boolean
    bubbleEnabled: boolean
    flirtyDialogue: boolean
    maxFps: number
  }
  system: {
    autoStart: boolean
    startMinimized: boolean
    firstRunDone: boolean
  }
}

export type Recurrence = 'none' | 'daily' | 'weekdays' | 'weekly'

export interface Task {
  recurrence: Recurrence
  id: number
  title: string
  note: string
  status: number
  priority: number
  dueAt: string | null
  sortOrder: number
  createdAt: string
  updatedAt: string
  completedAt: string | null
  deletedAt: string | null
}

export interface TaskFilter {
  status?: number
  keyword?: string
  includeDeleted?: boolean
}

export interface TaskPatch {
  recurrence?: Recurrence
  title?: string
  note?: string
  priority?: number
  dueAt?: string | null
}

export interface ReminderStatus {
  enabled: boolean
  intervalMinutes: number
  nextAt: number | null
  running: boolean
  quietUntil: number | null
  away: boolean
  fullscreen: boolean
}

export interface ReminderFiredPayload {
  at: number
  durationSeconds: number
  mask: boolean
}

export interface MaskClosedPayload {
  action: 'completed' | 'skipped' | 'snoozed'
}
