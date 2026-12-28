export interface HitAreaInfo {
  cx: number
  cy: number
  r: number
}

/** 角色包围圆：紧贴中下部的 Live2D 角色本体（width/height 已含 scale，不再重复缩放） */
export function computeHitArea(
  width: number,
  height: number,
): HitAreaInfo {
  const cx = width / 2
  const cy = height * 0.61
  const r = Math.min(width, height) * 0.36
  return { cx, cy, r }
}
