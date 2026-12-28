type Battery = EventTarget & { charging: boolean }
type BatteryNavigator = Navigator & { getBattery?: () => Promise<Battery> }

// Both renderers share the same visibility, interaction and battery policy.
export class RenderPower {
  private limit = 60
  private idle = false
  private visible = true
  private timer?: number
  private battery?: Battery
  private events = new AbortController()

  private apply: (fps: number) => void

  constructor(apply: (fps: number) => void) {
    this.apply = apply
    const options = { signal: this.events.signal }
    document.addEventListener('visibilitychange', this.refresh, options)
    window.addEventListener('focus', this.wake, options)
    window.addEventListener('pointerdown', this.wake, options)
    window.addEventListener('pointermove', this.wake, options)
    this.wake()
    void (navigator as BatteryNavigator).getBattery?.().then(battery => {
      if (options.signal.aborted) return
      this.battery = battery
      battery.addEventListener('chargingchange', this.refresh, options)
      this.refresh()
    }).catch(() => { /* WebView may restrict battery information. */ })
  }

  // WebView2 can report document.hidden when another application takes focus.
  // Only the native window knows whether the pet was deliberately hidden.
  setVisible(visible: boolean) {
    if (this.visible === visible) return
    this.visible = visible
    this.refresh()
  }

  setLimit(fps: number) {
    this.limit = fps === 30 ? 30 : 60
    this.refresh()
  }

  wake = () => {
    clearTimeout(this.timer)
    if (this.idle) {
      this.idle = false
      this.refresh()
    }
    this.timer = window.setTimeout(() => {
      this.idle = true
      this.refresh()
    }, 30000)
  }

  refresh = () => {
    if (this.events.signal.aborted) return
    const active = this.battery?.charging === false ? 30 : this.limit
    this.apply(!this.visible ? 0 : this.idle ? 15 : active)
  }

  dispose() {
    clearTimeout(this.timer)
    this.events.abort()
  }
}
