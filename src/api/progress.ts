import { invoke } from '@tauri-apps/api/core'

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
}

export const progressReport = () => invoke<Report>('progress_report')
