# Connecting a model

**English** · [简体中文](providers.zh-CN.md)

In **Settings → Connections**, choose a single source for the main assistant. UMI owns storage, context selection, permissions and recovery. A detected tool remains inactive until selected. Model listings do not prove account access.

| Source         | Requirements and behavior                                                                                                                                                                                                                       |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Compatible API | Enter a full base URL such as `https://api.openai.com/v1`. Chat Completions JSON mode is required. Remote URLs require HTTPS. Loopback HTTP is allowed.                                                                                         |
| Ollama         | Uses `127.0.0.1:11434`. Select an installed model.                                                                                                                                                                                              |
| Claude Code    | Use `claude auth login` in a terminal if needed. The installed version must support noninteractive JSON, disabling tools and disabling session persistence. Check login and choose an alias or model ID.                                        |
| Codex CLI      | Requires app-server, structured output, ephemeral runs and tool restrictions. Inspect the local catalog or enter an ID. Usage reads the [app-server](https://developers.openai.com/codex/app-server/) rate limit response on demand.            |
| CodeBuddy CLI  | Requires noninteractive mode, restricted tools and MCP, controlled sources and a single response. Model candidates can come from the installation or command help. Detection does not verify login. Quota warnings reflect calls since startup. |
| Gemini CLI     | Discovery only.                                                                                                                                                                                                                                 |

On Windows, direct launches require an executable. Script wrappers may appear in discovery. Return to the CLI default to let the tool select its own model. Usage checks do not send a test prompt.

## Data flow

The main model can receive recent turns, matched excerpts, the nickname, relevant memories, tasks and dates. Quotes travel with their new messages. The profile photo stays on the device. A delegate receives its role, the selected task, recent comments and current input. If continuation is permitted, it may read up to 8,000 characters of prior Agent output for that task. A different provider may process that text.

Keys are scoped to a normalized address in the system credential store. Do not put secrets in Agent instructions. Switching providers can send locally retained history to a new provider. Review [security guidance](../SECURITY.md) first.
