-- 001_init.sql（SQLite）
-- 批语规则表 + 排盘记录表
BEGIN;

CREATE TABLE IF NOT EXISTS judgment_rules (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    code        TEXT NOT NULL UNIQUE,
    category    TEXT NOT NULL,
    title       TEXT NOT NULL,
    condition   TEXT NOT NULL DEFAULT '{"all":[]}',
    text        TEXT NOT NULL,
    source      TEXT,
    source_type TEXT NOT NULL DEFAULT 'compiled',
    priority    INTEGER NOT NULL DEFAULT 100,
    enabled     INTEGER NOT NULL DEFAULT 1,
    tags        TEXT NOT NULL DEFAULT '[]',
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime')),
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'))
);

CREATE INDEX IF NOT EXISTS idx_judgment_rules_category ON judgment_rules (category);
CREATE INDEX IF NOT EXISTS idx_judgment_rules_enabled ON judgment_rules (enabled);

CREATE TABLE IF NOT EXISTS chart_records (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    input_datetime TEXT NOT NULL,
    gender         TEXT,
    day_boundary   TEXT NOT NULL DEFAULT '子初换日(23:00)',
    chart          TEXT NOT NULL,
    created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'))
);

CREATE INDEX IF NOT EXISTS idx_chart_records_created_at ON chart_records (created_at DESC);

COMMIT;
