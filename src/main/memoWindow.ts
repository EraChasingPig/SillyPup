import { BrowserWindow, screen } from 'electron'
import { join } from 'path'
import {
  IPC_CHANNELS,
  MEMO_DEFAULT_HEIGHT,
  MEMO_DEFAULT_WIDTH,
  MEMO_MIN_HEIGHT,
  MEMO_MIN_WIDTH
} from '../shared/types'
import type { MemoBounds, MemoContent, MemoResizeEdge, MemoState } from '../shared/types'
import { loadMemo, normalizeMemoContent, saveMemoNow, updateMemo } from './memoStore'
import { logError, logInfo } from './logger'

/** 页面迟迟未就绪时的显示兜底（开发模式首次加载 Vite 页面较慢），避免点了菜单却看不到面板 */
const REVEAL_FALLBACK_MS = 4000
/** 与桌宠一致的置顶自愈间隔 */
const TOPMOST_HEAL_MS = 1500
const RESIZE_EDGES: readonly MemoResizeEdge[] = ['n', 's', 'e', 'w', 'nw', 'ne', 'sw', 'se']

function clamp(v: number, min: number, max: number): number {
  return Math.min(Math.max(v, min), max)
}

/** 把窗口框夹回它所在显示器的工作区，并保证不小于最小尺寸 */
function clampBounds(b: MemoBounds): MemoBounds {
  const wa = screen.getDisplayNearestPoint({
    x: b.x + b.width / 2,
    y: b.y + b.height / 2
  }).workArea
  const width = Math.min(Math.max(MEMO_MIN_WIDTH, Math.round(b.width)), wa.width)
  const height = Math.min(Math.max(MEMO_MIN_HEIGHT, Math.round(b.height)), wa.height)
  return {
    x: clamp(Math.round(b.x), wa.x, wa.x + wa.width - width),
    y: clamp(Math.round(b.y), wa.y, wa.y + wa.height - height),
    width,
    height
  }
}

/** 首次打开时的默认位置：主屏工作区右侧、垂直居中 */
function defaultBounds(): MemoBounds {
  const wa = screen.getPrimaryDisplay().workArea
  const width = Math.min(MEMO_DEFAULT_WIDTH, wa.width)
  const height = Math.min(MEMO_DEFAULT_HEIGHT, wa.height)
  return {
    x: wa.x + wa.width - width - 40,
    y: wa.y + Math.round((wa.height - height) / 2),
    width,
    height
  }
}

/**
 * 备忘录独立的透明置顶面板。
 *
 * - 可编辑（未固定）：可聚焦、不穿透、可拖工具条移动、可拖四周热区缩放（自定义缩放，
 *   避免无边框透明窗抓不到系统边框，也避免非整数缩放下 setPosition 把窗口撑大）。
 * - 固定：`setIgnoreMouseEvents(true)` 整窗穿透 + 不可聚焦 + 不可移动，背景完全透明，
 *   不遮挡其他程序；解除固定走菜单（托盘 / 小狗右键）。
 * - 隐藏时销毁窗口释放内存，内容与位置保存在 userData/memo.json。
 */
export class MemoWindow {
  private win: BrowserWindow | null = null
  private pageReady = false
  private pendingReveal: (() => void) | null = null
  private revealTimer: NodeJS.Timeout | null = null
  private watchdog: NodeJS.Timeout | null = null
  /** 正在进行的边框缩放：起点窗口框与拖拽方向 */
  private resizeStart: { bounds: MemoBounds; edge: MemoResizeEdge } | null = null

  /** 上次退出时是否处于打开状态，用于启动恢复 */
  get enabled(): boolean {
    return loadMemo().enabled
  }

  /** 是否处于打开状态：以持久化的 enabled 为准，避免页面尚未首次绘制时菜单勾选状态闪烁 */
  get isShown(): boolean {
    return !!this.win && !this.win.isDestroyed() && loadMemo().enabled
  }

  get isPinned(): boolean {
    return loadMemo().pinned
  }

