"""Run from any directory with Python 3.10+ and a sibling FastExplorer checkout.

SQL-only experiment. No application, files under a user profile, or real database
is opened. The only modeled steps are identified at their call sites.
"""

import json
from pathlib import Path
import sqlite3


ROOT = Path(__file__).resolve().parents[3]
DDL = (ROOT / "docs/interoperability/data-v1.sql").read_text(encoding="utf-8")
RS = (ROOT / "src/tags/sqlite.rs").read_text(encoding="utf-8").split("#[cfg(test)]")[0]
CS = (ROOT.parent / "FastExplorer/FastExplorer/Data/TagAssignmentsRepository.cs").read_text(encoding="utf-8")


def sql(source, delimiter, start):
    # Fail if a different version of the repository changed or duplicated a statement.
    (query,) = [part.strip() for part in source.split(delimiter) if part.strip().startswith(start)]
    return query


def report(case, **values):
    print(json.dumps(dict(case=case, **values), sort_keys=True))


def check_case(db):
    # Input is ASCII so these comparisons agree with OrdinalIgnoreCase.
    def compare(left, right):
        assert left.isascii() and right.isascii()
        return (left.upper() > right.upper()) - (left.upper() < right.upper())

    for name in ("WINDOWS_PATH", "ORDINAL_NOCASE"):
        db.create_collation(name, compare)
    assign = sql(CS.split("Task AssignTagAsync(")[1].split("Task UnassignTagAsync(")[0],
                 '"""', "INSERT OR IGNORE INTO tag_assignments(")
    unassign = sql(CS.split("Task UnassignTagAsync(")[1].split("Task<IReadOnlyList<TagDto>>")[0],
                   '"""', "DELETE FROM tag_assignments")
    for folder, tag in (("Test", "home"), ("TEST", "hobby")):
        result = db.execute(assign, {"path": rf"C:\{folder}\report.txt", "tagKey": tag})
        assert result.rowcount == 1
    load = sql(RS, '"', "SELECT a.path,t.tag_key_id")
    rows = db.execute(load).fetchall()
    assert len(rows) == 2
    # Model Tags::assign: use the spelling of the first returned path for all
    # assignments in its case-insensitive entry. Do not assume SQLite row order.
    first_path, first_id = rows[0]
    other_path, other_id = rows[1]
    assert first_path != other_path and first_path.upper() == other_path.upper()
    assert first_id != other_id
    remove = sql(RS, '"', "DELETE FROM tag_assignments WHERE path=?")
    changes = db.execute(remove, (first_path, other_id)).rowcount
    remaining = db.execute(load).fetchall()
    control = db.execute(unassign, {"path": first_path, "tagKey": {1: "home", 2: "hobby"}[other_id]}).rowcount
    report("mixed_case", before=rows, rust_changes=changes, after=remaining, wpf_control_changes=control)
    assert changes == 0 and set(rows) == set(remaining) and control == 1


def check_reuse(db):
    def create(name):
        # Model load + Edit::Add: last loaded maximum plus one.
        next_id = db.execute("SELECT MAX(tag_key_id)+1 FROM tag_keys").fetchone()[0]
        db.execute(sql(RS, '"', "INSERT INTO tag_keys(tag_key_id"), (next_id, name.lower(), name, "#123456", 100))
        db.execute(sql(RS, '"', "INSERT INTO tags(tag_key_id,owner)"), (next_id,))
        return next_id

    with db:
        original = create("A")
    with db:
        assert db.execute(sql(RS, '"', "DELETE FROM tag_keys WHERE tag_key_id=?1"), (original,)).rowcount == 1
    with db:
        replacement = create("B")
    # Model stale draft from the first window: same numeric ID, different key.
    with db:
        changes = db.execute(sql(RS, '"', "UPDATE tag_keys SET display_name="),
                             ("A-edited", "#234567", 100, original)).rowcount
    after = db.execute("SELECT key,display_name,color FROM tag_keys WHERE tag_key_id=?", (replacement,)).fetchone()
    report("stale_draft", original_id=original, replacement_id=replacement, changes=changes, after=after)
    assert original == replacement and changes == 1 and after == ("b", "A-edited", "#234567")


if __name__ == "__main__":
    report("environment", sqlite=sqlite3.sqlite_version)
    for probe in (check_case, check_reuse):
        connection = sqlite3.connect(":memory:")
        try:
            connection.execute("PRAGMA foreign_keys=ON")
            connection.executescript(DDL)
            probe(connection)
            assert not connection.execute("PRAGMA foreign_key_check").fetchall()
        finally:
            connection.close()
