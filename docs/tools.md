# Task tools

**English** · [简体中文](tools.zh-CN.md)

## Save a draft from a task comment

Ask for a text file in a task comment. When umi offers a draft, open its preview. The draft stays in the task until you decide whether to create a file on disk.

1. If creating files is off, choose a dedicated folder or review the one already in use. **Allow and preview** grants permission to create new files and takes you to the preview. It leaves the file system unchanged.
2. Check the task, source comment, destination and full text. **Cancel** closes the proposal. **Approve once and run** creates the file without overwriting an existing one. If the task, draft or permissions change, open a new preview.
3. The result shows the filename and location. Choose **Copy location** to keep the full path. A short comment in the original task records the filename, run number and, for a draft, source comment number. Adding this receipt makes no model request and includes neither the path nor file contents. The receipt can appear in later task context.

If the file was created but the receipt could not be saved, the result still shows the location. Keep it and check the file before taking further action.

## Permission scope

Task tool permissions start off. [Read access in chat](guide.md) is separate and starts on. **All tasks share the same folder and permissions until you quit umi.** Closing the window while umi stays in the tray keeps the grants active. Each action requires separate approval. Saving or revoking access cancels pending approvals across all tasks and stops waiting for running tools. Already sent requests can still take effect.

Use **Task actions → Task tools** to run a tool manually. Manage local access there or open **Settings → Agents → Permissions** for all options, including MCP. **Revoke all** appears only when access is active.

## Try a local operation

1. Create a dedicated folder outside umi’s data directory. Enter its real absolute path, for example `/Users/alex/Documents/Notes` or `C:\Users\Alex\Documents\Notes`. Select the operations you need and save.
2. Choose **Create a new text file**, enter `outline.md` and some text. Review the full destination and contents. Cancel to leave the folder untouched, or approve once. Existing files cannot be overwritten.
3. Choose **Read a text file** or the system counter and enter the same relative path. The counter pipes text into `/usr/bin/wc -l -w -c` on macOS (newlines, words, bytes) or System32’s `find.exe /C /V ""` on Windows (lines). The program receives no path or custom arguments.

Use existing subfolders separated by `/`. Names can contain letters, numbers, spaces, underscores, hyphens, periods and parentheses. Hidden names, links, devices and paths outside the folder are refused. Files must be UTF-8 and end in .txt, .md, .csv, .json or .log. Keep each file, input, formatted argument object and output within 32 KiB.

## Run a skill with an Agent

Add an Ollama model in Connections. Optionally assign it to an enabled Agent. Put instructions in `summary/SKILL.md` inside the allowed folder, for example “Return three bullets summarizing the supplied text.” Enable the skill permission. Select the model or Agent, enter the relative path and paste the text to summarize.

**Load and review** reads that file. Approval sends the displayed snapshot, Agent name, role and input to `127.0.0.1:11434/api/chat`. No task history or personal memory is added. Check that the local service and model are trusted, as the service itself may use the network. umi only displays text. It never executes code, follows file references or runs another tool from the response. Saving output as a new file requires separate approval.

## Connect MCP

Use a trusted [Streamable HTTP server](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports) supporting MCP 2025-06-18 at `http://127.0.0.1:PORT/mcp` (1024–65535). umi sends no credentials and follows no redirects or proxies. The server runs with its own permissions, including any network and file access. umi’s folder limits apply only to its built-in operations.

Leave names blank for discovery only. Approve **List MCP tools** to inspect the first page. To allow calls, save up to 32 exact names separated by commas. Select a name, supply a JSON object matching its schema, then review the destination and arguments. Each approval opens a fresh session, initializes it and checks the first page before an optional single call. Responses may be JSON or SSE. umi accepts text and structured results, with a 128 KiB response limit. Server-initiated requests are unsupported.

## Recovery

Only one action runs at a time. The two-minute approval is bound to the task revision, permissions and reviewed input. A task edit or closure invalidates it. Network calls and the counter share a 30-second execution budget per run. **Stop waiting** prevents subsequent steps and discards late results. Sent requests and file creation already in progress may still take effect. Check the destination before retrying, including for incomplete files after a failure.

**Recent runs** shows up to 30 entries per task. New records keep the operation, run number, revisions, time, status and error category. A successful file entry can include its filename, size and SHA-256 digest. MCP calls include the tool name. The log omits full paths, server addresses, approval tokens, arguments and output text. Copy text or the file location before leaving. Interrupted operations are marked at startup and never replayed. [Return to the guide](guide.md).
