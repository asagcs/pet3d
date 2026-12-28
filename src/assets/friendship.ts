export const levels = [
  { points: 0, name: '初次见面', line: '' },
  { points: 1, name: '散步搭子', line: '下次散步，记得也带上我呀。' },
  { points: 5, name: '桌边好友', line: '你去接水，我替你看着桌面。' },
  { points: 15, name: '默契伙伴', line: '一看你伸懒腰，我也想伸个懒腰。' },
  { points: 30, name: '老朋友', line: '今天窗外有什么新鲜事？讲给我听听。' },
  { points: 60, name: '知心搭档', line: '有你在，连发呆都挺开心。' },
]

export function friendship(points: number) {
  const unlocked = levels.filter(level => level.points <= points)
  const current = unlocked[unlocked.length - 1]!
  const next = levels[unlocked.length]
  const fraction = next ? (points - current.points) / (next.points - current.points) : 1
  return { current, next, fraction, lines: unlocked.slice(1).map(level => level.line) }
}
