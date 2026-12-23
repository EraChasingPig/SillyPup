import { app, BrowserWindow, Menu } from 'electron'
import type { MenuItemConstructorOptions } from 'electron'
import type { Point } from '../shared/types'

export interface ContextMenuDeps {
  isRunning: () => boolean
  /** 当前专注内容（未运行时为空串），用于显示「专注中：xxx」 */
  activeContent: () => string
  /** 打开「开始专注」弹窗（填写时长与专注内容、管理快捷选项） */
  startFocus: () => void
  /** 停止专注：按实际时长记为提前结束 */
  stopFocus: () => void
  /** 导出专注记录为 txt */
  exportFocus: () => void
  hasFocusRecords: () => boolean
  /** 当前按键气泡开关状态 */
  keyBubble: boolean
  /** 当前状态标注开关状态 */
  showState: boolean
  setKeyBubble: (on: boolean) => void
  setShowState: (on: boolean) => void
  /** 召唤一个跟随光标的苹果，开始一轮寻找 */
  onSummonApple: () => void
  /** 本轮找苹果是否还没结束（未结束则菜单项置灰） */
  isAppleRoundActive: () => boolean
  /** 备忘录是否已打开 / 是否已固定（置顶穿透） */
  memoVisible: boolean
  memoPinned: boolean
  setMemoVisible: (on: boolean) => void
  setMemoPinned: (on: boolean) => void
}

/**
 * 右键菜单（技术方案 3.5 ⑥）。
 * 窗口 focusable:false 且常驻穿透，渲染层拿不到 contextmenu 事件，
 * 因此必须由主进程在检测到「右键按下 + 光标命中角色」时弹原生菜单。
 *
 * 显式传入窗口内坐标，让菜单固定从按下点展开；
 * 不传时由系统自由定位，位置会随菜单高度浮动。
 */
export function popupContextMenu(
  win: BrowserWindow,
  at: Point,
  deps: ContextMenuDeps
): void {
  const running = deps.isRunning()
  const active = deps.activeContent()
  const activeLabel = active.length > 20 ? `${active.slice(0, 20)}…` : active
  const template: MenuItemConstructorOptions[] = [
    ...(running
      ? ([{ label: `专注中：${activeLabel}`, enabled: false }] as MenuItemConstructorOptions[])
      : []),
    {
      label: '开始专注…',
      enabled: !running,
      click: () => deps.startFocus()
    },
    {
      label: '停止专注',
      enabled: running,
      click: () => deps.stopFocus()
    },
    { type: 'separator' },
    {
      label: '导出专注记录…',
      enabled: deps.hasFocusRecords(),
      click: () => deps.exportFocus()
    },
    { type: 'separator' },
    {
      label: '获得苹果',
      enabled: !deps.isAppleRoundActive(),
      click: () => deps.onSummonApple()
    },
    { type: 'separator' },
    {
      label: '按键气泡',
      type: 'checkbox',
      checked: deps.keyBubble,
      click: (item: Electron.MenuItem) => deps.setKeyBubble(item.checked)
    },
    {
      label: '显示状态标注',
      type: 'checkbox',
      checked: deps.showState,
      click: (item: Electron.MenuItem) => deps.setShowState(item.checked)
    },
    { type: 'separator' },
    {
      label: '备忘录',
      type: 'checkbox',
      checked: deps.memoVisible,
      click: (item: Electron.MenuItem) => deps.setMemoVisible(item.checked)
    },
    {
      label: '固定备忘录（置顶穿透）',
      type: 'checkbox',
      checked: deps.memoPinned,
      enabled: deps.memoVisible,
      click: (item: Electron.MenuItem) => deps.setMemoPinned(item.checked)
    },
    { type: 'separator' },
    { label: '退出', click: () => app.quit() }
  ]

  Menu.buildFromTemplate(template).popup({ window: win, x: at.x, y: at.y })
}