  /** 下发给渲染层的当前状态 */
  state(): MemoState {
    const data = loadMemo()
    return { pinned: data.pinned, content: data.content }
  }

  setVisible(on: boolean): void {
    if (on) this.show()
    else this.hide()
  }

  show(): void {
    const data = updateMemo({ enabled: true }, true)
    this.ensure()
    this.applyPinStyle(data.pinned)
    this.pushState()
    if (this.pageReady) {
      this.reveal()
      return
    }
    // 懒创建的新窗口要等首次绘制完成再显示，否则透明窗口可能 isVisible=true 却不出图
    this.pendingReveal = () => this.reveal()
    this.clearRevealTimer()
    this.revealTimer = setTimeout(() => {
      this.revealTimer = null
      if (this.pendingReveal) {
        logInfo('memo reveal fallback, page not ready')
        this.flushReveal()
      }
    }, REVEAL_FALLBACK_MS)
  }

  hide(): void {
    this.clearRevealTimer()
    this.pendingReveal = null
    this.resizeStart = null
    const win = this.win
    if (win && !win.isDestroyed()) {
      this.persistBounds()
      win.destroy()
    }
    this.win = null
    this.pageReady = false
    this.stopWatchdog()
    updateMemo({ enabled: false }, true)
  }

  /**
   * 固定 / 解除固定。
   * 固定前记下可编辑状态的位置尺寸；固定期间可能为显示全部内容被撑高，
   * 解除固定时恢复到固定前的大小并聚焦，方便继续编辑。
   */
  setPinned(pinned: boolean): void {
    const prev = loadMemo().pinned
    const win = this.win
    const curBounds = win && !win.isDestroyed() ? clampBounds(win.getBounds()) : null

    if (pinned && !prev) {
      updateMemo({ pinned: true, prePinBounds: curBounds ?? loadMemo().prePinBounds }, true)
    } else if (!pinned && prev) {
      const saved = loadMemo().prePinBounds
      if (win && !win.isDestroyed() && saved) {
        const restored = clampBounds(saved)
        win.setBounds(restored)
        updateMemo({ pinned: false, prePinBounds: null, bounds: restored }, true)
      } else {
        updateMemo({ pinned: false, prePinBounds: null }, true)
      }
    } else {
      updateMemo({ pinned }, true)
    }

    const data = loadMemo()
    this.applyPinStyle(data.pinned)
    this.pushState()
    if (!win || win.isDestroyed() || !win.isVisible()) return
    if (data.pinned) {
      win.showInactive()
    } else {
      win.show()
      win.focus()
    }
  }

  /**
   * 固定态内容超出面板高度时撑高窗口（目标窗口高度为 DIP）：
   * 优先保持顶边不动向下扩展，下方空间不足时整体上移；高度不超过所在显示器工作区。
   */
  fitPinnedHeight(neededHeight: number): void {
    const win = this.win
    if (!win || win.isDestroyed() || !loadMemo().pinned) return
    if (!Number.isFinite(neededHeight) || neededHeight <= 0) return
    const cur = win.getBounds()
    const wa = screen.getDisplayNearestPoint({
      x: cur.x + cur.width / 2,
      y: cur.y + cur.height / 2
    }).workArea
    const targetH = Math.min(Math.max(cur.height, Math.ceil(neededHeight)), wa.height)
    if (targetH <= cur.height) return
    const bottomLimit = wa.y + wa.height
    let y = cur.y
    if (y + targetH > bottomLimit) y = Math.max(wa.y, bottomLimit - targetH)
    const h = Math.min(targetH, bottomLimit - y)
    if (h <= cur.height && y === cur.y) return
    const next = { x: cur.x, y, width: cur.width, height: h }
    win.setBounds(next)
    updateMemo({ bounds: next }, true)
  }

  /** 保存五项内容（主进程内部防抖落盘） */
  saveContent(content: MemoContent): void {
    updateMemo({ content: normalizeMemoContent(content) })
  }

