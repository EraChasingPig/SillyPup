import { useEffect, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import {
  FOCUS_SHORTCUT_MAX_COUNT,
  FOCUS_SHORTCUT_MAX_LEN,
  FOCUS_UNKNOWN_CONTENT,
  POMODORO_MAX_MINUTES,
  POMODORO_MIN_MINUTES
} from '../../shared/types'
import './prompt.css'

const params = new URLSearchParams(location.search)
const initialValue = params.get('initial') ?? '25'

function Prompt(): JSX.Element {
  const [minutes, setMinutes] = useState(initialValue)
  const [content, setContent] = useState('')
  const [shortcuts, setShortcuts] = useState<string[]>([])
  const [selected, setSelected] = useState('')
  const [error, setError] = useState('')
  const minutesRef = useRef<HTMLInputElement>(null)

  useEffect(() => {
    minutesRef.current?.focus()
    minutesRef.current?.select()
    let cancelled = false
    void window.api.getFocusShortcuts().then((list) => {
      if (!cancelled) setShortcuts(list)
    })
    return () => {
      cancelled = true
    }
  }, [])

  // 弹窗任意位置按 Esc 都取消
  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') window.api.cancelPrompt()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const saveShortcuts = async (next: string[]): Promise<void> => {
    try {
      const normalized = await window.api.setFocusShortcuts(next)
      setShortcuts(normalized)
    } catch {
      setError('快捷选项保存失败')
    }
  }

  const addShortcut = async (): Promise<void> => {
    const text = content.replace(/\s+/g, ' ').trim()
    if (!text) {
      setError('请先填写专注内容，再添加为快捷选项')
      return
    }
    if (text === FOCUS_UNKNOWN_CONTENT) {
      setError(`「${FOCUS_UNKNOWN_CONTENT}」不需要添加为快捷选项`)
      return
    }
    if (text.length > FOCUS_SHORTCUT_MAX_LEN) {
      setError(`快捷选项最多 ${FOCUS_SHORTCUT_MAX_LEN} 个字`)
      return
    }
    if (shortcuts.includes(text)) {
      setError('该快捷选项已存在')
      return
    }
    if (shortcuts.length >= FOCUS_SHORTCUT_MAX_COUNT) {
      setError(`快捷选项最多保存 ${FOCUS_SHORTCUT_MAX_COUNT} 个`)
      return
    }
    setError('')
    setContent(text)
    setSelected(text)
    await saveShortcuts([...shortcuts, text])
  }

  const removeShortcut = async (): Promise<void> => {
    if (!selected) return
    setError('')
    const next = shortcuts.filter((s) => s !== selected)
    setSelected('')
    await saveShortcuts(next)
  }

  const submit = (): void => {
    const n = Number(minutes)
    if (!Number.isInteger(n)) {
      setError('请输入整数分钟')
      return
    }
    if (n < POMODORO_MIN_MINUTES || n > POMODORO_MAX_MINUTES) {
      setError(`请输入 ${POMODORO_MIN_MINUTES} ~ ${POMODORO_MAX_MINUTES} 之间的整数`)
      return
    }
    window.api.submitPrompt({ minutes: n, content })
  }

  return (
    <div className="prompt-card">
      <p className="prompt-title">开始专注</p>

      <label className="prompt-label" htmlFor="focus-minutes">
        专注时长
      </label>
      <div className="prompt-row">
        <input
          id="focus-minutes"
          ref={minutesRef}
          className={`prompt-input${error ? ' has-error' : ''}`}
          type="number"
          min={POMODORO_MIN_MINUTES}
          max={POMODORO_MAX_MINUTES}
          step={1}
          value={minutes}
          onChange={(e) => {
            setMinutes(e.target.value)
            setError('')
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter') submit()
          }}
        />
        <span className="prompt-unit">分钟</span>
      </div>

      <label className="prompt-label" htmlFor="focus-content">
        专注内容
      </label>
      <input
        id="focus-content"
        className="prompt-input prompt-text"
        type="text"
        maxLength={100}
        placeholder={`这次专注要做什么？（留空记为“${FOCUS_UNKNOWN_CONTENT}”）`}
        value={content}
        onChange={(e) => {
          const v = e.target.value
          setContent(v)
          if (selected && v !== selected) setSelected('')
          setError('')
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') submit()
        }}
      />

      <label className="prompt-label" htmlFor="focus-shortcut">
        快捷选项
      </label>
      <div className="prompt-row">
        <select
          id="focus-shortcut"
          className="prompt-select"
          value={selected}
          onChange={(e) => {
            const v = e.target.value
            setSelected(v)
            if (v) {
              setContent(v)
              setError('')
            }
          }}
        >
          <option value="">{shortcuts.length ? '选择已有快捷选项…' : '暂无快捷选项'}</option>
          {shortcuts.map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
        <button
          type="button"
          className="prompt-icon-btn"
          title="把当前内容添加为快捷选项"
          onClick={() => void addShortcut()}
        >
          +
        </button>
        <button
          type="button"
          className="prompt-icon-btn"
          title="删除当前选中的快捷选项"
          disabled={!selected}
          onClick={() => void removeShortcut()}
        >
          −
        </button>
      </div>

      <p className={`prompt-hint${error ? ' is-error' : ''}`}>
        {error || `${POMODORO_MIN_MINUTES} ~ ${POMODORO_MAX_MINUTES} 分钟，内容留空记为“${FOCUS_UNKNOWN_CONTENT}”`}
      </p>

      <div className="prompt-actions">
        <button type="button" className="btn btn-ghost" onClick={() => window.api.cancelPrompt()}>
          取消
        </button>
        <button type="button" className="btn btn-primary" onClick={submit}>
          开始
        </button>
      </div>
    </div>
  )
}

const container = document.getElementById('root')
if (container) {
  createRoot(container).render(<Prompt />)
}
