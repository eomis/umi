# Hermes memory experiment

**English** · [简体中文](hermes.zh-CN.md)

## Question

Can the original memory store participate in the same commit as a local task? The [probe](../experiments/hermes_store.py) redirects HERMES_HOME before importing MemoryStore and uses synthetic data. It runs without a model or personal records.

On macOS arm64 the [0.19.0 wheel](https://pypi.org/project/hermes-agent/0.19.0/) on Python 3.12.4 supported whole-record replacement. [Source revision 95e707d](https://github.com/NousResearch/hermes-agent/tree/95e707d1a2d73f8624480957e192a7bdb4cb6e5b) on Python 3.14.3 supported patching. Both passed category separation, duplicate rejection, ambiguous removal, snapshot stability, correction, reload, removal and length checks.

The probe inserts a task inside a host SQLite transaction, writes a memory marker and forces a rollback. The task disappears. The marker survives a fresh store instance in both versions. This demonstrates separate commit boundaries. It does not assess Hermes file integrity or model quality.

## Reproduce

Run from the repository root with Git and uv in a disposable macOS environment. Dependencies are downloaded separately for each version.

```sh
D=$(mktemp -d)
uv venv --python 3.12.4 "$D/wheel"
uv pip install --python "$D/wheel/bin/python" --no-deps hermes-agent==0.19.0
uv pip install --python "$D/wheel/bin/python" PyYAML==6.0.3 ruamel.yaml==0.18.16 pydantic==2.14.4
env -i PATH=/usr/bin:/bin HOME="$D" "$D/wheel/bin/python" -B experiments/hermes_store.py

SHA=95e707d1a2d73f8624480957e192a7bdb4cb6e5b
git init -q "$D/src"
git -C "$D/src" fetch --depth=1 https://github.com/NousResearch/hermes-agent.git "$SHA"
git -C "$D/src" checkout --detach FETCH_HEAD
uv venv --python 3.14.3 "$D/source"
uv pip install --python "$D/source/bin/python" ruamel.yaml==0.18.16 pydantic==2.14.4
env -i PATH=/usr/bin:/bin HOME="$D" PYTHONPATH="$D/src" "$D/source/bin/python" -B experiments/hermes_store.py
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib db::memory
```

## Decision

UMI stores memory and task changes in the same local transaction, validating both versions before commit. The separate Hermes provider manager would still require a storage adapter or a durable synchronization queue. UMI ships neither a copy of Hermes nor a Python runtime. [Memory rules](pi-memory.md) and the [commit path](../src-tauri/src/db/agent.rs) describe the alternative. Undoing a task after commit leaves memory independently editable.