  /** 开始拖拽边框缩放：记录起点窗口框，后续按光标位移增量计算 */
  beginResize(edge: MemoResizeEdge): void {
    const win = this.win
    if (!win || win.isDestroyed() || loadMemo().pinned) return
    if (!RESIZE_EDGES.includes(edge)) return
    this.resizeStart = { bounds: win.getBounds(), edge }
  }

  /**
   * 缩放中：dx / dy 是相对按下点的光标位移（DIP）。
   * 统一用带显式宽高的 setBounds，避免 125%/150% 缩放下窗口被系统越撑越大。
   */
  resizeBy(dx: number, dy: number): void {
    const win = this.win
    const start = this.resizeStart
    if (!win || win.isDestroyed() || !start) return
    if (!Number.isFinite(dx) || !Number.isFinite(dy)) return

    const b = start.bounds
    const { edge } = start
    const ddx = Math.round(dx)
    const ddy = Math.round(dy)
    const wa = screen.getDisplayNearestPoint({
      x: b.x + b.width / 2,
      y: b.y + b.height / 2
    }).workArea

    let x = b.x
    let y = b.y
    let w = b.width
    let h = b.height
    if (edge.includes('w')) {
      x = b.x + ddx
      w = b.width - ddx
    }
    if (edge.includes('e')) w = b.width + ddx
    if (edge.includes('n')) {
      y = b.y + ddy
      h = b.height - ddy
    }
    if (edge.includes('s')) h = b.height + ddy

    // 贴到工作区边缘后不再继续向外扩，只允许收窄
    if (x < wa.x) {
      w -= wa.x - x
      x = wa.x
    }
    if (y < wa.y) {
      h -= wa.y - y
      y = wa.y
    }
    w = Math.min(w, wa.x + wa.width - x)
    h = Math.min(h, wa.y + wa.height - y)

    // 最小尺寸：到达下限后停住，对边保持不动
    if (w < MEMO_MIN_WIDTH) {
      if (edge.includes('w')) x = b.x + b.width - MEMO_MIN_WIDTH
      w = MEMO_MIN_WIDTH
    }
    if (h < MEMO_MIN_HEIGHT) {
      if (edge.includes('n')) y = b.y + b.height - MEMO_MIN_HEIGHT
      h = MEMO_MIN_HEIGHT
    }

    win.setBounds({
      x: Math.round(x),
      y: Math.round(y),
      width: Math.round(w),
      height: Math.round(h)
    })
  }

  endResize(): void {
    if (!this.resizeStart) return
    this.resizeStart = null
    this.persistBounds()
  }

  /** 显示器增删 / 缩放变化后把面板夹回工作区 */
  handleDisplayChange(): void {
    const win = this.win
    if (!win || win.isDestroyed()) return
    const cur = win.getBounds()
    const next = clampBounds(cur)
    if (
      next.x !== cur.x ||
      next.y !== cur.y ||
      next.width !== cur.width ||
      next.height !== cur.height
    ) {
      win.setBounds(next)
      updateMemo({ bounds: next }, true)
    }
  }

  dispose(): void {
    this.clearRevealTimer()
    this.pendingReveal = null
    this.resizeStart = null
    this.stopWatchdog()
    const win = this.win
    if (win && !win.isDestroyed()) {
      this.persistBounds()
      win.destroy()
    }
    this.win = null
    this.pageReady = false
    saveMemoNow()
  }

