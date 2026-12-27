"""Probe the unmodified upstream store in an empty profile. No model or user files."""
import json
import os
import sys
import sqlite3
import tempfile
from pathlib import Path


def probe(root):
    os.environ.update(HOME=root, USERPROFILE=root, HERMES_HOME=root)
    from tools.memory_tool import MemoryStore, get_memory_dir

    assert Path(get_memory_dir()).resolve().is_relative_to(Path(root).resolve())

    def load():
        db = MemoryStore()
        db.load_from_disk()
        return db

    store = load()
    assert store.add("user", "周三晚上不排会")["success"]
    assert store.add("user", "周三晚上不排会")["success"]
    assert store.add("memory", "交付约定：先跑测试")["success"]
    assert not store.format_for_system_prompt("user")
    first = load()
    snapshot = first.format_for_system_prompt("user")
    assert snapshot.count("周三晚上不排会") == 1
    assert "先跑测试" not in snapshot
    assert "先跑测试" in first.format_for_system_prompt("memory")
    assert first.add("user", "周三上午看周报")["success"]
    assert not first.remove("user", "周三")["success"]
    partial = hasattr(first, "patch")
    if partial:
        assert first.patch("user", "周三晚上", "周四晚上")["success"]
    else:
        assert first.replace("user", "周三晚上不排会", "周四晚上不排会")["success"]
    assert snapshot == first.format_for_system_prompt("user")
    changed = load()
    assert "周四晚上不排会" in changed.format_for_system_prompt("user")
    assert changed.remove("user", "周四晚上不排会")["success"]
    assert not changed.add("user", "x" * 1800)["success"]
    after = load().format_for_system_prompt("user")
    assert "周四晚上" not in after and "周三上午看周报" in after
    # Does a failed host transaction undo an upstream write?
    db = sqlite3.connect(":memory:")
    db.execute("CREATE TABLE tasks (id INTEGER)")
    try:
        with db:
            db.execute("INSERT INTO tasks VALUES (1)")
            assert changed.add("memory", "rollback-marker")["success"]
            raise RuntimeError("simulate receipt failure")
    except RuntimeError as exc:
        assert str(exc) == "simulate receipt failure"
    assert db.execute("SELECT count(*) FROM tasks").fetchone()[0] == 0
    db.close()
    persisted = "rollback-marker" in load().format_for_system_prompt("memory")
    assert persisted, "Re-evaluate upstream transaction behavior"
    files = sorted(str(p.relative_to(root)) for p in Path(root).rglob("*.md"))
    assert "memories/USER.md" in files and "memories/MEMORY.md" in files
    print(json.dumps({"passed": True, "python": sys.version.split()[0],
                      "store": MemoryStore.__module__, "partial_edit": partial,
                      "survives_host_rollback": persisted, "files": files}, ensure_ascii=False))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O to enable assertions")
    with tempfile.TemporaryDirectory() as directory:
        probe(directory)
