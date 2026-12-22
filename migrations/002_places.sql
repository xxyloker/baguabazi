-- 002_places.sql
-- 省级行政区 + 城市经纬度表（用于界面省市联动与真太阳时经度填充）
BEGIN;

CREATE TABLE IF NOT EXISTS provinces (
    id         BIGSERIAL PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS cities (
    id          BIGSERIAL PRIMARY KEY,
    province_id BIGINT NOT NULL REFERENCES provinces(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    longitude   DOUBLE PRECISION NOT NULL,
    latitude    DOUBLE PRECISION NOT NULL,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    UNIQUE (province_id, name)
);

CREATE INDEX IF NOT EXISTS idx_cities_province_id ON cities (province_id);

COMMIT;
