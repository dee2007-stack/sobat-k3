-- Migration 0003: Integrasi SSO Geulis & Sinkronisasi Pegawai bpomBandung

ALTER TABLE users
    ADD COLUMN IF NOT EXISTS geulis_user_id BIGINT UNIQUE,
    ADD COLUMN IF NOT EXISTS geulis_pegawai_id BIGINT UNIQUE,
    ADD COLUMN IF NOT EXISTS unit_kerja VARCHAR(200) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS auth_source VARCHAR(16) NOT NULL DEFAULT 'local',
    ADD COLUMN IF NOT EXISTS last_synced_at TIMESTAMPTZ;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'users_auth_source_check'
    ) THEN
        ALTER TABLE users
            ADD CONSTRAINT users_auth_source_check CHECK (auth_source IN ('local', 'sso'));
    END IF;
END$$;

CREATE TABLE IF NOT EXISTS synced_employees (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    geulis_pegawai_id BIGINT NOT NULL UNIQUE,
    geulis_user_id BIGINT UNIQUE,
    nip VARCHAR(64) NOT NULL DEFAULT '',
    email VARCHAR(160) NOT NULL DEFAULT '',
    full_name VARCHAR(200) NOT NULL,
    jabatan VARCHAR(200) NOT NULL DEFAULT '',
    unit_kerja VARCHAR(200) NOT NULL DEFAULT '',
    pangkat_golongan VARCHAR(120) NOT NULL DEFAULT '',
    jenis_pegawai VARCHAR(100) NOT NULL DEFAULT '',
    kedudukan VARCHAR(100) NOT NULL DEFAULT '',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    synced_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_synced_employees_nip ON synced_employees (nip);
CREATE INDEX IF NOT EXISTS idx_synced_employees_email ON synced_employees (email);
CREATE INDEX IF NOT EXISTS idx_synced_employees_unit ON synced_employees (unit_kerja);
