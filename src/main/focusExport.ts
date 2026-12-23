import { app, BrowserWindow, dialog } from 'electron'
import { writeFileSync } from 'fs'
import { join } from 'path'
import { defaultExportFilename, formatFocusTxt, getFocusRecords } from './focusStore'

/**
 * 弹出系统保存对话框，把全部专注记录导出为 txt。
 * 返回保存路径；用户取消返回 null；写文件失败抛错由调用方提示。
 */
export async function exportFocusTxt(anchor: BrowserWindow): Promise<string | null> {
  const records = getFocusRecords()
  if (records.length === 0) return null
  const result = await dialog.showSaveDialog(anchor, {
    title: '导出专注记录',
    defaultPath: join(app.getPath('documents'), defaultExportFilename()),
    filters: [{ name: '文本文件', extensions: ['txt'] }]
  })
  if (result.canceled || !result.filePath) return null
  // UTF-8 带 BOM，避免 Windows 记事本打开中文乱码
  writeFileSync(result.filePath, `\ufeff${formatFocusTxt(records)}`, 'utf-8')
  return result.filePath
}
