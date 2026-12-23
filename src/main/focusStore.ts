import { app } from 'electron'
import { existsSync, readFileSync, writeFileSync } from 'fs'
import { join } from 'path'
import {
  FOCUS_CONTENT_MAX_LEN,
  FOCUS_SHORTCUT_MAX_COUNT,
  FOCUS_SHORTCUT_MAX_LEN,
  FOCUS_UNKNOWN_CONTENT
} from '../shared/types'
import type { FocusRecord } from '../shared/types'

/** 专注数据（保存在 userData/focus.json） */
export interface FocusData {
  shortcuts: string[]
  records: FocusRecord[]
}

let cache: FocusData | null = null

function focusPath(): string {
  return join(app.getPath('userData'), 'focus.json')
}

/** 规范化专注内容：去首尾空白、压缩换行，空串或「未知」统一为「未知」 */
export function normalizeFocusContent(raw: unknown): string {
  if (typeof raw !== 'string') return FOCUS_UNKNOWN_CONTENT
  const text = raw.replace(/\s+/g, ' ').trim()
  if (!text || text === FOCUS_UNKNOWN_CONTENT) return FOCUS_UNKNOWN_CONTENT
  return text.slice(0, FOCUS_CONTENT_MAX_LEN)
}

/** 规范化快捷选项：去空白、去重、过滤「未知」与超长项、限制数量 */
export function normalizeShortcuts(raw: unknown): string[] {
  if (!Array.isArray(raw)) return []
  const out: string[] = []
  for (const item of raw) {
    if (typeof item !== 'string') continue
    const text = item.replace(/\s+/g, ' ').trim()
    if (!text || text === FOCUS_UNKNOWN_CONTENT) continue
    const cut = text.slice(0, FOCUS_SHORTCUT_MAX_LEN)
    if (out.includes(cut)) continue
    out.push(cut)
    if (out.length >= FOCUS_SHORTCUT_MAX_COUNT) break
  }
  return out
}

function normalizeRecords(raw: unknown): FocusRecord[] {
  if (!Array.isArray(raw)) return []
  const out: FocusRecord[] = []
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue
    const r = item as Partial<Record<keyof FocusRecord, unknown>>
    const numbers = [r.startedAt, r.endedAt, r.durationMs, r.plannedMinutes]
    if (!numbers.every((v) => typeof v === 'number' && Number.isFinite(v))) continue
    out.push({
      id: typeof r.id === 'string' && r.id ? r.id : `${Math.round(r.startedAt as number)}`,
      content: normalizeFocusContent(r.content),
      startedAt: Math.round(r.startedAt as number),
      endedAt: Math.round(r.endedAt as number),
      durationMs: Math.max(0, Math.round(r.durationMs as number)),
      plannedMinutes: Math.max(1, Math.round(r.plannedMinutes as number)),
      completed: r.completed === true
    })
  }
  return out
}

/** 读取专注数据；文件损坏或不存在时回落到空数据，不阻断启动 */
export function loadFocus(): FocusData {
  if (cache) return cache
  try {
    if (existsSync(focusPath())) {
      const raw = JSON.parse(readFileSync(focusPath(), 'utf-8')) as Partial<FocusData>
      cache = {
        shortcuts: normalizeShortcuts(raw.shortcuts),
        records: normalizeRecords(raw.records)
      }
      return cache
    }
  } catch {
    // 落到下面的重置逻辑
  }
  cache = { shortcuts: [], records: [] }
  return cache
}

function saveFocus(): void {
  if (!cache) return
  try {
    writeFileSync(focusPath(), JSON.stringify(cache, null, 2), 'utf-8')
  } catch {
    // 写盘失败不影响运行，下次启动回落到上次成功保存的内容
  }
}

export function getFocusShortcuts(): string[] {
  return loadFocus().shortcuts
}

/** 保存快捷选项列表，返回规范化后的结果 */
export function setFocusShortcuts(raw: unknown): string[] {
  const cur = loadFocus()
  cur.shortcuts = normalizeShortcuts(raw)
  saveFocus()
  return cur.shortcuts
}

/** 追加一条专注记录并立即落盘 */
export function appendFocusRecord(record: FocusRecord): void {
  const cur = loadFocus()
  cur.records.push(record)
  saveFocus()
}

export function getFocusRecords(): FocusRecord[] {
  return loadFocus().records
}

export function getFocusRecordCount(): number {
  return loadFocus().records.length
}

function pad2(n: number): string {
  return String(n).padStart(2, '0')
}

function dateKey(ts: number): string {
  const d = new Date(ts)
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`
}

function timeText(ts: number): string {
  const d = new Date(ts)
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`
}

function fullTimeText(ts: number): string {
  const d = new Date(ts)
  return `${dateKey(ts)} ${timeText(ts)}`
}

/** 把毫秒时长格式化为「X 小时 Y 分 Z 秒」/「X 分钟」/「X 分 Y 秒」/「X 秒」 */
export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000))
  if (total < 60) return `${total} 秒`
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  if (h === 0) return s === 0 ? `${m} 分钟` : `${m} 分 ${s} 秒`
  const parts = [`${h} 小时`]
  if (m > 0) parts.push(`${m} 分`)
  if (s > 0) parts.push(`${s} 秒`)
  return parts.join(' ')
}

/** 导出文件名（不含目录） */
export function defaultExportFilename(now = Date.now()): string {
  return `小笨狗专注记录_${dateKey(now)}.txt`
}

/**
 * 生成导出的日记式文本：
 * 按日期分组（最近日期在前），同一天内按开始时间正序，每行含起止时刻、内容、实际时长与完成状态。
 */
export function formatFocusTxt(records: FocusRecord[], now = Date.now()): string {
  const sorted = [...records].sort((a, b) => a.startedAt - b.startedAt)
  const totalMs = sorted.reduce((sum, r) => sum + r.durationMs, 0)
  const lines: string[] = [
    '小笨狗专注记录',
    `导出时间：${fullTimeText(now)}`,
    `共 ${sorted.length} 条记录，累计专注 ${formatDuration(totalMs)}`
  ]

  const groups = new Map<string, FocusRecord[]>()
  for (const r of sorted) {
    const key = dateKey(r.startedAt)
    const list = groups.get(key)
    if (list) list.push(r)
    else groups.set(key, [r])
  }
  const dates = Array.from(groups.keys()).sort().reverse()
  for (const date of dates) {
    lines.push('')
    lines.push(date)
    for (const r of groups.get(date) ?? []) {
      const status = r.completed ? '已完成' : '提前结束'
      lines.push(
        `  ${timeText(r.startedAt)} ~ ${timeText(r.endedAt)}  ${r.content}  ${formatDuration(r.durationMs)}  [${status}]`
      )
    }
  }
  return `${lines.join('\n')}\n`
}
