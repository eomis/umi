# Learning from repeated observations

**English** · [简体中文](honcho.zh-CN.md)

## What the experiment checks

[Honcho 3.10.0](https://github.com/plastic-labs/honcho/tree/69acf8be378a0736d646ec07501046facfcd419f) distinguishes speakers and subjects, derives evidence-backed observations and stores representations for retrieval and further reasoning. This system uses model calls, queues, database transactions and vector retrieval.

The [probe](../experiments/honcho_profile.py) uses original message formatting and representation logic with synthetic structured output and stand-ins for unused dependencies. It checks speaker isolation, boundaries, duplicate and invalid references, and session scope. Repeated merges of the same batch produced one fact. The same observation in a second session produced two facts in total and zero automatic generalizations. This isolated test did not run the full service or measure live model quality.

## Reproduce

Use Git and uv from the repository root in a disposable macOS environment.

```sh
D=$(mktemp -d)
SHA=69acf8be378a0736d646ec07501046facfcd419f
git init -q "$D/src"
git -C "$D/src" fetch --depth=1 https://github.com/plastic-labs/honcho.git "$SHA"
git -C "$D/src" checkout --detach FETCH_HEAD
uv venv --python 3.14.3 "$D/env"
uv pip install --python "$D/env/bin/python" pydantic==2.14.4
env -i PATH=/usr/bin:/bin HOME="$D" PYTHONPATH="$D/src" "$D/env/bin/python" -B experiments/honcho_profile.py
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib db::memory
```

## umi implementation

Learning is on by default. The main chat model can suggest an observation with its existing reply. Notes only makes no model call and learns nothing automatically. The [local rules](../src-tauri/src/db/memory/learning.rs) require observations on three distinct days within 90 days before promoting a repeated habit. Evidence links let you revisit the source. Review, clear or disable learning in Settings.

Repeated phrases from the first 300 characters of evidence can add up to 12 retrieval terms. Editing the memory clears prior evidence and makes it manual. Pausing removes it from retrieval. One-time exceptions should not erase a habit. No extra service or background model call is required.

Matching still depends on consistent wording. Evaluate paraphrases, reversed preferences, third-party quotes and deletion before adding service dependencies. Track incorrect promotion, retrieval hits, correction time and cost separately.
