CREATE TABLE IF NOT EXISTS meta (
    key   TEXT NOT NULL PRIMARY KEY,
    value TEXT NOT NULL
);

-- ========= tags =========

CREATE TABLE IF NOT EXISTS tag_keys (
    tag_key_id   INTEGER PRIMARY KEY,
    key          TEXT    NOT NULL UNIQUE,
    display_name TEXT    NOT NULL,
    color        TEXT    NOT NULL,
    sort_order   INTEGER NOT NULL,
    is_system    INTEGER NOT NULL DEFAULT 0,
    created_utc  TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS tags (
    tag_id     INTEGER PRIMARY KEY,
    tag_key_id INTEGER NOT NULL,
    owner      TEXT    NULL,
    FOREIGN KEY (tag_key_id)
        REFERENCES tag_keys(tag_key_id)
        ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS tag_assignments (
    path         TEXT    NOT NULL,
    tag_id       INTEGER NOT NULL,
    assigned_utc TEXT    NOT NULL,
    PRIMARY KEY (path, tag_id),
    FOREIGN KEY (tag_id)
        REFERENCES tags(tag_id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS ix_tags_tag_key_id
    ON tags(tag_key_id);

CREATE INDEX IF NOT EXISTS ix_tag_assignments_tag_id
    ON tag_assignments(tag_id);

CREATE INDEX IF NOT EXISTS ix_tag_assignments_path
    ON tag_assignments(path);

-- ========= stats / rules =========

CREATE TABLE IF NOT EXISTS folder_stats (
    path           TEXT    NOT NULL PRIMARY KEY,
    open_count     INTEGER NOT NULL DEFAULT 0,
    move_in_count  INTEGER NOT NULL DEFAULT 0,
    move_out_count INTEGER NOT NULL DEFAULT 0,
    last_open_utc  TEXT    NULL
);

CREATE TABLE IF NOT EXISTS keyword_rules (
    keyword    TEXT    NOT NULL PRIMARY KEY,
    tag_key_id INTEGER NOT NULL,
    weight     INTEGER NOT NULL,
    FOREIGN KEY (tag_key_id)
        REFERENCES tag_keys(tag_key_id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS ix_keyword_rules_tag_key_id
    ON keyword_rules(tag_key_id);

CREATE TABLE IF NOT EXISTS move_penalties (
    from_path TEXT    NOT NULL,
    to_path   TEXT    NOT NULL,
    penalty   INTEGER NOT NULL,
    PRIMARY KEY (from_path, to_path)
);

INSERT OR IGNORE INTO tag_keys
    (key, display_name, color, sort_order, is_system, created_utc)
VALUES
    ('home',      'Home',      '#3B82F6', 1, 1, CURRENT_TIMESTAMP),
    ('hobby',     'Hobby',     '#8B5CF6', 2, 1, CURRENT_TIMESTAMP),
    ('work',      'Work',      '#EF4444', 3, 1, CURRENT_TIMESTAMP),
    ('photos',    'Photos',    '#EAB308', 4, 1, CURRENT_TIMESTAMP),
    ('important', 'Important', '#22C55E', 5, 1, CURRENT_TIMESTAMP);

INSERT INTO tags(tag_key_id, owner)
SELECT k.tag_key_id, NULL
FROM tag_keys k
WHERE NOT EXISTS (
    SELECT 1 FROM tags t
    WHERE t.tag_key_id = k.tag_key_id AND t.owner IS NULL
);
