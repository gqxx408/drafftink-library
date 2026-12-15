import { describe, expect, it } from 'vitest'
import { friendlyMessage, IpcError } from '../../api/client'
import type { AppError } from '../../types/api'

describe('错误码 → 中文文案映射', () => {
  it('映射已知错误码', () => {
    expect(friendlyMessage('E_IDENT_UNKNOWN')).toBe('未登记的卡或书')
    expect(friendlyMessage('E_QUOTA_EXCEEDED')).toBe('超出可借册数')
    expect(friendlyMessage('E_RENEW_LIMIT')).toBe('续借次数已用尽')
  })

  it('未知错误码兜底', () => {
    expect(friendlyMessage('E_WHATEVER')).toBe('操作失败')
  })
})

describe('IpcError', () => {
  it('保留 code 并展示友好文案', () => {
    const e: AppError = { code: 'E_BOOK_NOT_AVAILABLE', message: '原始错误' }
    const err = new IpcError(e)
    expect(err.code).toBe('E_BOOK_NOT_AVAILABLE')
    expect(err.message).toBe('图书不可借阅（已借出 / 维修 / 遗失）')
  })

  it('未知码回退到后端 message', () => {
    const err = new IpcError({ code: 'E_X', message: '后端说明' })
    expect(err.message).toBe('后端说明')
  })
})
