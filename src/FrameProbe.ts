// Sample only our own WebGL canvas, immediately after a requested frame.
// A completed render call alone does not prove that the model was drawn.
export class FrameProbe {
  private pending = false
  private sample?: CanvasRenderingContext2D | null

  constructor(private acknowledge: () => void) {}

  request() {
    this.pending = true
  }

  rendered(canvas: HTMLCanvasElement) {
    if (!this.pending) return
    this.pending = false
    if (!canvas.width || !canvas.height) return
    if (this.sample === undefined) {
      const small = document.createElement('canvas')
      small.width = small.height = 24
      this.sample = small.getContext('2d', { willReadFrequently: true })
    }
    if (this.sample) {
      try {
        this.sample.clearRect(0, 0, 24, 24)
        this.sample.drawImage(canvas, 0, 0, 24, 24)
        const pixels = this.sample.getImageData(0, 0, 24, 24).data
        if (!hasVisiblePixels(pixels)) return
      } catch {
        // If readback is unsupported, monitor frame delivery only.
        this.sample = null
      }
    }
    this.acknowledge()
  }
}

export function hasVisiblePixels(pixels: Uint8ClampedArray) {
  let count = 0
  for (let i = 3; i < pixels.length; i += 4) {
    if (pixels[i]! > 24 && ++count >= 3) return true
  }
  return false
}
