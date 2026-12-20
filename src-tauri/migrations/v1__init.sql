-- PostgreSQL 17 方言（podman postgres:17-alpine）
-- 时间统一存 RFC3339 UTC 字符串，与 SQLite 版格式一致，便于迁移与前端解析。

CREATE TABLE IF NOT EXISTS schema_migration (
  version     BIGINT PRIMARY KEY,
  description TEXT NOT NULL,
  applied_at  TEXT NOT NULL DEFAULT to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
);

CREATE TABLE IF NOT EXISTS book (
  id         BIGSERIAL PRIMARY KEY,
  isbn       TEXT,
  title      TEXT NOT NULL,
  author     TEXT,
  publisher  TEXT,
  category   TEXT,
  status     TEXT NOT NULL DEFAULT 'AVAILABLE'
             CHECK (status IN ('AVAILABLE','BORROWED','LOST','REPAIR')),
  created_at TEXT NOT NULL DEFAULT to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),
  updated_at TEXT NOT NULL DEFAULT to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
);
CREATE INDEX IF NOT EXISTS idx_book_title    ON book(title);
CREATE INDEX IF NOT EXISTS idx_book_status   ON book(status);
CREATE INDEX IF NOT EXISTS idx_book_isbn     ON book(isbn);

CREATE TABLE IF NOT EXISTS borrower (
  id         BIGSERIAL PRIMARY KEY,
  name       TEXT NOT NULL,
  class_name TEXT,
  grade      TEXT,
  status     TEXT NOT NULL DEFAULT 'ACTIVE'
             CHECK (status IN ('ACTIVE','SUSPENDED','GRADUATED')),
  max_quota  BIGINT NOT NULL DEFAULT 3 CHECK (max_quota >= 0),
  created_at TEXT NOT NULL DEFAULT to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
);
CREATE INDEX IF NOT EXISTS idx_borrower_name  ON borrower(name);
CREATE INDEX IF NOT EXISTS idx_borrower_class ON borrower(class_name);

CREATE TABLE IF NOT EXISTS identifier (
  id          BIGSERIAL PRIMARY KEY,
  code        TEXT NOT NULL,
  code_type   TEXT NOT NULL CHECK (code_type IN ('BARCODE','NFC_UID','QR_CODE','RFID')),
  entity_type TEXT NOT NULL CHECK (entity_type IN ('BOOK','BORROWER')),
  entity_id   BIGINT NOT NULL,
  is_primary  BOOLEAN NOT NULL DEFAULT FALSE,
  enabled     BOOLEAN NOT NULL DEFAULT TRUE,
  created_at  TEXT NOT NULL DEFAULT to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),
  UNIQUE (code, code_type)
);
CREATE INDEX IF NOT EXISTS idx_ident_entity
  ON identifier(entity_type, entity_id, enabled);
CREATE UNIQUE INDEX IF NOT EXISTS uq_ident_primary
  ON identifier(entity_type, entity_id) WHERE is_primary = TRUE;

CREATE TABLE IF NOT EXISTS loan (
  id              BIGSERIAL PRIMARY KEY,
  book_id         BIGINT NOT NULL REFERENCES book(id)     ON DELETE RESTRICT,
  borrower_id     BIGINT NOT NULL REFERENCES borrower(id) ON DELETE RESTRICT,
  borrowed_at     TEXT NOT NULL,
  due_at          TEXT NOT NULL,
  returned_at     TEXT,
  renewed_count   BIGINT NOT NULL DEFAULT 0,
  status          TEXT NOT NULL DEFAULT 'OPEN'
                  CHECK (status IN ('OPEN','RETURNED','OVERDUE','LOST')),
  book_ident_code TEXT,
  card_ident_code TEXT,
  operator        TEXT,
  CHECK (returned_at IS NULL OR status <> 'OPEN')
);
-- 部分唯一索引：同一本书同时只能有一条 OPEN 借阅
CREATE UNIQUE INDEX IF NOT EXISTS uq_loan_open_book
  ON loan(book_id) WHERE status = 'OPEN';
CREATE INDEX IF NOT EXISTS idx_loan_borrower ON loan(borrower_id, status);
CREATE INDEX IF NOT EXISTS idx_loan_due      ON loan(due_at) WHERE status = 'OPEN';

CREATE TABLE IF NOT EXISTS audit_log (
  id           BIGSERIAL PRIMARY KEY,
  action       TEXT NOT NULL,
  entity_type  TEXT,
  entity_id    BIGINT,
  payload_json TEXT,
  created_at   TEXT NOT NULL DEFAULT to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
);
CREATE INDEX IF NOT EXISTS idx_audit_time ON audit_log(created_at DESC);

CREATE TABLE IF NOT EXISTS app_config (
  key        TEXT PRIMARY KEY,
  value      TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
);
