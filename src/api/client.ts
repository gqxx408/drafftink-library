// invoke 统一封装：错误码 → 中文文案映射 + 错误结构化（设计文档 §8.3）
import { invoke } from '@tauri-apps/api/core'
import type { AppError } from '../types/api'

const MESSAGES: Record<string, string> = {
  E_IDENT_EMPTY: '码为空或过短，请重新扫描',
  E_IDENT_UNKNOWN: '未登记的卡或书',
  E_IDENT_DUPLICATE: '重复识别，已忽略',
  E_SESSION_INCOMPLETE: '请先完成卡与书的扫描',
  E_SESSION_EXPIRED: '会话已超时，请重新扫描',
  E_BORROWER_INACTIVE: '读者状态异常（停用或已毕业）',
  E_QUOTA_EXCEEDED: '超出可借册数',
  E_BOOK_NOT_AVAILABLE: '图书不可借阅（已借出 / 维修 / 遗失）',
  E_OVERDUE_BLOCKED: '有逾期未还记录，请处理后重试',
  E_LOAN_NOT_FOUND: '未找到在借记录',
  E_RENEW_LIMIT: '续借次数已用尽',
  E_READER_NOT_READY: '读卡器 / 适配器未就绪，请到设置页检查',
  E_DB_BUSY: '系统繁忙，请稍后重试',
  E_DB_CONSTRAINT: '数据冲突，请检查是否已存在相同记录',
  E_INVALID_ARG: '输入参数有误',
}

export class IpcError extends Error {
  code: string
  kind?: string
  detail?: unknown
  constructor(e: AppError) {
    super(MESSAGES[e.code] || e.message || '操作失败')
    this.name = 'IpcError'
    this.code = e.code
    this.kind = e.kind
    this.detail = e.detail
  }
}

export function toAppError(e: unknown): AppError {
  if (e && typeof e === 'object' && 'code' in e) {
    return e as AppError
  }
  return { code: 'E_UNKNOWN', message: String(e) }
}

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args)
  } catch (e) {
    throw new IpcError(toAppError(e))
  }
}

export function friendlyMessage(code: string): string {
  return MESSAGES[code] || '操作失败'
}
