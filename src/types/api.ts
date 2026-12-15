// 跨层类型（与设计文档 §5.2 / §8.3 对齐，字段 camelCase）

export type AppError = { code: string; message: string; kind?: string; detail?: unknown }

export type ReaderKind = 'barcode-keyboard' | 'barcode-camera' | 'nfc-pcsc' | 'mock'
export type EntityType = 'BOOK' | 'BORROWER'
export type CodeType = 'BARCODE' | 'NFC_UID' | 'QR_CODE' | 'RFID'

export interface ReaderCapabilities {
  pushOnly: boolean
  needsFocus: boolean
  supportsBatch: boolean
  requiresDevice: boolean
}

export interface IdentificationEvent {
  eventId: string
  source: ReaderKind
  readerId: string
  rawCode: string
  codeTypeHint?: CodeType | null
  targetHint?: EntityType | null
  capturedAt: string
  confidence?: number | null
}

export interface ReaderHealth {
  kind: ReaderKind
  running: boolean
  device: string | null
  detail: string | null
}

export interface ReaderKindInfo {
  kind: ReaderKind
  name: string
  available: boolean
  capabilities: ReaderCapabilities | null
}

export type SessionPhase = 'idle' | 'cardReady' | 'bookReady' | 'bothReady'

export interface SessionView {
  phase: SessionPhase
  borrower: { id: number; name: string } | null
  book: { id: number; title: string } | null
  hint: string
  lastEventId?: string | null
  expiresAt?: string | null
  error?: string | null
}

export interface BorrowReceipt {
  loanId: number
  bookTitle: string
  borrowerName: string
  dueAt: string
}

export interface ReturnReceipt {
  loanId: number
  bookTitle: string
  borrowerName: string
  returnedAt: string
}

export interface Book {
  id: number
  isbn: string | null
  title: string
  author: string | null
  publisher: string | null
  category: string | null
  status: 'AVAILABLE' | 'BORROWED' | 'LOST' | 'REPAIR'
  createdAt: string
  updatedAt: string
}

export interface Borrower {
  id: number
  name: string
  className: string | null
  grade: string | null
  status: 'ACTIVE' | 'SUSPENDED' | 'GRADUATED'
  maxQuota: number
  createdAt: string
}

export interface Loan {
  id: number
  bookId: number
  borrowerId: number
  borrowedAt: string
  dueAt: string
  returnedAt: string | null
  renewedCount: number
  status: 'OPEN' | 'RETURNED' | 'OVERDUE' | 'LOST'
  bookTitle: string | null
  borrowerName: string | null
}

export interface Identifier {
  id: number
  code: string
  codeType: CodeType
  entityType: EntityType
  entityId: number
  isPrimary: boolean
  enabled: boolean
}

export interface AppConfig {
  reader: {
    mode: ReaderKind
    dedupeWindowMs: number
    maxGapMs: number
    deviceNameHint: string
    minCodeLen: number
  }
  loan: {
    defaultDays: number
    maxRenew: number
    defaultQuota: number
    blockOnOverdue: boolean
  }
  feedback: { sound: boolean; autoCommit: boolean }
}

export interface Page<T> {
  items: T[]
  total: number
}

export interface PageQuery {
  keyword?: string
  status?: string
  borrowerId?: number
  onlyOverdue?: boolean
  limit?: number
  offset?: number
}

export interface ImportReport {
  ok: number
  errors: string[]
}

export interface AuditLog {
  id: number
  action: string
  entityType: string | null
  entityId: number | null
  payloadJson: string | null
  createdAt: string
}
