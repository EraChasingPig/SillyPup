import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { PointerEvent as ReactPointerEvent } from 'react'
import { createRoot } from 'react-dom/client'
import { EMPTY_MEMO_CONTENT } from '../../shared/types'
import type { MemoContent, MemoResizeEdge } from '../../shared/types'
import './memo.css'

const SECTIONS: ReadonlyArray<{
  key: keyof MemoContent
  label: string
  placeholder: string
}> = [
  { key: 'doing', label: '现在在做的事情', placeholder: '现在正在做什么…' },
  { key: 'purpose', label: '现在的目的', placeholder: '做这件事是为了什么…' },
  { key: 'today', label: '今日任务', placeholder: '一行一条…' },
  { key: 'week', label: '本周任务', placeholder: '一行一条…' },
  { key: 'long', label: '长期任务', placeholder: '一行一条…' }
]

const RESIZE_EDGES: readonly MemoResizeEdge[] = ['n', 's', 'e', 'w', 'nw', 'ne', 'sw', 'se']

/** 输入防抖：连续打字不逐键发 IPC，停下后再保存 */
const SAVE_DEBOUNCE_MS = 200

/**
 * 备忘录面板：
 * - 可编辑（未固定）：顶部工具条（拖拽区 + 固定按钮）、虚线边框、八向缩放热区；
 * - 固定：工具条与边框全部隐藏，只剩文字；窗口本身由主进程设为穿透且不可聚焦。
 * 文字 100% 不透明，背景几乎全透明，靠深色文字阴影保证浅色 / 深色壁纸上都能看清。
 */
