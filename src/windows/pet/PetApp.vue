<script setup lang="ts">
import { reminderDisplay } from '../../reminderDisplay'
import { FrameProbe } from '../../FrameProbe'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Menu } from '@tauri-apps/api/menu'
import { listen } from '@tauri-apps/api/event'
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import Bubble from '../../components/Bubble.vue'
import TrayMenuBridge from '../../components/TrayMenuBridge.vue'
import * as ipc from '../../api/ipc'
import type { Settings } from '../../api/types'
import { createDialogue } from '../../assets/dialogue'
import { useClickThrough } from '../../composables/useClickThrough'
import { usePetDrag } from '../../composables/usePetDrag'
import { usePetFriendship } from '../../composables/usePetFriendship'
import { usePetRoutine } from '../../composables/usePetRoutine'
import type { Live2DRenderer } from '../../live2d/Live2DRenderer'
import { usePetStore } from '../../stores/pet'
import { useSettingsStore } from '../../stores/settings'
import type { PetRenderer } from '../../three/PetRenderer'

const BASE_3D = { width: 136, height: 160 }
const BASE_2D = { width: 210, height: 260 }

function baseSizeOf(mode: 'live2d' | '3d') {
  return mode === '3d' ? BASE_3D : BASE_2D
}

const canvasRef = ref<HTMLCanvasElement | null>(null)
const settingsStore = useSettingsStore()
const petStore = usePetStore()
const renderMode = ref<'live2d' | '3d'>('live2d')
const width = ref(BASE_2D.width)
const height = ref(BASE_2D.height)
const scale = ref(1)
const frameMode = ref(false)
const clickThrough = ref(true)
const bubbleEnabled = ref(true)
const maxFps = ref(60)

const probe = new FrameProbe(() => { void ipc.frameOk() })
let renderGeneration = 0
let renderer3d: PetRenderer | null = null
let renderer2d: Live2DRenderer | null = null
let unsubs: Array<() => void> = []

// Short windows have too little space above the eyes for a wrapped line.
const flipBubble = computed(() => height.value < 230)

function playMotion(
  name: string,
  opts?: { loop?: boolean; priority?: number },
) {
  if (renderer2d) {
    renderer2d.play(name)
  } else if (renderer3d) {
    const mapped = name === 'tap_head' || name === 'finish' ? 'click_happy' : name
    renderer3d.anim?.play(mapped, opts)
  }
}

function setVisualOffsetX(x: number) {
  if (renderer2d) {
    renderer2d.setVisualOffsetX(x)
  } else {
    renderer3d?.setVisualOffsetX(x)
  }
}

function resizeRenderer() {
  renderer2d?.resize()
  renderer3d?.resize()
}

function disposeRenderers() {
  renderer2d?.dispose()
  renderer2d = null
  renderer3d?.dispose()
  renderer3d = null
}

async function mountRenderer(mode: 'live2d' | '3d') {
  const generation = ++renderGeneration
  disposeRenderers()
  renderMode.value = mode
  await nextTick()
  if (generation !== renderGeneration) return
  const canvas = canvasRef.value
  if (!canvas) return

  if (mode === 'live2d') {
    try {
      const { Live2DRenderer } = await import('../../live2d/Live2DRenderer')
      if (generation !== renderGeneration) return
      const live2d = new Live2DRenderer(canvas, probe)
      renderer2d = live2d
      live2d.setMaxFps(maxFps.value)
      await live2d.load('/live2d/models/Mao/Mao.model3.json')
      return
    } catch (err) {
      if (generation !== renderGeneration) return
      console.warn('[PetApp] Live2D 加载失败，自动回退到 3D 模式:', err)
      disposeRenderers()
      renderMode.value = '3d'
      await nextTick()
    }
  }

  if (generation === renderGeneration && canvasRef.value) {
    const { PetRenderer } = await import('../../three/PetRenderer')
    if (generation !== renderGeneration) return
    const r3d = new PetRenderer(canvasRef.value, probe)
    r3d.setMaxFps(maxFps.value)
    renderer3d = r3d
    await r3d.load('default')
  }
}

