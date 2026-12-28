# Connecting a model

**English** · [简体中文](providers.zh-CN.md)

In **Settings → Connections**, choose a single source for the main assistant. umi owns storage, context selection, permissions and recovery. A detected tool remains inactive until selected. Model listings do not prove account access.

| Source          | Requirements and behavior                                                                                                                                                                                                                       |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Compatible API  | Enter a full base URL such as `https://api.openai.com/v1`. Chat Completions JSON mode is required. Remote URLs require HTTPS. Loopback HTTP is allowed.                                                                                         |
| Ollama          | Uses `127.0.0.1:11434`. Select an installed model.                                                                                                                                                                                              |
| Claude Code     | Use `claude auth login` in a terminal if needed. The installed version must support noninteractive JSON, disabling tools and disabling session persistence. Check login and choose an alias or model ID.                                        |
| Codex CLI       | Requires app-server, structured output, ephemeral runs and tool restrictions. Inspect the local catalog or enter an ID. Usage reads the [app-server](https://developers.openai.com/codex/app-server/) rate limit response on demand.            |
| CodeBuddy CLI   | Requires noninteractive mode, restricted tools and MCP, controlled sources and a single response. Model candidates can come from the installation or command help. Detection does not verify login. Quota warnings reflect calls since startup. |
| Antigravity CLI | Uses [agy in headless mode](https://antigravity.google/docs/cli/headless/). The model picker reads `agy models`. umi sends one prompt over stdin with sandboxing and [tool restrictions](https://antigravity.google/docs/permissions/) enabled. |
| Gemini CLI      | Discovery only.                                                                                                                                                                                                                                 |

On Windows, direct launches require an executable. Script wrappers may appear in discovery. Return to the CLI default to let the tool select its own model. Usage checks do not send a test prompt.

## Choosing a model and reasoning effort

Choose the assistant’s connection in Settings → Connections. Open the model button beside a local tool to set its defaults. Each agent can choose its own model and effort on the same device. Changing the assistant’s model leaves the agent's choice intact. Find executable paths under Connection diagnostics.

Default effort sends no override. Codex options come from [model/list](https://developers.openai.com/codex/app-server/). Antigravity variants retain their full model ID. CodeBuddy, [Claude Code](https://code.claude.com/docs/en/cli-reference) and other Antigravity models use the CLI effort option. Available levels depend on the installed version and model. Compatible APIs receive `reasoning_effort` only when selected. Leave the default if the service lacks support. Ollama uses its model defaults.

## Data flow

The main model can receive recent turns, matched excerpts, the nickname, relevant memories, tasks and dates. A current quote can accompany a message. Quoted text does not select a task, authorize a delegate or supply search terms for memory. The profile photo stays on the device. A delegate receives its role, the selected task, budgeted discussion and current instructions. Attached references are forwarded only for a named worker in the selected task. If the user asks to continue or revise a draft and permits continuation, it may read up to 8,000 characters of prior Agent output for that task. A different provider may process that text.

Keys are scoped to a normalized address in the system credential store. Do not put secrets in Agent instructions. Switching providers can send locally retained history to a new provider. Review [security guidance](../SECURITY.md) first.

## Checking a failed call

**Settings → Connections → Connection diagnostics** opens the recording switch. Recording is off by default. Turn it on before reproducing a problem and refresh after the call ends. Choose **More → Clear** to keep recording with an empty list. Collapsing the section keeps your recording preference. It covers the main assistant, delegates and scheduled model calls through the provider adapters. A reply can still fail content validation. Retries are separate calls and may incur charges. Check the original task before retrying. A timeout can leave work running upstream. umi keeps the selected provider.

The process keeps up to 50 completed attempts in memory, newest first. Entries include the adapter, configured model ID (possibly private), completion time, elapsed time, a fixed outcome category and reported usage. They exclude URLs, executable paths, credentials, request and reply bodies, account data and raw errors. Clear also excludes calls already in flight. Turning recording off clears the list. Restarting resets it. This control covers the diagnostic list only. Workspace messages and task receipts have their own retention rules.

- Compatible API replies can report prompt and completion tokens. Ollama can report prompt evaluation and generation counts. JSON print tools can report input and output tokens and total USD cost. umi reads only those fields when present. Cache accounting can differ and costs may differ from the invoice. The Codex final message file provides no token breakdown.
- Codex quota windows are a separate, on-demand snapshot. Refresh after sign-in or a reset. Claude checks sign-in. CodeBuddy checks local help and may report the previous call status. Missing fields stay unavailable.
- An HTTP connection test reads up to 500 model names. Some gateways omit aliases or block listing. For authentication errors, check the saved key or local sign-in. For timeouts, restore service or check the local process, test again, then manually retry with the intended model.
