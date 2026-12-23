import { contextBridge, ipcRenderer } from 'electron'
import { IPC_CHANNELS } from '../shared/types'
import type {
  ApplePos,
  CursorPayload,
  FocusPromptResult,
  FocusState,
  HitMask,
  JumpMovePlan,
  KeyEventPayload,
  LocomotionCmd,
  MemoContent,
  MemoResizeEdge,
  MemoState,
  MoveDirection,
  PetInputEvent,
  PomodoroTick
} from '../shared/types'

const api = {
  platform: process.platform,

  /** 渲染层 → 主进程：上报命中掩码（决定鼠标穿透与否） */
  reportMask: (mask: HitMask): void => {
    ipcRenderer.send(IPC_CHANNELS.MASK, mask)
  },

  /** 主进程 → 渲染层：订阅点击 / 拖拽输入事件，返回取消订阅函数 */
  onPetInput: (cb: (e: PetInputEvent) => void): (() => void) => {
    const handler = (_event: Electron.IpcRendererEvent, payload: PetInputEvent): void => {
      cb(payload)
    }
    ipcRenderer.on(IPC_CHANNELS.INPUT, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.INPUT, handler)
    }
  },

  /** 主进程 → 渲染层：番茄钟每秒心跳 */
  onPomodoroTick: (cb: (t: PomodoroTick) => void): (() => void) => {
    const handler = (_event: Electron.IpcRendererEvent, payload: PomodoroTick): void => {
      cb(payload)
    }
    ipcRenderer.on(IPC_CHANNELS.POMODORO_TICK, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.POMODORO_TICK, handler)
    }
  },

  /** 主进程 → 渲染层：番茄钟结束 */
  onPomodoroDone: (cb: () => void): (() => void) => {
    const handler = (): void => cb()
    ipcRenderer.on(IPC_CHANNELS.POMODORO_DONE, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.POMODORO_DONE, handler)
    }
  },

  /** 开始专注弹窗：提交（时长 + 专注内容） */
  submitPrompt: (result: FocusPromptResult): void => {
    ipcRenderer.send(IPC_CHANNELS.PROMPT_SUBMIT, result)
  },

  /** 开始专注弹窗：取消 */
  cancelPrompt: (): void => {
    ipcRenderer.send(IPC_CHANNELS.PROMPT_CANCEL)
  },

  /** 开始专注弹窗：读取快捷选项列表 */
  getFocusShortcuts: (): Promise<string[]> => {
    return ipcRenderer.invoke(IPC_CHANNELS.FOCUS_GET_SHORTCUTS) as Promise<string[]>
  },

  /** 开始专注弹窗：保存快捷选项列表，返回规范化后的结果 */
  setFocusShortcuts: (list: string[]): Promise<string[]> => {
    return ipcRenderer.invoke(IPC_CHANNELS.FOCUS_SET_SHORTCUTS, list) as Promise<string[]>
  },

  /** 主进程 → 渲染层：Focus 模式与按键气泡开关 */
  onFocusState: (cb: (s: FocusState) => void): (() => void) => {
    const handler = (_e: Electron.IpcRendererEvent, payload: FocusState): void => cb(payload)
    ipcRenderer.on(IPC_CHANNELS.FOCUS_STATE, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.FOCUS_STATE, handler)
    }
  },

  /** 主进程 → 渲染层：全局按键 */
  onKeyEvent: (cb: (e: KeyEventPayload) => void): (() => void) => {
    const handler = (_e: Electron.IpcRendererEvent, payload: KeyEventPayload): void => cb(payload)
    ipcRenderer.on(IPC_CHANNELS.KEY_EVENT, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.KEY_EVENT, handler)
    }
  },

  /** 主进程 → 渲染层：全局光标位置（Focus 模式鼠标垫映射） */
  onCursor: (cb: (p: CursorPayload) => void): (() => void) => {
    const handler = (_e: Electron.IpcRendererEvent, payload: CursorPayload): void => cb(payload)
    ipcRenderer.on(IPC_CHANNELS.CURSOR, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.CURSOR, handler)
    }
  },

  /** 主进程 → 渲染层：桌宠缩放比例 */
  onScale: (cb: (scale: number) => void): (() => void) => {
    const handler = (_e: Electron.IpcRendererEvent, scale: number): void => cb(scale)
    ipcRenderer.on(IPC_CHANNELS.SCALE, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.SCALE, handler)
    }
  },

  /** 主进程 → 渲染层：显示器增删 / 缩放变化，需重新读取 devicePixelRatio */
  onDisplayChanged: (cb: () => void): (() => void) => {
    const handler = (): void => cb()
    ipcRenderer.on(IPC_CHANNELS.DISPLAY_CHANGED, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.DISPLAY_CHANGED, handler)
    }
  },

  /** 主进程 → 渲染层：托盘发起的行走 / 停下指令 */
  onLocomotion: (cb: (cmd: LocomotionCmd) => void): (() => void) => {
    const handler = (_e: Electron.IpcRendererEvent, cmd: LocomotionCmd): void => cb(cmd)
    ipcRenderer.on(IPC_CHANNELS.LOCOMOTION, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.LOCOMOTION, handler)
    }
  },

  /** 渲染层 → 主进程：开始 / 停止窗口水平位移 */
  setMoving: (dir: MoveDirection): void => {
    ipcRenderer.send(IPC_CHANNELS.MOVE, dir)
  },

  /** 渲染层 → 主进程：下发一轮跳跃的窗口垂直位移时间表 */
  jumpMove: (plan: JumpMovePlan): void => {
    ipcRenderer.send(IPC_CHANNELS.JUMP_MOVE, plan)
  },

  /** 渲染层 → 主进程：取消跳跃位移（被打断或已落地） */
  cancelJump: (): void => {
    ipcRenderer.send(IPC_CHANNELS.JUMP_CANCEL)
  },

  /** 渲染层 → 主进程：drop_land 已开播，主进程再开始悬停与下落 */
  dropStart: (): void => {
    ipcRenderer.send(IPC_CHANNELS.DROP_START)
  },

  /** 主进程 → 渲染层：右键菜单召唤苹果，开始一轮寻找 */
  onAppleSummon: (cb: () => void): (() => void) => {
    const handler = (): void => cb()
    ipcRenderer.on(IPC_CHANNELS.APPLE_SUMMON, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.APPLE_SUMMON, handler)
    }
  },

  /** 主进程 → 渲染层：苹果当前位置（屏幕 DIP） */
  onApplePos: (cb: (p: ApplePos) => void): (() => void) => {
    const handler = (_e: Electron.IpcRendererEvent, p: ApplePos): void => cb(p)
    ipcRenderer.on(IPC_CHANNELS.APPLE_POS, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.APPLE_POS, handler)
    }
  },

  /** 主进程 → 渲染层：苹果轮次超时 */
  onAppleExpired: (cb: () => void): (() => void) => {
    const handler = (): void => cb()
    ipcRenderer.on(IPC_CHANNELS.APPLE_EXPIRED, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.APPLE_EXPIRED, handler)
    }
  },

  /** 渲染层 → 主进程：到点后钉住苹果 */
  applePin: (p: ApplePos): void => {
    ipcRenderer.send(IPC_CHANNELS.APPLE_PIN, p)
  },

  /** 渲染层 → 主进程：sit_enter 末尾淡出苹果 */
  appleFadeOut: (): void => {
    ipcRenderer.send(IPC_CHANNELS.APPLE_FADE_OUT)
  },

  /** 渲染层 → 主进程：本轮结束 / 中断，收起苹果 */
  appleEnd: (): void => {
    ipcRenderer.send(IPC_CHANNELS.APPLE_END)
  },

  /** 备忘录：读取初始状态（固定态 + 五项内容） */
  getMemoState: (): Promise<MemoState> => {
    return ipcRenderer.invoke(IPC_CHANNELS.MEMO_GET_STATE) as Promise<MemoState>
  },

  /** 主进程 → 备忘录：固定状态 / 内容变化 */
  onMemoState: (cb: (s: MemoState) => void): (() => void) => {
    const handler = (_e: Electron.IpcRendererEvent, s: MemoState): void => cb(s)
    ipcRenderer.on(IPC_CHANNELS.MEMO_STATE, handler)
    return () => {
      ipcRenderer.removeListener(IPC_CHANNELS.MEMO_STATE, handler)
    }
  },

  /** 备忘录 → 主进程：保存五项内容（主进程防抖落盘） */
  memoSave: (content: MemoContent): void => {
    ipcRenderer.send(IPC_CHANNELS.MEMO_SAVE, content)
  },

  /** 备忘录 → 主进程：点击「固定」按钮 */
  memoPin: (): void => {
    ipcRenderer.send(IPC_CHANNELS.MEMO_PIN)
  },

  /** 备忘录 → 主进程：开始拖拽边框缩放 */
  memoResizeStart: (edge: MemoResizeEdge): void => {
    ipcRenderer.send(IPC_CHANNELS.MEMO_RESIZE_START, edge)
  },

  /** 备忘录 → 主进程：缩放过程中的光标位移（DIP） */
  memoResizeMove: (dx: number, dy: number): void => {
    ipcRenderer.send(IPC_CHANNELS.MEMO_RESIZE_MOVE, { dx, dy })
  },

  /** 备忘录 → 主进程：结束缩放，落盘位置尺寸 */
  memoResizeEnd: (): void => {
    ipcRenderer.send(IPC_CHANNELS.MEMO_RESIZE_END)
  },

  /** 备忘录 → 主进程：固定态内容放不下时请求撑高窗口（目标窗口高度，DIP） */
  memoFitHeight: (height: number): void => {
    ipcRenderer.send(IPC_CHANNELS.MEMO_FIT_HEIGHT, height)
  }
}

contextBridge.exposeInMainWorld('api', api)

export type PreloadApi = typeof api