function applySettings(s: Settings) {
  const mode = s.pet.renderMode ?? 'live2d'
  const base = baseSizeOf(mode)
  scale.value = s.pet.scale
  frameMode.value = s.pet.frameMode
  clickThrough.value = s.pet.clickThrough
  bubbleEnabled.value = s.pet.bubbleEnabled
  maxFps.value = s.pet.maxFps
  width.value = Math.round(base.width * scale.value)
  height.value = Math.round(base.height * scale.value)
  renderer2d?.setMaxFps(maxFps.value)
  renderer3d?.setMaxFps(maxFps.value)
  resizeRenderer()
}

const drag = usePetDrag({
  onDragStart: () => {
    petStore.dragging = true
    playMotion('drag', { loop: true, priority: 80 })
  },
  onDragEnd: () => {
    petStore.dragging = false
    playMotion('idle', { loop: true })
  },
})

const { dragging, menuOpen } = storeToRefs(petStore)

useClickThrough({
  enabled: clickThrough,
  width,
  height,
  dragging,
  menuOpen,
})

const bond = usePetFriendship(
  text => { if (bubbleEnabled.value) petStore.showBubble(text, 4000) },
  () => playMotion('finish', { loop: false }),
)

const line = createDialogue(
  () => settingsStore.settings?.pet.flirtyDialogue ?? true,
  bond.withUnlocked,
)

const { scheduleIdle, status } = usePetRoutine({
  line,
  playMotion,
  setVisualOffsetX,
  say: message => {
    if (bubbleEnabled.value) petStore.showBubble(message, 3500)
  },
  soundEnabled: () => settingsStore.settings?.reminder.sound ?? true,
})

function onPointerMove(e: PointerEvent) {
  void drag.onPointerMove(e)
  if (!petStore.dragging) {
    renderer2d?.onPointerMove(e.clientX, e.clientY)
  }
}

async function onClick(e: MouseEvent) {
  if (drag.shouldSuppressClick()) return
  let kind: 'tap_head' | 'click_happy' | 'click_annoyed' = 'click_happy'
  if (renderer2d) {
    kind = renderer2d.onClick(e.clientX, e.clientY)
  } else {
    kind = renderer3d?.anim?.onClick() ?? 'click_happy'
  }
  if (!bubbleEnabled.value) return
  const scene = kind === 'click_annoyed' ? 'annoyed' : kind === 'tap_head' ? 'head' : 'click'
  petStore.showBubble(line(scene), 3500)
}

async function onDblClick() {
  if (drag.shouldSuppressClick()) return
  try {
    await ipc.panelShow()
  } catch (e) {
    console.error(e)
  }
}

async function onContextMenu(e: MouseEvent) {
  e.preventDefault()
  petStore.menuOpen = true
  const nextMode = renderMode.value === 'live2d' ? '3d' : 'live2d'
  const switchLabel = nextMode === 'live2d' ? '切换为 Live2D 立绘' : '切换为 3D 模型'
  try {
    const current = status.value ?? await ipc.reminderStatus()
    const display = reminderDisplay(current)
    const menu = await Menu.new({
      items: [
        {
          id: 'reminder_status',
          text: '久坐提醒：' + display.title,
          enabled: false,
        },
        {
          id: 'toggle_pet_reminders',
          text: current.enabled ? '关闭久坐提醒' : '开启久坐提醒',
          action: async () => {
            await settingsStore.patch({ reminder: { enabled: !current.enabled } })
          },
        },
        {
          id: 'panel',
          text: '打开面板',
          action: () => {
            void ipc.panelShow()
          },
        },
        {
          id: 'whisper',
          text: bubbleEnabled.value ? '说句悄悄话' : '说句悄悄话（请先开启气泡）',
          enabled: bubbleEnabled.value,
          action: () => petStore.showBubble(line('whisper'), 4500),
        },
        {
          id: 'confirm_break',
          text: '我已休息',
          action: bond.confirm,
        },
        {
          id: 'switch_mode',
          text: switchLabel,
          action: () => {
            void settingsStore.patch({ pet: { renderMode: nextMode } })
          },
        },
        {
          id: 'hide',
          text: '隐藏桌宠',
          action: async () => {
            await getCurrentWindow().hide()
          },
        },
        {
          id: 'quit',
          text: '退出',
          action: () => {
            void ipc.appQuit()
          },
        },
      ],
    })
    await menu.popup()
  } catch (err) {
    console.warn('菜单失败', err)
  } finally {
    petStore.menuOpen = false
  }
}

