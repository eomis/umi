import { test as base, expect } from '@playwright/test'
import type { Workspace, ImportSummary, Action, Worker, JobCommand } from '../../src/domain'
import { applyExample } from '../../src/example'
import { empty } from '../../src/domain'
export const test = base.extend<{ workspace: void }>({
  workspace: [
    async ({ page }, use) => {
      await page.exposeFunction('applyFixture', (db: Workspace, action: Action) => ({
        id: applyExample(db, action),
        db,
      }))
      await page.addInitScript((state: Workspace) => {
        const key = 'fixture'
        let db: Workspace = JSON.parse(localStorage.getItem(key) || 'null') ?? state
        let recording = false
        let cleared = false
        const invoke = async (
          command: string,
          payload: {
            enabled?: boolean | null
            clear?: boolean
            nickname?: string
            provider?: Worker['provider']
            progress: { onmessage: (phase: string) => void }
            command: JobCommand
            action: Action
            workers: Worker[]
            task: number
            comment: number
            base: string
          },
        ) => {
          if (command === 'choose_project') return 'sample\n\nREADME.md\nPreview content'
          if (command === 'pending_restore') return null
          const now = Math.floor(Date.now() / 1000)
          if (command === 'job_command') {
            const action = payload.command
            if (action.kind === 'submit') {
              const id = db.comments.length + 1
              db.comments.push({
                id,
                role: 'user',
                task: action.task,
                body: action.body,
                created: now,
                receipt: null,
              })
              db.jobs = [
                {
                  id: 1,
                  task: action.task,
                  input: id,
                  state: 'queued',
                  reason: '',
                  due: action.due ?? now,
                  attempt: 0,
                  agent: action.agent,
                  preview: null,
                },
              ]
            } else if (action.kind === 'cancel' && db.jobs?.[0]) db.jobs[0].state = 'cancelled'
            else throw Error('Unexpected job command')
            localStorage.setItem(key, JSON.stringify(db))
            return
          }
          if (command === 'check_update') {
            sessionStorage.setItem('checks', String(Number(sessionStorage.getItem('checks')) + 1))
            if (sessionStorage.getItem('offline')) throw 'updateNetwork'
            return JSON.parse(sessionStorage.getItem('update') ?? 'null')
          }
          if (command === 'download_update') {
            sessionStorage.setItem('download', JSON.stringify(payload))
            if (sessionStorage.getItem('tampered')) throw 'updateInvalid'
            return '/Downloads/umi-1.10.0-windows-x86_64-setup.exe'
          }
          if (command === 'review_due') return 0
          if (command === 'pending') return structuredClone(db.pending ?? [])
          if (command === 'workspace') return structuredClone(db)
          if (command === 'discover') {
            sessionStorage.setItem(
              'discoverCount',
              String(Number(sessionStorage.getItem('discoverCount')) + 1),
            )
            return [
              { name: 'Codex CLI', supported: true, path: '/test/codex' },
              { name: 'Claude Code', supported: true, path: '/test/claude' },
              { name: 'CodeBuddy CLI', supported: true, path: '/test/codebuddy' },
              { name: 'Antigravity CLI', supported: true, path: '/test/agy' },
              { name: 'Gemini CLI', supported: false, path: '/test/gemini' },
            ]
          }
          if (
            (command === 'respond' || command === 'respond_comment') &&
            sessionStorage.getItem('hold-run')
          ) {
            payload.progress.onmessage('thinking')
            await new Promise<void>((resolve, reject) => {
              const advance = (event: Event) => {
                const phase = (event as CustomEvent<string>).detail
                if (phase === 'done' || phase === 'fail') {
                  window.removeEventListener('advance-run', advance)
                  if (phase === 'fail') reject('未取得结果')
                  else resolve()
                } else payload.progress.onmessage(phase)
              }
              window.addEventListener('advance-run', advance)
            })
          }
          if (command === 'respond') {
            localStorage.setItem(
              'lastLocalFiles',
              String('localFiles' in payload && payload.localFiles),
            )
            sessionStorage.setItem(
              'last-worker',
              JSON.stringify(payload.workers?.[0]?.provider ?? null),
            )
            sessionStorage.setItem('last-source', JSON.stringify(payload.provider ?? null))
            sessionStorage.setItem('request-name', payload.nickname ?? '')
            db.pending = db.pending?.filter((r) => r.lane !== 0)
            db.messages.push({
              id: db.messages.length + 1,
              role: 'assistant',
              receipt: null,
              task: null,
              undone: false,
              created: now,
              body: '模拟的回复',
            })
            localStorage.setItem(key, JSON.stringify(db))
            return
          }
          if (command === 'respond_comment') {
            const worker = payload.workers[0],
              doc = worker ? db.docs.length + 1 : null
            if (doc)
              db.docs.unshift({
                id: doc,
                title: '整理结果',
                body: '访谈结论',
                task: payload.task,
                kind: '文档',
                created: now,
              })
            db.comments.push({
              id: db.comments.length + 1,
              role: 'assistant',
              task: payload.task,
              created: now,
              body: worker ? '已交回 ' + worker.name + ' 的整理结果' : '已处理评论',
              receipt: worker ? null : 45,
              run: {
                source: worker?.name || 'umi',
                outcome: doc ? '交回文档' : '补充说明',
                elapsed: 120,
                input: payload.comment,
                document: doc,
              },
            })
            localStorage.setItem(key, JSON.stringify(db))
            return
          }
          if (command === 'model_history') {
            recording = payload.enabled ?? recording
            if (payload.clear || !recording) cleared = true
            if (payload.enabled) cleared = false
            return {
              enabled: recording,
              rows:
                recording && !cleared
                  ? [
                      {
                        service: 'API',
                        model: 'fixture-model',
                        at: now,
                        elapsed: 120,
                        issue: 'timeout',
                        usage: { input: 0, output: null, usd: null },
                      },
                    ]
                  : [],
            }
          }
          if (command === 'probe')
            return {
              status: '测试服务可用',
              limits: [{ remaining: 73, minutes: 300, reset: 1893456000 }],
              version: '',
              models:
                payload.provider?.type === 'antigravity'
                  ? ['local-model', 'gemini-test-low', 'gemini-test-high']
                  : ['local-model'],
              efforts: { '': ['low', 'medium', 'high'], 'local-model': ['low', 'high'] },
            }
          if (command === 'save_key' || command === 'delete_key') {
            localStorage.setItem(command, payload.base)
            return
          }
          if (command === 'apply' && payload.action.kind === 'undo') {
            const id = payload.action.id
            const item = db.comments.find((c) => c.receipt === id)
            if (item) item.undone = true
            localStorage.setItem(key, JSON.stringify(db))
            return id
          }
          if (command !== 'apply') throw new Error('unexpected IPC')
          const update = await (
            window as unknown as {
              applyFixture: (
                state: Workspace,
                a: Action,
              ) => Promise<{ id: number | ImportSummary; db: Workspace }>
            }
          ).applyFixture(db, payload.action)
          db = update.db
          const id = update.id
          localStorage.setItem(key, JSON.stringify(db))
          return id
        }
        Object.assign(window, { __TAURI_INTERNALS__: { invoke, transformCallback: () => 1 } })
      }, empty())
      await page.goto('/')
      await use()
    },
    { auto: true },
  ],
})
export { expect }
