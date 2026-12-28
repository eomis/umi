# Security

**English** · [简体中文](SECURITY.zh-CN.md)

## Report a vulnerability

Use **Security → Report a vulnerability** on GitHub if available. Otherwise, open a public issue asking for a private contact channel without describing the flaw. Send details privately once a channel is agreed. Include the commit, OS, impact and minimal reproduction with synthetic data. Do not attach personal databases, API keys, model transcripts or raw logs.

## Local data and model access

The database, migration snapshots and WebView storage contain personal data. Protect your OS account and backups. umi keeps API keys in the system credential store. Avoid entering credentials in chat, comments or memories.

Only connect providers and executables you trust. A local CLI can contact a remote service. Requests can include prior context even after changing providers. A delegate can receive task text, comments, quotes and, when enabled, a previous result. The embedded Pi runtime runs in a separate process without a general-purpose shell tool. Process isolation alone does not provide an OS sandbox.

If a credential leaks, revoke it with the provider and update local settings. Stopping a run cannot retract data already sent.

**Chat file access starts on.** The main model can request directory listings, filename and text searches, and UTF-8 excerpts during an interactive chat. Paths and results can reach its provider without another prompt. Disable this in the profile and permissions settings before using an untrusted provider. Filtering common credential names cannot identify all sensitive text. Tool results are temporary, but replies and explicit attachments remain in history. A read sequence cannot authorize a task mutation, file write or delegation.
