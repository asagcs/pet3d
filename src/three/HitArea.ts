export interface HitAreaInfo {
  cx: number
  cy: number
  r: number
}

/** 角色包围圆：半径取宽度 0.45，中心在腰部偏下 */
export function computeHitArea(
  width: number,
  height: number,
  scale = 1,
): HitAreaInfo {
  const cx = width / 2
  const cy = height * 0.58
  const r = Math.min(width, height) * 0.45 * Math.min(scale, 1.2)
  return { cx, cy, r }
}

/** 气泡显示时扩大为覆盖气泡的矩形外接圆近似 */
export function expandForBubble(base: HitAreaInfo, bubbleH = 64): HitAreaInfo {
  return {
    cx: base.cx,
    cy: base.cy - bubbleH * 0.35,
    r: base.r + bubbleH * 0.55,
  }
}
