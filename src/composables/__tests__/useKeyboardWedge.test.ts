// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { isEditableTarget } from '../useKeyboardWedge'

describe('useKeyboardWedge · isEditableTarget', () => {
  it('识别 input/textarea/select 为可编辑', () => {
    for (const tag of ['input', 'textarea', 'select']) {
      const el = document.createElement(tag)
      expect(isEditableTarget(el)).toBe(true)
    }
  })

  it('识别 contentEditable', () => {
    const div = document.createElement('div')
    div.setAttribute('contenteditable', 'true')
    expect(isEditableTarget(div)).toBe(true)
  })

  it('普通 div 与 null 不是可编辑目标', () => {
    expect(isEditableTarget(document.createElement('div'))).toBe(false)
    expect(isEditableTarget(null)).toBe(false)
  })
})

describe('扫码字符间隔阈值判别', () => {
  const MAX_GAP_MS = 50
  const MIN_LEN = 6

  function classify(gaps: number[], totalLen: number) {
    let lastAt = 0
    let buffer = ''
    let scanned = 0
    for (const gap of gaps) {
      const now = lastAt + gap
      if (now - lastAt > MAX_GAP_MS) buffer = ''
      lastAt = now
      buffer += 'X'
    }
    buffer += 'X'.repeat(Math.max(0, totalLen - gaps.length))
    if (buffer.length >= MIN_LEN) scanned++
    return scanned
  }

  it('毫秒级连发视为扫码', () => {
    expect(classify([5, 5, 5, 5, 5], 6)).toBe(1)
  })

  it('大间隔视为手工输入并清空缓冲', () => {
    expect(classify([200, 200, 200, 200, 200], 6)).toBe(0)
  })
})
