// Isolated release checks driven through WebView2 remote debugging.
// Usage: node tests/release-check.mjs <zip> [cold|exercise|idle|backup|upgrade] [count|old-zip]
import { spawn, execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync, cpSync, existsSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { randomUUID, createHash } from 'node:crypto'

const [zipArg, mode = 'cold', countArg] = process.argv.slice(2)
const zip = resolve(zipArg)
const root = resolve('src-tauri/target', 'release-check-' + randomUUID())
mkdirSync(root, { recursive: true })
const sleep = ms => new Promise(r => setTimeout(r, ms))
const ps = cmd => execFileSync('powershell.exe', ['-NoProfile', '-Command', cmd], { encoding: 'utf8' })

function running() {
  return ps("@(Get-Process -Name pet3d,'3D桌宠','桌宠' -ErrorAction SilentlyContinue).Count").trim() !== '0'
}
if (running()) throw new Error('Close the running app before this isolated check.')

function extract(name) {
  const dir = join(root, name)
  mkdirSync(dir, { recursive: true })
  ps(`Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory('${zip}','${dir}')`)
  return dir
}

let port = 9400 + Math.floor(Math.random() * 400)
const live = new Set()
process.on('exit', () => { for (const c of live) c.kill() })

function spawnApp(dir, p) {
  const child = spawn(join(dir, '桌宠.exe'), [], {
    cwd: dir,
    env: { ...process.env, WEBVIEW2_USER_DATA_FOLDER: join(dir, 'webview'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${p}` },
    stdio: 'ignore',
  })
  live.add(child)
  child.on('exit', () => live.delete(child))
  return child
}

async function launch(dir) {
  const p = ++port
  const started = performance.now()
  const child = spawnApp(dir, p)
  const app = { child, port: p, started, dir }
  try {
    app.pet = await page(app, 'win=pet')
  } catch (e) {
    child.kill()
    throw e
  }
  return app
}

async function page(app, match, timeout = 15000) {
  const end = performance.now() + timeout
  while (performance.now() < end) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${app.port}/json`, { signal: AbortSignal.timeout(2000) })).json()
      const target = list.find(t => t.type === 'page' && t.url.includes(match))
      if (target) return await connect(target.webSocketDebuggerUrl)
    } catch { /* not ready */ }
    await sleep(50)
  }
  throw new Error('page not found: ' + match)
}

async function connect(url) {
  const ws = new WebSocket(url)
  await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = fail })
  let id = 0
  const waiting = new Map()
  ws.onmessage = e => {
    const msg = JSON.parse(e.data)
    if (waiting.has(msg.id)) { waiting.get(msg.id)(msg); waiting.delete(msg.id) }
  }
  const send = (method, params = {}, timeout = 10000) => new Promise((ok, fail) => {
    const n = ++id
    const timer = setTimeout(() => { waiting.delete(n); fail(new Error('timeout ' + method)) }, timeout)
    waiting.set(n, msg => { clearTimeout(timer); ok(msg) })
    ws.send(JSON.stringify({ id: n, method, params }))
  })
  const evaluate = async (expression, timeout) => {
    const res = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }, timeout)
    if (res.result?.exceptionDetails) throw new Error(res.result.exceptionDetails.exception?.description ?? res.result.exceptionDetails.text)
    return res.result?.result?.value
  }
  const invoke = (cmd, args = {}) => evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).catch(e => { throw new Error(String(e)) })`)
  return { send, evaluate, invoke, close: () => ws.close() }
}

async function stop(app) {
  try { app.pet.invoke('app_quit').catch(() => {}) } catch { /* ignore */ }
  const end = Date.now() + 4000
  while (app.child.exitCode === null && Date.now() < end) await sleep(100)
  if (app.child.exitCode === null) app.child.kill()
  app.pet.close()
  await sleep(800)
}

// Screenshot of the pet webview; count drawn pixels.
async function visiblePixels(pet) {
  const shot = await pet.send('Page.captureScreenshot', { format: 'png' }, 5000)
  const data = shot.result?.data
  if (!data) return 0
  return pet.evaluate(`(async () => {
    const img = new Image(); img.src = 'data:image/png;base64,${data}'; await img.decode();
    const c = document.createElement('canvas'); c.width = 48; c.height = 60;
    const g = c.getContext('2d'); g.drawImage(img, 0, 0, 48, 60);
    const px = g.getImageData(0, 0, 48, 60).data; let n = 0;
    for (let i = 0; i < px.length; i += 4) if (px[i+3] > 24 && (px[i] + px[i+1] + px[i+2]) > 0 && (px[i] < 250 || px[i+1] < 250 || px[i+2] < 250)) n++;
    return n })()`)
}

async function waitVisible(app, timeout = 15000) {
  while (performance.now() - app.started < timeout) {
    try { if (await visiblePixels(app.pet) > 100) return performance.now() - app.started } catch { /* loading */ }
    await sleep(50)
  }
  throw new Error('model never became visible')
}

// Count animation frames in which the WebGL canvas actually drew.
function drawFps(pet, ms = 3000) {
  return pet.evaluate(`new Promise(done => {
    const protos = [window.WebGL2RenderingContext, window.WebGLRenderingContext].filter(Boolean).map(c => c.prototype)
    let drew = false
    const saved = protos.map(p => [p, p.drawElements, p.drawArrays])
    for (const [p, de, da] of saved) {
      p.drawElements = function (...a) { drew = true; return de.apply(this, a) }
      p.drawArrays = function (...a) { drew = true; return da.apply(this, a) }
    }
    let frames = 0
    const start = performance.now()
    const tick = () => {
      if (drew) { frames++; drew = false }
      if (performance.now() - start < ${ms}) return requestAnimationFrame(tick)
      for (const [p, de, da] of saved) { p.drawElements = de; p.drawArrays = da }
      done(+(frames * 1000 / (performance.now() - start)).toFixed(1))
    }
    requestAnimationFrame(tick)
    setTimeout(() => { for (const [p, de, da] of saved) { p.drawElements = de; p.drawArrays = da }; done(+(frames * 1000 / (performance.now() - start)).toFixed(1)) }, ${ms} + 1500)
  })`, ms + 5000)
}

function sample(pid) {
  const out = ps(`
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId
    $ids = @(${pid}); $queue = @(${pid})
    while ($queue.Count) { $next = @($all | Where-Object { $queue -contains $_.ParentProcessId } | ForEach-Object { [int]$_.ProcessId }); $ids += $next; $queue = $next }
    $procs = Get-Process -Id $ids -ErrorAction SilentlyContinue
    $cpu = ($procs | Measure-Object CPU -Sum).Sum
    $mem = ($procs | Measure-Object PrivateMemorySize64 -Sum).Sum
    "$cpu $mem $($procs.Count)"`)
  const [cpu, mem, n] = out.trim().split(/\s+/).map(Number)
  return { cpu, memMiB: +(mem / 1048576).toFixed(1), processes: n, at: performance.now() }
}

function logIssues(dir) {
  const log = join(dir, 'data/logs/app.log')
  return existsSync(log) ? readFileSync(log, 'utf8').split(/\r?\n/).filter(l => /WARN|ERROR/.test(l)) : []
}

const p95 = xs => xs.length ? [...xs].sort((a, b) => a - b)[Math.ceil(xs.length * 0.95) - 1] : null
const report = { zip, sha256: createHash('sha256').update(readFileSync(zip)).digest('hex').toUpperCase(), mode, root, at: new Date().toISOString() }
console.log('root', root)

try {
  if (mode === 'cold') {
    const n = Number(countArg ?? 10)
    report.fresh = []; report.existing = []; report.failures = 0
    const warm = extract('existing')
    const seed = await launch(warm)
    await waitVisible(seed)
    await seed.pet.invoke('task_create', { title: '合成任务', note: null, priority: null, dueAt: null, recurrence: 'none' })
    await stop(seed)
    for (let i = 0; i < n; i++) {
      for (const [kind, dir] of [['fresh', extract('fresh-' + i)], ['existing', warm]]) {
        let app
        try {
          app = await launch(dir)
          report[kind].push(Math.round(await waitVisible(app)))
        } catch (e) { report.failures++; console.error(kind, e.message) }
        finally { if (app) await stop(app) }
      }
    }
    report.freshP95 = p95(report.fresh)
    report.existingP95 = p95(report.existing)
  }

  if (mode === 'idle') {
    const seconds = Number(countArg ?? 60)
    const warmup = Number(process.env.WARMUP ?? 35)
    const dir = extract('idle')
    const app = await launch(dir)
    await waitVisible(app)
    report.activeFps = await drawFps(app.pet)
    await sleep(warmup * 1000)
    report.idleFps = await drawFps(app.pet)
    const cores = Number(ps('[Environment]::ProcessorCount'))
    const first = sample(app.child.pid)
    const samples = [first]
    const end = performance.now() + seconds * 1000
    while (performance.now() < end) { await sleep(5000); samples.push(sample(app.child.pid)) }
    const last = samples.at(-1)
    report.warmupSeconds = warmup
    report.seconds = seconds
    report.cpuPercent = +(((last.cpu - first.cpu) / ((last.at - first.at) / 1000)) / cores * 100).toFixed(2)
    report.memMiB = samples.map(s => s.memMiB)
    report.processes = last.processes
    await app.pet.invoke('plugin:window|hide', { label: 'pet' })
    await sleep(4000)
    report.hiddenFps = await drawFps(app.pet)
    report.stillHidden = !(await app.pet.invoke('plugin:window|is_visible', { label: 'pet' }))
    await stop(app)
    report.log = logIssues(dir)
  }

  if (mode === 'exercise') {
    const n = Number(countArg ?? 10)
    const panels = Number(process.env.PANELS ?? n)
    const dir = extract('exercise 中文')
    const guestId = 'cguest'
    const guest = join(dir, 'data/characters', guestId)
    cpSync(resolve('public/live2d/models/Mao'), join(guest, 'model'), { recursive: true })
    writeFileSync(join(guest, 'profile.json'), JSON.stringify({
      id: guestId, name: '访客', builtin: false, modelEntry: 'Mao.model3.json',
      scale: 1, opacity: 1, personality: '', flirtyDialogue: true,
      motions: { idle: { group: 'Idle', index: 0 } }, faces: { idle: 'exp_01' },
    }))
    const app = await launch(dir)
    await waitVisible(app)
    await sleep(1000)
    report.before = sample(app.child.pid).memMiB
    const switchTo = async id => {
      await app.pet.invoke('character_switch', { id })
      for (let i = 0; i < 100; i++) {
        const s = await app.pet.invoke('settings_get')
        if (s.activeCharacterId === id) return true
        await sleep(100)
      }
      return false
    }
    report.switches = 0
    for (let i = 0; i < n; i++) {
      const id = i % 2 ? 'builtin-mao' : guestId
      if (!await switchTo(id)) { report.switchFailed = id; process.exitCode = 1; break }
      report.switches++
    }
    await sleep(1500)
    report.visibleAfterSwitch = await visiblePixels(app.pet)
    report.afterSwitch = sample(app.child.pid).memMiB

    if (process.env.PANEL_VIA === 'second') {
      const second = spawnApp(dir, app.port)
      await new Promise(r => second.once('exit', r))
    } else {
      await app.pet.invoke('panel_show')
    }
    const panel = await page(app, 'win=panel')
    report.panels = 0
    for (let i = 0; i < panels; i++) {
      await panel.invoke('plugin:window|close', { label: 'panel' })
      await app.pet.invoke('panel_show')
      report.panels++
    }
    report.panelVisible = await panel.invoke('plugin:window|is_visible', { label: 'panel' })
    await panel.invoke('plugin:window|close', { label: 'panel' })
    panel.close()
    report.hides = 0
    for (let i = 0; i < n; i++) {
      await app.pet.invoke('plugin:window|hide', { label: 'pet' })
      await sleep(30)
      await app.pet.invoke('plugin:window|show', { label: 'pet' })
      report.hides++
    }
    await sleep(4000)
    report.visibleAfterHide = await visiblePixels(app.pet)
    report.after = sample(app.child.pid).memMiB
    const pages = await (await fetch(`http://127.0.0.1:${app.port}/json`)).json()
    report.pages = pages.filter(p => p.type === 'page').map(p => p.url)
    const shot = await app.pet.send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(join(root, 'pet.png'), Buffer.from(shot.result.data, 'base64'))
    await stop(app)
    report.log = logIssues(dir)
  }
  if (mode === 'backup') {
    const dir = extract('backup 中文')
    const app = await launch(dir)
    await waitVisible(app)
    await app.pet.invoke('task_create', { title: '备份前的任务', note: null, priority: null, dueAt: null, recurrence: 'none' })
    await app.pet.invoke('settings_set', { patch: { reminder: { intervalMinutes: 55 }, pet: { scale: 1.2 } } })
    await app.pet.invoke('panel_show')
    const panel = await page(app, 'win=panel')
    const click = (text) => panel.evaluate(`(() => { const b = [...document.querySelectorAll('button')].find(b => b.textContent.trim() === ${JSON.stringify(text)}); if (!b) throw new Error('no button ' + ${JSON.stringify(text)}); b.click(); return true })()`)
    const until = async (expr, label) => {
      for (let i = 0; i < 100; i++) { if (await panel.evaluate(expr)) return; await sleep(100) }
      throw new Error('timeout waiting for ' + label + ': ' + await panel.evaluate('document.body.innerText.slice(-600)'))
    }
    await until(`[...document.querySelectorAll('button')].some(b => b.textContent.trim() === '设置')`, 'nav')
    await click('设置')
    await until(`document.body.innerText.includes('每天自动备份一次')`, 'backup panel')
    await until(`document.body.innerText.includes('已保留 1/7 份') || document.body.innerText.includes('立即备份')`, 'status')
    await click('立即备份')
    await until(`document.body.innerText.includes('自动备份已完成')`, 'auto backup')
    await click('导出备份')
    await until(`document.body.innerText.includes('已导出到')`, 'export')
    await app.pet.invoke('settings_set', { patch: { reminder: { intervalMinutes: 90 } } })
    await until(`[...document.querySelectorAll('input[type=number]')].some(i => i.value === '90')`, 'settings sync')
    await app.pet.invoke('task_create', { title: '备份后的任务', note: null, priority: null, dueAt: null, recurrence: 'none' })
    await click('查看快照')
    await until(`document.body.innerText.includes('确认覆盖')`, 'preview')
    report.preview = await panel.evaluate(`document.querySelector('.preview').innerText`)
    await panel.evaluate(`document.querySelector('.preview').scrollIntoView({ block: 'center' })`)
    const shot = await panel.send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(join(root, 'backup.png'), Buffer.from(shot.result.data, 'base64'))
    await click('确认覆盖')
    await until(`document.body.innerText.includes('已恢复。原数据备份在')`, 'restore')
    const tasks = await app.pet.invoke('task_list', { filter: {} })
    report.tasksAfterRestore = tasks.map(t => t.title)
    report.intervalAfterRestore = (await app.pet.invoke('settings_get')).reminder.intervalMinutes
    report.panelSynced = await panel.evaluate(`[...document.querySelectorAll('input[type=number]')].some(i => i.value === '55')`)
    report.truncated = await panel.invoke('backup_preview', { raw: '{"format":"pet3d-v1","tasks":[' }).catch(e => e.message)
    report.future = await panel.invoke('backup_preview', { raw: '{"format":"pet3d-v9"}' }).catch(e => e.message)
    report.unpicked = await panel.invoke('character_scan', { path: 'C:\\Windows' }).catch(e => e.message)
    report.badToken = await panel.invoke('character_cancel', { token: '..' }).catch(e => e.message)
    report.reminder = await app.pet.invoke('reminder_status')
    report.visible = await visiblePixels(app.pet)
    panel.close()
    await stop(app)
    report.files = (await import('node:fs')).readdirSync(join(dir, 'data/backups'))
    report.logText = readFileSync(join(dir, 'data/logs/app.log'), 'utf8')
    report.log = logIssues(dir)
  }

  if (mode === 'upgrade') {
    // Start an older release, create synthetic data, then run the candidate on that data.
    const old = resolve(countArg)
    const dir = join(root, 'upgrade')
    mkdirSync(dir, { recursive: true })
    ps(`Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory('${old}','${dir}')`)
    const before = await launch(dir)
    await waitVisible(before)
    await before.pet.invoke('task_create', { title: '升级样本', note: '合成', priority: 2, dueAt: null, recurrence: 'none' })
    await before.pet.invoke('settings_set', { patch: { reminder: { intervalMinutes: 65 }, pet: { scale: 1.2 } } })
    const legacy = await before.pet.invoke('backup_export')
    await stop(before)
    const saved = join(root, 'old-data')
    cpSync(join(dir, 'data'), saved, { recursive: true })
    const next = extract('candidate')
    cpSync(saved, join(next, 'data'), { recursive: true })
    const app = await launch(next)
    await waitVisible(app)
    const s = await app.pet.invoke('settings_get')
    report.upgraded = { tasks: (await app.pet.invoke('task_list', { filter: {} })).map(t => t.title), interval: s.reminder.intervalMinutes, scale: s.pet.scale, autoBackup: s.system.autoBackup }
    const raw = readFileSync(join(next, 'data/backups', legacy.split(/[\\/]/).pop()), 'utf8')
    report.legacyPreview = await app.pet.invoke('backup_preview', { raw })
    await app.pet.invoke('backup_restore', { raw })
    report.restored = (await app.pet.invoke('task_list', { filter: {} })).map(t => t.title)
    await stop(app)
    const fs = await import('node:fs')
    report.backups = fs.readdirSync(join(next, 'data/backups'))
    report.data = fs.readdirSync(join(next, 'data'))
    report.log = logIssues(next)
    // Roll back: the old release on the saved pre-upgrade data.
    const back = join(root, 'rollback')
    mkdirSync(back, { recursive: true })
    ps(`Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory('${old}','${back}')`)
    cpSync(saved, join(back, 'data'), { recursive: true })
    const again = await launch(back)
    await waitVisible(again)
    report.rollback = (await again.pet.invoke('task_list', { filter: {} })).map(t => t.title)
    await stop(again)
  }
} catch (e) {
  report.error = String(e.message ?? e)
  process.exitCode = 1
}

writeFileSync(join(root, 'report.json'), JSON.stringify(report, null, 2))
console.log(JSON.stringify(report, null, 2))
process.exit()
