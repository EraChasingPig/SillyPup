import { app } from 'electron'
import { existsSync, readFileSync, writeFileSync } from 'fs'
import { join } from 'path'
import {
  EMPTY_MEMO_CONTENT,
  MEMO_MIN_HEIGHT,
  MEMO_MIN_WIDTH
} from '../shared/types'
import type { MemoBounds, MemoContent } from '../shared/types'

/** 备忘录持久化数据（保存在 userData/memo.json） */
export interface MemoData {
  /** 上次是否处于打开状态，下次启动按原样恢复 */
  enabled: boolean
  /** 是否固定：最顶层、鼠标穿透、不可编辑 */
  pinned: boolean
  /** 窗口位置与尺寸；null 表示首次打开时按主屏默认位置摆放 */
  bounds: MemoBounds | null
  /** 固定前可编辑状态的位置尺寸：固定时可能为显示全部内容被撑高，解除固定后恢复这里 */
  prePinBounds: MemoBounds | null
  content: MemoContent
}

const DEFAULTS: MemoData = {
  enabled: false,
  pinned: false,
  bounds: null,
  prePinBounds: null,
  content: { ...EMPTY_MEMO_CONTENT }
}

/** 内容输入很频繁，写盘防抖间隔 */
const WRITE_DEBOUNCE_MS = 300

let cache: MemoData | null = null
let writeTimer: NodeJS.Timeout | null = null

function memoPath(): string {
  return join(app.getPath('userData'), 'memo.json')
}

function pickString(v: unknown): string {
  return typeof v === 'string' ? v : ''
}

/** 容忍字段缺失或类型不对，逐项回落到空串 */
export function normalizeMemoContent(raw: unknown): MemoContent {
  const c = (raw ?? {}) as Partial<Record<keyof MemoContent, unknown>>
  return {
    doing: pickString(c.doing),
    purpose: pickString(c.purpose),
    today: pickString(c.today),
    week: pickString(c.week),
    long: pickString(c.long)
  }
}

function normalizeBounds(raw: unknown): MemoBounds | null {
  if (!raw || typeof raw !== 'object') return null
  const b = raw as Partial<Record<keyof MemoBounds, unknown>>
  const nums = [b.x, b.y, b.width, b.height]
  if (!nums.every((v) => typeof v === 'number' && Number.isFinite(v))) return null
  return {
    x: Math.round(b.x as number),
    y: Math.round(b.y as number),
    width: Math.max(MEMO_MIN_WIDTH, Math.round(b.width as number)),
    height: Math.max(MEMO_MIN_HEIGHT, Math.round(b.height as number))
  }
}

/** 读取备忘录数据；文件损坏或不存在时回落到默认值，不阻断启动 */
export function loadMemo(): MemoData {
  if (cache) return cache

  try {
    if (existsSync(memoPath())) {
      const raw = JSON.parse(readFileSync(memoPath(), 'utf-8')) as Partial<MemoData>
      cache = {
        enabled: typeof raw.enabled === 'boolean' ? raw.enabled : DEFAULTS.enabled,
        pinned: typeof raw.pinned === 'boolean' ? raw.pinned : DEFAULTS.pinned,
        bounds: normalizeBounds(raw.bounds),
        prePinBounds: normalizeBounds(raw.prePinBounds),
        content: normalizeMemoContent(raw.content)
      }
      return cache
    }
  } catch {
    // 落到下面的重置逻辑
  }

  cache = { ...DEFAULTS, content: { ...EMPTY_MEMO_CONTENT } }
  return cache
}

/** 立即写盘：退出、显隐切换、拖拽/缩放结束等关键时机调用 */
export function saveMemoNow(): void {
  if (writeTimer) {
    clearTimeout(writeTimer)
    writeTimer = null
  }
  if (!cache) return
  try {
    writeFileSync(memoPath(), JSON.stringify(cache, null, 2), 'utf-8')
  } catch {
    // 写盘失败不影响运行，下次启动回落到上次成功保存的内容
  }
}

/**
 * 合并修改并落盘。
 * immediate=false 时防抖 300ms，避免每次按键都同步写文件。
 */
export function updateMemo(patch: Partial<MemoData>, immediate = false): MemoData {
  const cur = loadMemo()
  cache = {
    ...cur,
    ...patch,
    content: patch.content !== undefined ? normalizeMemoContent(patch.content) : cur.content
  }
  if (immediate) {
    saveMemoNow()
  } else {
    if (writeTimer) clearTimeout(writeTimer)
    writeTimer = setTimeout(() => {
      writeTimer = null
      saveMemoNow()
    }, WRITE_DEBOUNCE_MS)
  }
  return cache
}
