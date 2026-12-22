-- 001_init.sql
-- 批语规则表 + 排盘记录表
BEGIN;

CREATE TABLE IF NOT EXISTS judgment_rules (
    id          BIGSERIAL PRIMARY KEY,
    code        TEXT NOT NULL UNIQUE,
    category    TEXT NOT NULL,
    title       TEXT NOT NULL,
    condition   JSONB NOT NULL DEFAULT '{"all":[]}'::jsonb,
    text        TEXT NOT NULL,
    source      TEXT,
    source_type TEXT NOT NULL DEFAULT 'compiled',
    priority    INTEGER NOT NULL DEFAULT 100,
    enabled     BOOLEAN NOT NULL DEFAULT TRUE,
    tags        JSONB NOT NULL DEFAULT '[]'::jsonb,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_judgment_rules_category ON judgment_rules (category);
CREATE INDEX IF NOT EXISTS idx_judgment_rules_enabled ON judgment_rules (enabled);
CREATE INDEX IF NOT EXISTS idx_judgment_rules_condition_gin ON judgment_rules USING GIN (condition);

CREATE TABLE IF NOT EXISTS chart_records (
    id             BIGSERIAL PRIMARY KEY,
    input_datetime TEXT NOT NULL,
    gender         TEXT,
    day_boundary   TEXT NOT NULL DEFAULT '子初换日(23:00)',
    chart          JSONB NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_chart_records_created_at ON chart_records (created_at DESC);

COMMIT;