function Memo(): JSX.Element {
  const [pinned, setPinned] = useState(false)
  const [content, setContent] = useState<MemoContent>({ ...EMPTY_MEMO_CONTENT })
  const contentRef = useRef(content)
  contentRef.current = content
  const saveTimer = useRef<number | null>(null)
  const bodyRef = useRef<HTMLDivElement>(null)
  const rootRef = useRef<HTMLDivElement>(null)
  /** ResizeObserver 回调里需要读取最新的固定态 */
  const pinnedRef = useRef(pinned)
  pinnedRef.current = pinned
  /** 已向主进程请求过的目标窗口高度，避免反复请求同一高度 */
  const fitRequestedRef = useRef<number | null>(null)
  /** 请求撑高后主进程可能受工作区限制没增高，延时复查一次再决定是否缩小字号 */
  const fitTimer = useRef<number | null>(null)

  // 启动时向主进程取一次状态；固定态变化由主进程推送
  useEffect(() => {
    let cancelled = false
    void window.api.getMemoState().then((s) => {
      if (cancelled) return
      contentRef.current = s.content
      setPinned(s.pinned)
      setContent(s.content)
    })
    const off = window.api.onMemoState((s) => {
      setPinned(s.pinned)
    })
    const flush = (): void => {
      if (saveTimer.current !== null) {
        window.clearTimeout(saveTimer.current)
        saveTimer.current = null
      }
      window.api.memoSave(contentRef.current)
    }
    window.addEventListener('beforeunload', flush)
    return () => {
      cancelled = true
      off()
      window.removeEventListener('beforeunload', flush)
      if (fitTimer.current !== null) {
        window.clearTimeout(fitTimer.current)
        fitTimer.current = null
      }
      flush()
    }
  }, [])

  // 文本框随内容自动增高；面板整体滚动
  const growInputs = (): void => {
    const body = bodyRef.current
    if (!body) return
    body.querySelectorAll('textarea').forEach((el) => {
      el.style.height = 'auto'
      el.style.height = `${el.scrollHeight}px`
    })
  }

  /**
   * 固定态自适应：隐藏工具条后重新量内容高度。
   * 放不下时先请主进程撑高窗口（受屏幕工作区高度限制），
   * 已请求过仍放不下（内容比整块屏幕还高）则按比例缩小字号兜底，
   * 保证固定后不需要滚动也能看到全部内容。
   */
  const fitPinned = (): void => {
    const body = bodyRef.current
    const root = rootRef.current
    if (!body || !root) return
    // 每次重新从原字号量起，避免上一次缩小字号的结果干扰判断
    root.style.setProperty('--memo-scale', '1')
    growInputs()
    body.scrollTop = 0
    const border = 2
    const avail = window.innerHeight
    const needed = Math.ceil(body.scrollHeight) + border
    if (needed > avail) {
      if (fitRequestedRef.current !== needed) {
        fitRequestedRef.current = needed
        window.api.memoFitHeight(needed)
        if (fitTimer.current !== null) window.clearTimeout(fitTimer.current)
        fitTimer.current = window.setTimeout(() => {
          fitTimer.current = null
          if (pinnedRef.current) fitPinned()
        }, 150)
        return
      }
      let scale = 1
      for (let i = 0; i < 12; i++) {
        const contentH = body.scrollHeight + border
        if (contentH <= avail) break
        const ratio = (avail - border) / Math.max(1, body.scrollHeight)
        const next = Math.max(0.4, scale * ratio)
        if (next >= scale - 0.001) break
        scale = next
        root.style.setProperty('--memo-scale', String(scale))
        growInputs()
      }
    }
  }

  /** 回到可编辑态：恢复原字号并清掉撑高请求记录（滚动条恢复可用） */
  const resetPinnedScale = (): void => {
    const root = rootRef.current
    if (!root) return
    if (fitTimer.current !== null) {
      window.clearTimeout(fitTimer.current)
      fitTimer.current = null
    }
    fitRequestedRef.current = null
    root.style.setProperty('--memo-scale', '1')
    growInputs()
  }

  useLayoutEffect(() => {
    if (pinned) fitPinned()
    else resetPinnedScale()
  }, [content, pinned])

  useEffect(() => {
    const body = bodyRef.current
    if (!body || typeof ResizeObserver === 'undefined') return
    const ro = new ResizeObserver(() => {
      growInputs()
      // 固定态下窗口被主进程撑高或显示器变化后，重新检查是否放得下
      if (pinnedRef.current) fitPinned()
    })
    ro.observe(body)
    return () => ro.disconnect()
  }, [])

  const update = (key: keyof MemoContent, value: string): void => {
    const next = { ...contentRef.current, [key]: value }
    contentRef.current = next
    setContent(next)
    if (saveTimer.current !== null) window.clearTimeout(saveTimer.current)
    saveTimer.current = window.setTimeout(() => {
      saveTimer.current = null
      window.api.memoSave(contentRef.current)
    }, SAVE_DEBOUNCE_MS)
  }

  const flushSave = (): void => {
    if (saveTimer.current !== null) {
      window.clearTimeout(saveTimer.current)
      saveTimer.current = null
    }
    window.api.memoSave(contentRef.current)
  }

  /** 拖拽边框 / 角落缩放：按下即通知主进程记录起点，后续只上报光标位移增量 */
  const startResize = (e: ReactPointerEvent<HTMLDivElement>, edge: MemoResizeEdge): void => {
    if (pinned) return
    e.preventDefault()
    e.stopPropagation()
    const target = e.currentTarget
    const pointerId = e.pointerId
    const startX = e.screenX
    const startY = e.screenY
    try {
      target.setPointerCapture(pointerId)
    } catch {
      // 指针捕获失败不影响后续事件
    }
    window.api.memoResizeStart(edge)
    const onMove = (ev: PointerEvent): void => {
      window.api.memoResizeMove(ev.screenX - startX, ev.screenY - startY)
    }
    const finish = (): void => {
      target.removeEventListener('pointermove', onMove)
      target.removeEventListener('pointerup', finish)
      target.removeEventListener('pointercancel', finish)
      try {
        target.releasePointerCapture(pointerId)
      } catch {
        // 已释放则忽略
      }
      window.api.memoResizeEnd()
    }
    target.addEventListener('pointermove', onMove)
    target.addEventListener('pointerup', finish)
    target.addEventListener('pointercancel', finish)
  }

  return (
    <div ref={rootRef} className={`memo${pinned ? ' is-pinned' : ''}`}>
      {!pinned && (
        <header className="memo-bar">
          <span className="memo-title">备忘录</span>
          <button
            type="button"
            className="memo-pin-btn"
            onClick={() => {
              flushSave()
              window.api.memoPin()
            }}
          >
            固定
          </button>
        </header>
      )}

      <div className="memo-body" ref={bodyRef}>
        {SECTIONS.map(({ key, label, placeholder }) => (
          <section className="memo-section" key={key}>
            <label className="memo-label" htmlFor={`memo-${key}`}>
              {label}
            </label>
            <textarea
              id={`memo-${key}`}
              className="memo-input"
              value={content[key]}
              readOnly={pinned}
              tabIndex={pinned ? -1 : 0}
              placeholder={pinned ? undefined : placeholder}
              spellCheck={false}
              onChange={(e) => update(key, e.target.value)}
              onBlur={flushSave}
            />
          </section>
        ))}
      </div>

      {!pinned &&
        RESIZE_EDGES.map((edge) => (
          <div
            key={edge}
            className={`memo-resize memo-resize-${edge}`}
            onPointerDown={(e) => startResize(e, edge)}
          />
        ))}
    </div>
  )
}

const container = document.getElementById('root')
if (container) {
  createRoot(container).render(<Memo />)
}
