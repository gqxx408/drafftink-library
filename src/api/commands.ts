// 命令的类型化封装（设计文档 §8.1）
import { call } from './client'
import type {
  AppConfig, AuditLog, Book, Borrower, BorrowReceipt, CodeType, Identifier, ImportReport,
  Loan, Page, PageQuery, ReaderHealth, ReaderKind, ReaderKindInfo, ReturnReceipt, SessionView,
} from '../types/api'

export const api = {
  // 识别
  getReaderStatus: () => call<ReaderHealth>('get_reader_status'),
  listReaderKinds: () => call<ReaderKindInfo[]>('list_reader_kinds'),
  switchReader: (kind: ReaderKind) => call<ReaderHealth>('switch_reader', { kind }),
  submitScan: (rawCode: string) => call<void>('submit_scan', { rawCode }),
  injectMockEvent: (rawCode: string, codeType?: CodeType) =>
    call<void>('inject_mock_event', { rawCode, codeType: codeType ?? null }),

  // 会话与借阅
  getSession: () => call<SessionView>('get_session'),
  resetSession: () => call<void>('reset_session'),
  confirmBorrow: () => call<BorrowReceipt>('confirm_borrow'),
  returnBook: (rawCode: string) => call<ReturnReceipt>('return_book', { rawCode }),
  renewLoan: (loanId: number) => call<Loan>('renew_loan', { loanId }),

  // 查询与管理
  listBooks: (query: PageQuery) => call<Page<Book>>('list_books', { query }),
  getBook: (id: number) => call<Book>('get_book', { id }),
  upsertBook: (input: Partial<Book> & { title: string }) => call<number>('upsert_book', { input }),
  listBorrowers: (query: PageQuery) => call<Page<Borrower>>('list_borrowers', { query }),
  upsertBorrower: (input: Partial<Borrower> & { name: string }) =>
    call<number>('upsert_borrower', { input }),
  listLoans: (query: PageQuery) => call<Page<Loan>>('list_loans', { query }),
  listOverdue: (query: PageQuery) => call<Page<Loan>>('list_overdue', { query }),
  listIdentifiers: (entityType: string, entityId: number) =>
    call<Identifier[]>('list_identifiers', { entityType, entityId }),
  bindIdentifier: (code: string, codeType: CodeType, entityType: string, entityId: number, isPrimary: boolean) =>
    call<void>('bind_identifier', { code, codeType, entityType, entityId, isPrimary }),
  importCsv: (kind: string, content: string) => call<ImportReport>('import_csv', { kind, content }),

  // 配置与备份
  getAppConfig: () => call<AppConfig>('get_app_config'),
  updateAppConfig: (patch: unknown) => call<AppConfig>('update_app_config', { patch }),
  listAudit: (limit?: number) => call<AuditLog[]>('list_audit', { limit: limit ?? 100 }),
  backupNow: () => call<string>('backup_now'),
  listBackups: () => call<string[]>('list_backups'),
  restoreBackup: (fileName: string) => call<void>('restore_backup', { fileName }),
}
