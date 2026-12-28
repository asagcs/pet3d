import { invoke } from '@tauri-apps/api/core'
import type { Achievement } from '../assets/achievements'

export interface Day {
  date: string
  confirmed: number
  shown: number
  snoozed: number
  skipped: number
  completed: number
  tasks: number
}

export interface Report {
  days: Day[]
  points: number
  pendingId: number | null
  achievements: Achievement[]
}

export const progressReport = () => invoke<Report>('progress_report')
export const achievementSetEnabled = (id: string, enabled: boolean) =>
  invoke<void>('achievement_set_enabled', { id, enabled })
