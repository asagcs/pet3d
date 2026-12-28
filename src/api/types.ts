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
  monitor?: string | null
  rx?: number | null
  ry?: number | null
  physical?: boolean
}

export interface MonitorView {
  id: string
  name: string
  primary: boolean
  scale: number
}

export interface ChatSettings {
  start: number
  end: number
  interval: number
  greetingsOnly: boolean
}

export interface WorkHours {
  enabled: boolean
  days: number[]
  start: string
  end: string
  lunch: {
    enabled: boolean
    start: string
    end: string
  }
}

export interface WorkPreview {
  ok: boolean
  error: string | null
  nextWorkStart: number | null
  nextLunchStart: number | null
  nextLunchEnd: number | null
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
    followUpNotice: boolean
    workHours: WorkHours
  }
  lock: {
    maskOnRemind: boolean
    requireHoldToSkip: boolean
    maskAllDisplays: boolean
  }
  pet: {
    scale: number
    position: PetPosition
    alwaysOnTop: boolean
    clickThrough: boolean
    frameMode: boolean
    bubbleEnabled: boolean
    flirtyDialogue: boolean
    dodge: boolean
    opacity: number
    positionLocked: boolean
    hoverMenu: boolean
    smallTalk: boolean
    chat: ChatSettings
    personality: string
    maxFps: number
  }
  system: {
    autoStart: boolean
    startMinimized: boolean
    firstRunDone: boolean
    autoBackup?: boolean
  }
  activeCharacterId: string
}

export interface MotionRef {
  group: string
  index: number
}

export interface CharacterView {
  id: string
  name: string
  builtin: boolean
  active: boolean
  needsRelink: boolean
  modelUrl: string
  scale: number
  opacity: number
  personality: string
  flirtyDialogue: boolean
  motions: Record<string, MotionRef>
  faces: Record<string, string>
  missingOptional: string[]
}

export interface ModelEntry {
  relative: string
  name: string
}

export interface InspectReport {
  entry: string
  name: string
  files: number
  bytes: number
  missingOptional: string[]
  declared: string[]
}

export interface StageResult {
  token: string
  report: InspectReport
  modelUrl: string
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
  resting: boolean
  running: boolean
  quietUntil: number | null
  away: boolean
  fullscreen: boolean
  pauseReason: string | null
  nextBoundary: number | null
}

export interface ReminderFiredPayload {
  at: number
  durationSeconds: number
  mask: boolean
}

export interface MaskClosedPayload {
  action: 'completed' | 'skipped' | 'snoozed'
}
