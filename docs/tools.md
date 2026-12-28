# Task tools

**English** · [简体中文](tools.zh-CN.md)

Open an active task and choose the wrench in the header. **Permissions** is also in **Settings → Agents**. All access starts off and ends when UMI quits. Saving permissions invalidates pending approvals and stops active tools. Chat, comments and scheduled jobs cannot start tools.

## Try a local operation

1. Create a dedicated folder outside UMI’s data directory. Enter its real absolute path, for example `/Users/alex/Documents/Notes` or `C:\Users\Alex\Documents\Notes`. Select the operations you need and save.
2. Choose **Create a new text file**, enter `outline.md` and some text. Review the full destination and contents. Cancel to leave the folder untouched, or approve once. Existing files cannot be overwritten.
3. Choose **Read a text file** or the system counter and enter the same relative path. The counter pipes text into `/usr/bin/wc -l -w -c` on macOS (newlines, words, bytes) or System32’s `find.exe /C /V ""` on Windows (lines). The program receives no path or custom arguments.

Use existing subfolders separated by `/`. Names can contain letters, numbers, spaces, underscores, hyphens, periods and parentheses. Hidden names, links, devices and paths outside the folder are refused. Files must be UTF-8 and end in .txt, .md, .csv, .json or .log. Keep each file, input, formatted argument object and output within 32 KiB.

## Run a skill with an Agent

Add an Ollama model in Connections. Optionally assign it to an enabled Agent. Put instructions in `summary/SKILL.md` inside the allowed folder, for example “Return three bullets summarizing the supplied text.” Enable the skill permission. Select the model or Agent, enter the relative path and paste the text to summarize.

**Load and review** reads that file. Approval sends the displayed snapshot, Agent name, role and input to `127.0.0.1:11434/api/chat`. No task history or personal memory is added. Check that the local service and model are trusted, as the service itself may use the network. UMI only displays text. It never executes code, follows file references or runs another tool from the response. Saving output as a new file requires separate approval.

## Connect MCP

Use a trusted [Streamable HTTP server](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports) supporting MCP 2025-06-18 at `http://127.0.0.1:PORT/mcp` (1024–65535). UMI sends no credentials and follows no redirects or proxies. The server runs with its own permissions, including any network and file access. UMI’s folder limits apply only to its built-in operations.

Leave names blank for discovery only. Approve **List MCP tools** to inspect the first page. To allow calls, save up to 32 exact names separated by commas. Select a name, supply a JSON object matching its schema, then review the destination and arguments. Each approval opens a fresh session, initializes it and checks the first page before an optional single call. Responses may be JSON or SSE. UMI accepts text and structured results, with a 128 KiB response limit. Server-initiated requests are unsupported.

## Recovery

Only one action runs at a time. The two-minute approval is bound to the task revision, permissions and reviewed input. A task edit or closure invalidates it. Network calls and the counter share a 30-second execution budget per run. Stop prevents subsequent steps and discards late results. Sent requests and file creation already in progress may still take effect. Check the destination before retrying, including for incomplete files after a failure.

**Recent runs** shows up to 30 entries per task. SQLite keeps the operation, target (including paths), revisions, timestamp, status, error category and successful byte count and SHA-256 digest. Approval tokens, request bodies and outputs stay out of the log. Copy needed output before leaving. Interrupted operations are marked at startup and never replayed. [Return to the guide](guide.md).
