CREATE TABLE IF NOT EXISTS folder_column_widths(
    folder TEXT NOT NULL, column_id TEXT NOT NULL, width REAL NOT NULL,
    modified INTEGER NOT NULL, accessed INTEGER NOT NULL,
    PRIMARY KEY(folder, column_id));
