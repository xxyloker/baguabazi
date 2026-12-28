-- 003_judgment_explain.sql
-- 批语规则增加白话文讲解字段
BEGIN;

ALTER TABLE judgment_rules
    ADD COLUMN IF NOT EXISTS explain TEXT NOT NULL DEFAULT '';

COMMIT;
