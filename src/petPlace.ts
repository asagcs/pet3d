export function clampOpacity(value: number) {
  if (!Number.isFinite(value)) return 1
  return Math.round(Math.min(1, Math.max(0.3, value)) * 20) / 20
}

export function dodgeHint(opts: {
  dodge: boolean
  clickThrough: boolean
  positionLocked: boolean
}) {
  if (!opts.clickThrough) return '让位需要开启点击穿透。'
  if (opts.positionLocked) return '位置已锁定，自动让位已暂停。解锁后仍保留让位偏好。'
  if (!opts.dodge) return '靠近自动让位已关闭。'
  return '鼠标停在角色两侧时让位，移开 2 秒后归位。'
}
