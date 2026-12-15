PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;

CREATE TABLE IF NOT EXISTS schema_migration (
  version     INTEGER PRIMARY KEY,
  description TEXT NOT NULL,
  applied_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE IF NOT EXISTS book (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  isbn       TEXT,
  title      TEXT NOT NULL,
  author     TEXT,
  publisher  TEXT,
  category   TEXT,
  status     TEXT NOT NULL DEFAULT 'AVAILABLE'
             CHECK (status IN ('AVAILABLE','BORROWED','LOST','REPAIR')),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS idx_book_title    ON book(title);
CREATE INDEX IF NOT EXISTS idx_book_status   ON book(status);
CREATE INDEX IF NOT EXISTS idx_book_isbn     ON book(isbn);

CREATE TABLE IF NOT EXISTS borrower (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  name       TEXT NOT NULL,
  class_name TEXT,
  grade      TEXT,
  status     TEXT NOT NULL DEFAULT 'ACTIVE'
             CHECK (status IN ('ACTIVE','SUSPENDED','GRADUATED')),
  max_quota  INTEGER NOT NULL DEFAULT 3 CHECK (max_quota >= 0),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS idx_borrower_name  ON borrower(name);
CREATE INDEX IF NOT EXISTS idx_borrower_class ON borrower(class_name);

CREATE TABLE IF NOT EXISTS identifier (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  code        TEXT NOT NULL,
  code_type   TEXT NOT NULL CHECK (code_type IN ('BARCODE','NFC_UID','QR_CODE','RFID')),
  entity_type TEXT NOT NULL CHECK (entity_type IN ('BOOK','BORROWER')),
  entity_id   INTEGER NOT NULL,
  is_primary  INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0,1)),
  enabled     INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
  created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (code, code_type)
);
CREATE INDEX IF NOT EXISTS idx_ident_entity
  ON identifier(entity_type, entity_id, enabled);
CREATE UNIQUE INDEX IF NOT EXISTS uq_ident_primary
  ON identifier(entity_type, entity_id) WHERE is_primary = 1;

CREATE TABLE IF NOT EXISTS loan (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  book_id         INTEGER NOT NULL REFERENCES book(id)     ON DELETE RESTRICT,
  borrower_id     INTEGER NOT NULL REFERENCES borrower(id) ON DELETE RESTRICT,
  borrowed_at     TEXT NOT NULL,
  due_at          TEXT NOT NULL,
  returned_at     TEXT,
  renewed_count   INTEGER NOT NULL DEFAULT 0,
  status          TEXT NOT NULL DEFAULT 'OPEN'
                  CHECK (status IN ('OPEN','RETURNED','OVERDUE','LOST')),
  book_ident_code TEXT,
  card_ident_code TEXT,
  operator        TEXT,
  CHECK (returned_at IS NULL OR status <> 'OPEN')
);
CREATE UNIQUE INDEX IF NOT EXISTS uq_loan_open_book
  ON loan(book_id) WHERE status = 'OPEN';
CREATE INDEX IF NOT EXISTS idx_loan_borrower ON loan(borrower_id, status);
CREATE INDEX IF NOT EXISTS idx_loan_due      ON loan(due_at) WHERE status = 'OPEN';

CREATE TABLE IF NOT EXISTS audit_log (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  action       TEXT NOT NULL,
  entity_type  TEXT,
  entity_id    INTEGER,
  payload_json TEXT,
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS idx_audit_time ON audit_log(created_at DESC);

CREATE TABLE IF NOT EXISTS app_config (
  key        TEXT PRIMARY KEY,
  value      TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
