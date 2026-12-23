import { BrowserWindow, ipcMain, screen } from 'electron'
import { join } from 'path'
import { IPC_CHANNELS } from '../shared/types'
import type { FocusPromptResult } from '../shared/types'

let current: BrowserWindow | null = null

/**
 * 「开始专注」弹窗：填写时长、专注内容并选择/维护快捷选项。
 * 原生菜单只能做选项，输入需要独立窗口：可聚焦、无边框、圆角卡片样式。
 * 返回 null 表示用户取消（含直接关窗、按 Esc）。
 */
export function promptFocus(
  anchor: BrowserWindow,
  initialMinutes: number
): Promise<FocusPromptResult | null> {
  // 同一时刻只允许一个弹窗，避免重复点击叠出多个
  if (current && !current.isDestroyed()) {
    current.focus()
    return Promise.resolve(null)
  }

  return new Promise<FocusPromptResult | null>((resolve) => {
    const anchorBounds = anchor.getBounds()
    const display = screen.getDisplayNearestPoint({
      x: anchorBounds.x + anchorBounds.width / 2,
      y: anchorBounds.y + anchorBounds.height / 2
    })
    const wa = display.workArea
    const width = 360
    const height = 356

    const win = new BrowserWindow({
      width,
      height,
      x: Math.round(wa.x + (wa.width - width) / 2),
      y: Math.round(wa.y + (wa.height - height) / 2),
      transparent: true,
      frame: false,
      hasShadow: false,
      alwaysOnTop: true,
      resizable: false,
      skipTaskbar: true,
      show: false,
      webPreferences: {
        preload: join(__dirname, '../preload/index.js'),
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: false
      }
    })

    current = win
    win.setAlwaysOnTop(true, 'screen-saver')

    let finished = false
    const finish = (value: FocusPromptResult | null): void => {
      if (finished) return
      finished = true
      ipcMain.removeListener(IPC_CHANNELS.PROMPT_SUBMIT, onSubmit)
      ipcMain.removeListener(IPC_CHANNELS.PROMPT_CANCEL, onCancel)
      if (!win.isDestroyed()) win.close()
      current = null
      resolve(value)
    }

    const onSubmit = (_e: Electron.IpcMainEvent, result: FocusPromptResult): void => {
      if (!result || typeof result !== 'object') return
      if (typeof result.minutes !== 'number' || typeof result.content !== 'string') return
      finish({ minutes: result.minutes, content: result.content })
    }
    const onCancel = (): void => finish(null)

    ipcMain.on(IPC_CHANNELS.PROMPT_SUBMIT, onSubmit)
    ipcMain.on(IPC_CHANNELS.PROMPT_CANCEL, onCancel)

    win.on('closed', () => {
      if (!finished) {
        finished = true
        ipcMain.removeListener(IPC_CHANNELS.PROMPT_SUBMIT, onSubmit)
        ipcMain.removeListener(IPC_CHANNELS.PROMPT_CANCEL, onCancel)
        current = null
        resolve(null)
      }
    })

    const devUrl = process.env['ELECTRON_RENDERER_URL']
    const loaded = devUrl
      ? win.loadURL(`${devUrl}/prompt.html?initial=${initialMinutes}`)
      : win.loadFile(join(__dirname, '../renderer/prompt.html'), {
          query: { initial: String(initialMinutes) }
        })

    void loaded.then(() => {
      if (win.isDestroyed()) return
      win.show()
      win.focus()
    })
  })
}