async function onWheel(e: WheelEvent) {
  if (!e.ctrlKey) return
  e.preventDefault()
  const base = baseSizeOf(renderMode.value)
  const next = Math.min(1.6, Math.max(0.6, scale.value + (e.deltaY > 0 ? -0.05 : 0.05)))
  scale.value = Number(next.toFixed(2))
  width.value = Math.round(base.width * scale.value)
  height.value = Math.round(base.height * scale.value)
  await ipc.petSetScale(scale.value)
  resizeRenderer()
}

function onWindowResize() {
  resizeRenderer()
}

onMounted(async () => {
  window.addEventListener('resize', onWindowResize)
  await settingsStore.load()
  const s = settingsStore.settings!
  applySettings(s)

  await mountRenderer(s.pet.renderMode ?? 'live2d')
  unsubs.push(await listen<boolean>('pet://visibility', ({ payload }) => {
    if (payload) probe.request()
    renderer2d?.setVisible(payload)
    renderer3d?.setVisible(payload)
  }))
  await ipc.petReady()
  scheduleIdle()

  unsubs.push(
    await listen<string>('task://due', ({ payload }) => {
      playMotion('remind', { loop: false })
      if (bubbleEnabled.value) petStore.showBubble(payload, 6000)
    }),
    await listen<{ kind: string }>('pet://reaction', (ev) => {
      if (ev.payload.kind === 'finish') {
        playMotion('finish', { loop: false })
        if (bubbleEnabled.value) petStore.showBubble(line('finish'), 3500)
      }
    }),
  )

  unsubs.push(
    await listen<Settings>('settings://changed', async (ev) => {
      const next = ev.payload
      if (!next.pet.bubbleEnabled || next.pet.flirtyDialogue !== settingsStore.settings?.pet.flirtyDialogue) {
        petStore.hideBubble()
      }
      settingsStore.settings = next
      const modeChanged = next.pet.renderMode !== renderMode.value
      applySettings(next)
      if (modeChanged) {
        await mountRenderer(next.pet.renderMode)
      }
    }),
  )
})

onUnmounted(() => {
  renderGeneration++
  window.removeEventListener('resize', onWindowResize)
  unsubs.forEach((u) => u())
  disposeRenderers()
})
</script>

<template>
  <div
    class="pet-root"
    :class="{ frame: frameMode }"
    @pointerdown="drag.onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="drag.onPointerUp"
    @click="onClick"
    @dblclick="onDblClick"
    @contextmenu="onContextMenu"
    @wheel="onWheel"
  >
    <Bubble :text="petStore.bubbleText" :visible="petStore.bubbleVisible" :flip-down="flipBubble" />
    <canvas :key="renderMode" ref="canvasRef" class="canvas" />
    <TrayMenuBridge />
  </div>
</template>

<style scoped>
.pet-root {
  width: 100%;
  height: 100%;
  position: relative;
  user-select: none;
}
.pet-root.frame {
  background: #1e1f24;
  border-radius: 16px;
  box-shadow: 0 12px 40px rgba(0, 0, 0, 0.35);
  overflow: hidden;
}
.canvas {
  width: 100%;
  height: 100%;
  display: block;
}
</style>