  private ensure(): BrowserWindow {
    if (this.win && !this.win.isDestroyed()) return this.win

    const data = loadMemo()
    const bounds = data.bounds ? clampBounds(data.bounds) : defaultBounds()

    const win = new BrowserWindow({
      x: bounds.x,
      y: bounds.y,
      width: bounds.width,
      height: bounds.height,
      transparent: true,
      backgroundColor: '#00000000',
      frame: false,
      hasShadow: false,
      alwaysOnTop: true,
      // 缩放由渲染层边框热区驱动，窗口本身不启用系统缩放
      resizable: false,
      movable: !data.pinned,
      focusable: !data.pinned,
      skipTaskbar: true,
      show: false,
      title: '备忘录',
      webPreferences: {
        preload: join(__dirname, '../preload/index.js'),
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: false
      }
    })
    win.setAlwaysOnTop(true, 'screen-saver')
    // 固定态必须在显示前设好穿透，避免弹出瞬间挡住一次点击
    win.setIgnoreMouseEvents(data.pinned)

    win.once('ready-to-show', () => {
      this.pageReady = true
      this.clearRevealTimer()
      this.flushReveal()
    })
    win.webContents.on('did-finish-load', () => this.pushState())
    // 拖工具条移动结束后：夹回工作区并保存位置
    win.on('moved', () => {
      if (win.isDestroyed() || loadMemo().pinned) return
      const cur = win.getBounds()
      const next = clampBounds(cur)
      if (
        next.x !== cur.x ||
        next.y !== cur.y ||
        next.width !== cur.width ||
        next.height !== cur.height
      ) {
        win.setBounds(next)
      }
      updateMemo({ bounds: next }, true)
    })
    win.on('closed', () => {
      if (this.win === win) {
        this.win = null
        this.pageReady = false
        this.stopWatchdog()
      }
    })

    this.win = win
    this.pageReady = false
    this.startWatchdog()

    const devUrl = process.env['ELECTRON_RENDERER_URL']
    const loaded = devUrl
      ? win.loadURL(`${devUrl}/memo.html`)
      : win.loadFile(join(__dirname, '../renderer/memo.html'))
    void loaded.catch((err) => logError('memo page load failed', err))
    logInfo(`memo window created bounds=${JSON.stringify(bounds)} pinned=${data.pinned}`)

    return win
  }

  private reveal(): void {
    const win = this.win
    if (!win || win.isDestroyed()) return
    if (loadMemo().pinned) {
      // 固定态不抢焦点
      win.showInactive()
    } else {
      win.show()
      win.focus()
    }
    win.setAlwaysOnTop(true, 'screen-saver')
  }

  private flushReveal(): void {
    const fn = this.pendingReveal
    this.pendingReveal = null
    fn?.()
  }

  private applyPinStyle(pinned: boolean): void {
    const win = this.win
    if (!win || win.isDestroyed()) return
    if (pinned) {
      // 固定：整窗穿透、不可聚焦、不可移动；工具条与缩放热区由渲染层隐藏
      win.setIgnoreMouseEvents(true)
      win.setFocusable(false)
      win.setMovable(false)
      if (win.isFocused()) win.blur()
    } else {
      win.setIgnoreMouseEvents(false)
      win.setMovable(true)
      win.setFocusable(true)
    }
    win.setAlwaysOnTop(true, 'screen-saver')
  }

  private pushState(): void {
    const win = this.win
    if (!win || win.isDestroyed() || win.webContents.isDestroyed()) return
    win.webContents.send(IPC_CHANNELS.MEMO_STATE, this.state())
  }

  private persistBounds(): void {
    const win = this.win
    if (!win || win.isDestroyed()) return
    updateMemo({ bounds: clampBounds(win.getBounds()) }, true)
  }

  private startWatchdog(): void {
    this.stopWatchdog()
    this.watchdog = setInterval(() => {
      const win = this.win
      if (!win || win.isDestroyed() || !win.isVisible()) return
      // 与桌宠一致：定期重设置顶，修复某些程序关闭后置顶透明窗口不再绘制的问题
      win.setAlwaysOnTop(false)
      win.setAlwaysOnTop(true, 'screen-saver')
    }, TOPMOST_HEAL_MS)
  }

  private stopWatchdog(): void {
    if (this.watchdog) {
      clearInterval(this.watchdog)
      this.watchdog = null
    }
  }

  private clearRevealTimer(): void {
    if (this.revealTimer) {
      clearTimeout(this.revealTimer)
      this.revealTimer = null
    }
  }
}
