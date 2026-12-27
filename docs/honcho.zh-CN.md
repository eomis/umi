# Honcho 与本机主动学习

[English](honcho.md) · **简体中文**

UMI 0.6 让主模型在原本的回复中顺带提取观察，由本机负责跨日归纳、更新和检索。用户不需要部署新服务，也不需要第二个模型。选择远程模型时，原有对话请求仍会发往该服务商。只有「仅记录」时不会调用模型，此时也不会自动学习。

## Honcho 如何学习

本次核对的 [Honcho 源码](https://github.com/plastic-labs/honcho/tree/69acf8be378a0736d646ec07501046facfcd419f) 版本为 3.10.0。以下按该快照描述，运行配置会影响实际行为。

1. 消息有作者、会话和目标对象。`src/deriver/prompts.py` 标出目标本人说过的话和其他人的上下文。Deriver 批量调用模型提取明确事实，并把引用序号解析回消息 ID。
2. `src/crud/representation.py` 负责写入结论和嵌入，按语义、最近记录和推导关系组织可取用的内容。观察者与被观察者分开，允许不同关系持有不同视角。参见 [Reasoning](https://honcho.dev/docs/v3/documentation/core-concepts/reasoning)。
3. [Dreaming](https://honcho.dev/docs/v3/documentation/features/advanced/dreaming) 是实验性的周期整理机制。`src/dreamer/specialists.py` 分别组织演绎、归纳和简短人物摘要的更新。归纳提示要求至少两条来源，按来源数指导置信等级。这是提示词约束，不代表准确率。冲突和过时内容需要额外判断。
4. [Peer Card](https://honcho.dev/docs/v3/documentation/features/advanced/peer-card) 让常用信息保持精简。详细依据仍保留在结论和消息层。UMI 目前以可编辑的偏好和协作约定表达用户画像，没有独立的人格评分或人物摘要。

## 服务边界实验

在 macOS arm64、CPython 3.14.3、Pydantic 2.14.4 环境，运行 [探针](../experiments/honcho_profile.py)。在最小环境直接导入数据表示、Deriver、Dreamer 时分别遇到 dotenv、SQLAlchemy 和 Sentry SDK 依赖。缺包只说明不能原样孤立导入。决定不直接嵌入的主要依据是源码里的模型调用、事务、任务队列和向量检索路径，以及维护第二个服务栈的成本。

对照实验保留原版消息格式化与数据表示代码，替换未使用的数据库类型和 token 计数依赖。输入合成的结构化模型输出。验证作者隔离、消息边界、去除重复和越界引用、会话范围限制。同一批记录重复合并后只剩一条。另一会话的相同观察会保留，最终有两条事实、零条自动归纳。合并本身不会推断偏好。此实验没有启动完整服务、执行 Dreaming 或评估真实模型准确率。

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

## UMI 的实现

- [主模型协议](../src-tauri/src/harness.rs)区分明确偏好和行为观察。主对话每次最多提出一条。只有用户原话可以成为依据。事项评论、协作 Agent、仅记录和本机统计不贡献观察。兼容旧响应时，缺失分类字段的旧式记忆提议沿用直接写入规则。
- [本机观察](../src-tauri/src/db/memory/patterns.rs)按类别、规范化短句和消息的本机日期去重。短句至少四个字符，需与原话有词组交集。近 90 个自然日内三个不同日期才转成按需记忆。此阈值是首版设计选择，尚无统计校准。候选过期后不展示，重启或写入新观察时清理。关闭学习会暂停新增和自动更新，保留现有记录。
- 候选不会加入记忆上下文和全文索引。原对话仍可能按近期消息规则出现。晋升、索引、回复和回执使用同一事务。记忆保存三条原话 ID，来源可展开并跳回。用户可以单独清除观察。删除已归纳记忆会同时移除索引，阻止三条来源及关联回复再次进入近期上下文，保留对话历史。
- 取每条依据开头 300 字中重复出现于至少两条依据的词组，最多 12 个作为额外检索词。例如两次在周报中要求「先给结论」，下次只说「整理周报」也能找回。检索词和依据清单不额外发给模型。修改正文会清除旧依据，改为手动维护。暂停时移除索引。
- 对尚在观察的短句，能识别部分明确否定，如「以后不用先给结论」。临时例外不清除观察。已经生效的记忆沿用原有纠正机制，也可以在设置中直接修改、暂停或删除。

## 局限和后续验收

同义表达依赖主模型输出相同的短句。词组只支持部分中英文匹配，可能遗漏不同表达，也可能因常用词误召回。模型仍可能把临时安排误判为明确偏好。没有后台扫描旧记录、任意语义冲突消解、自动画像长文、跨端同步或独立嵌入服务。

下次评估要固定相同的匿名输入流，比较相同意思的不同表达、长期反转、临时例外、第三人引述、删除后重现。分别计算提议误记、晋升误记、检索命中、纠正耗时和额外成本。只有出现可测的质量收益，再考虑引入独立推断服务。
