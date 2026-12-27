# Hermes 记忆复用验证

[English](hermes.md) · **简体中文**

UMI 0.5 继续直接依赖 Pi。记忆写入由本机 Rust 和 SQLite 负责。我们用原版 Hermes 做可重复运行的对照实验，桌面包不携带它的 Python 运行时或代码副本。

## 验证了什么

在 macOS arm64 上，用临时目录替代用户目录，在导入前指定 `HERMES_HOME`。脚本调用原版 `tools.memory_tool.MemoryStore`，没有启动完整 Agent、连接模型或读取个人记录。

| 版本                                                                                                                                     | 环境           | 纠正方式         | 模拟宿主回滚后     |
| ---------------------------------------------------------------------------------------------------------------------------------------- | -------------- | ---------------- | ------------------ |
| [PyPI 0.19.0](https://pypi.org/project/hermes-agent/0.19.0/)                                                                             | CPython 3.12.4 | replace 整条替换 | 事项消失，记忆仍在 |
| [NousResearch 源码 95e707d](https://github.com/NousResearch/hermes-agent/tree/95e707d1a2d73f8624480957e192a7bdb4cb6e5b)，pyproject 1.0.6 | CPython 3.14.3 | patch 局部修改   | 事项消失，记忆仍在 |

两版均通过分类隔离、完全重复去重、歧义删除拒绝、快照固定、纠正、重载、移除与超长内容拒绝测试。在宿主 SQLite 事务中插入模拟事项，调用 Hermes 写入一条标记，随后抛出异常。事务回滚后重新构造 MemoryStore，标记依然存在。实验只说明原版 Markdown 写入不会参与调用方的 SQLite 事务。它不衡量 Hermes 自身的文件一致性或模型判断质量。

[内置存储实现](https://github.com/NousResearch/hermes-agent/blob/95e707d1a2d73f8624480957e192a7bdb4cb6e5b/tools/memory_tool_store.py)和[外部提供方管理器](https://github.com/NousResearch/hermes-agent/blob/95e707d1a2d73f8624480957e192a7bdb4cb6e5b/agent/memory_manager.py)分工不同。前者直接维护 USER.md、MEMORY.md，后者管理插件生命周期。替换存储后还要适配本机权限、来源、索引和故障恢复。单独引入管理器无法解决事务问题。重用原版的可行替代是增加可靠事件队列及补偿机制，同时维护两份数据，现阶段没有足够收益。

## 如何复验

在项目根目录的临时开发环境使用 uv 和 Git。以下命令针对 macOS，使用相互独立的环境，下载依赖后探针本身不需要模型。不要使用 Python 的 -O 选项。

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

探针输出 `passed=true` 表示复现预期，`survives_host_rollback=true` 表示发现跨存储不一致。UMI 对应的回执失败用例要求反过来，事项、记忆、FTS 索引均为空，移除故障后原输入可以重试。更新基准时先固定新版本，检查导入依赖和语义变化，再决定更新哪些契约。上游变更不会自动进入安装包。

## UMI 维护的边界

- [记忆检索](../src-tauri/src/db/memory.rs)负责中文词组、英文词、检索预算和设置。旧记录迁移为个人偏好。最多三条始终使用，另取最多五条按需记录，共享 1500 字符的按需预算。暂停的记录退出索引。列表查询只提供摘要，完整清单在设置中。
- [学习规则](../src-tauri/src/db/memory/learning.rs)为一次请求生成固定的个人偏好和跨事项协作约定。UMI 在同一次模型回复中最多建议一条。只有主对话可提议写入。事项评论不写长期记忆，协作 Agent 不接收这两组记忆。规则文本不授予权限。
- 纠正必须有明确改动信号，目标属于本轮可编辑记录，且与输入的词组匹配分数在同类可见记录中唯一最高。歧义、跨类、手写、手动改写内容或分类、固定、暂停、越界的目标均不改写。只有用户能在设置里删除。更正保留 ID 并切换来源，原消息和对应回复退出近期上下文，历史原文仍可见。其他独立记录中的引用不会被连带清除。
- [提交逻辑](../src-tauri/src/db/agent.rs)核对运行权、记忆版本和事项版本。失败时共同回滚。已成功提交后用户的「撤销事项」仍只处理事项，记忆可在设置中单独修改。
- 仍依赖模型和关键词，可能漏掉间接纠正、同义表达或误判稳定偏好。没有全历史语义去重、后台画像或敏感信息识别保证。请勿输入凭据。

## 何时再考虑 Honcho

[Honcho](https://github.com/plastic-labs/honcho) 可以从长期事件中后台推断用户特征，支持托管服务、本地服务和自托管。此次仅核对官方实现与部署说明。没有部署服务或做推断质量对比。若将来需要从分散的历史行为中学习，可用相同的脱敏样本对照近期纠正、一次性例外、反复偏好和删除后重现。比较误记率、召回率、纠正时延、调用成本与离线行为。若收益明确，可让它提供候选建议，仍由 UMI 统一校验和提交。
