-- 003_judgment_explain.sql（SQLite）
-- 批语规则增加白话文讲解字段
BEGIN;

ALTER TABLE judgment_rules
    ADD COLUMN explain TEXT NOT NULL DEFAULT '';

COMMIT;
