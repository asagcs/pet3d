export type AlertKind = 'notice' | 'break' | 'task'
export type PetAlert = { kind: 'notice' | 'break' } | { kind: 'task'; text: string }

const duration = { notice: 3500, break: 4300, task: 6000 }

export function createReminderQueue(
  present: (alert: PetAlert, ms: number) => void,
  dismiss: () => void,
) {
  const pending: PetAlert[] = []
  let timer: number | undefined

  function advance() {
    const next = pending.shift()
    if (!next) {
      timer = undefined
      return
    }
    const ms = duration[next.kind]
    present(next, ms)
    timer = window.setTimeout(advance, ms)
  }

  function enqueue(alert: PetAlert) {
    pending.push(alert)
    if (timer === undefined) advance()
  }

  function clear() {
    pending.length = 0
    if (timer === undefined) return
    window.clearTimeout(timer)
    timer = undefined
    dismiss()
  }

  return { enqueue, clear, active: () => timer !== undefined }
}
