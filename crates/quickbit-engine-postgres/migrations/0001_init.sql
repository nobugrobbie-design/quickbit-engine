-- QuickBit engine baseline schema.
--
-- Signals are normalized; the derived intelligence (clusters, cases, insights,
-- recommendations, decisions, snapshot, telemetry, learned memories) is stored
-- as one JSONB document per scope. That document is rebuilt atomically from the
-- signals by the engine, which keeps the write path simple and the read path
-- fast. JSONB operators can still query inside it.

CREATE TABLE IF NOT EXISTS qb_signals (
    scope_id    TEXT        NOT NULL,
    id          UUID        NOT NULL,
    data        JSONB       NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL,
    seq         BIGSERIAL,
    PRIMARY KEY (scope_id, id)
);

CREATE INDEX IF NOT EXISTS qb_signals_scope_seq_idx
    ON qb_signals (scope_id, seq);

CREATE TABLE IF NOT EXISTS qb_intelligence (
    scope_id    TEXT        PRIMARY KEY,
    data        JSONB       NOT NULL,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Durable outcome history. The derived decisions are recreated on every
-- rebuild; this table is the stable record used by history views and by the
-- "problem solved" rule.
CREATE TABLE IF NOT EXISTS qb_decision_outcomes (
    id           UUID        PRIMARY KEY,
    scope_id     TEXT        NOT NULL,
    decision_id  UUID        NOT NULL,
    problem_key  TEXT        NOT NULL,
    action       TEXT        NOT NULL,
    solved       BOOLEAN     NOT NULL,
    outcome      TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS qb_decision_outcomes_scope_created_idx
    ON qb_decision_outcomes (scope_id, created_at DESC);

CREATE INDEX IF NOT EXISTS qb_decision_outcomes_scope_problem_idx
    ON qb_decision_outcomes (scope_id, problem_key);
