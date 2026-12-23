import { powerMonitor } from 'electron'
import type { FocusRecord } from '../shared/types'
import { appendFocusRecord, normalizeFocusContent } from './focusStore'

export interface PomodoroCallbacks {
  onTick: (remainMs: number, running: boolean) => void
  /** 走完预设时长：记录已落盘，record 为完整记录 */
  onDone: (record: FocusRecord) => void
}

function makeId(ts: number): string {
  return `${ts.toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

/**
 * 番茄钟服务（技术方案 3.5 ⑤）。
 *
 * 计时只认绝对时间戳 `deadline`，每秒用 `deadline - Date.now()` 重算剩余。
 * 不用「每秒减一」的累加计数——系统睡眠期间定时器不走，累加必然偏差。
 * `powerMonitor.resume` 后立刻重算一次，睡眠中跨过 deadline 会立即判定完成。
 *
 * 同时负责专注记录：开始时记下内容与起点；完成时按预设时长落一条「已完成」记录；
 * 提前结束（点「停止专注」或退出程序）按实际经过时间落一条「提前结束」记录。
 */
export class PomodoroService {
  private deadline = 0
  private startedAt = 0
  private plannedMinutes = 0
  private content = ''
  private timer: NodeJS.Timeout | null = null
  private readonly onResume = (): void => this.recheck()

  constructor(private readonly cb: PomodoroCallbacks) {
    powerMonitor.on('resume', this.onResume)
  }

  get running(): boolean {
    return this.deadline > 0
  }

  get remainMs(): number {
    return this.deadline > 0 ? Math.max(0, this.deadline - Date.now()) : 0
  }

  /** 本次专注内容（未运行时为空串），供右键菜单显示「专注中：xxx」 */
  get activeContent(): string {
    return this.running ? this.content : ''
  }

  start(minutes: number, content: string): void {
    this.clearTimer()
    this.startedAt = Date.now()
    this.plannedMinutes = Math.max(1, Math.round(minutes))
    this.content = normalizeFocusContent(content)
    const ms = this.plannedMinutes * 60_000
    this.deadline = this.startedAt + ms
    this.cb.onTick(ms, true)
    this.timer = setInterval(() => this.recheck(), 1000)
  }

  /**
   * 停止专注（提前结束）：按实际经过时间生成「提前结束」记录并落盘。
   * 未在运行中返回 null。是否弹气泡由调用方决定（退出程序时不需要）。
   */
  stop(): FocusRecord | null {
    if (!this.running) return null
    const endedAt = Date.now()
    const record = this.buildRecord(endedAt - this.startedAt, endedAt, false)
    this.reset()
    this.cb.onTick(0, false)
    appendFocusRecord(record)
    return record
  }

  dispose(): void {
    powerMonitor.removeListener('resume', this.onResume)
    this.clearTimer()
  }

  private buildRecord(durationMs: number, endedAt: number, completed: boolean): FocusRecord {
    return {
      id: makeId(endedAt),
      content: this.content,
      startedAt: this.startedAt,
      endedAt,
      durationMs: Math.max(0, Math.round(durationMs)),
      plannedMinutes: this.plannedMinutes,
      completed
    }
  }

  private recheck(): void {
    if (this.deadline === 0) return

    const remain = this.deadline - Date.now()
    if (remain <= 0) {
      const plannedMs = this.plannedMinutes * 60_000
      const endedAt = this.startedAt + plannedMs
      const record = this.buildRecord(plannedMs, endedAt, true)
      this.reset()
      this.cb.onTick(0, false)
      appendFocusRecord(record)
      this.cb.onDone(record)
      return
    }

    this.cb.onTick(remain, true)
  }

  private reset(): void {
    this.clearTimer()
    this.deadline = 0
    this.startedAt = 0
  }

  private clearTimer(): void {
    if (this.timer) {
      clearInterval(this.timer)
      this.timer = null
    }
  }
}
