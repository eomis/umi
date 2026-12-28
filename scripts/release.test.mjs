import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync, readFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { gate } from './release-gate.mjs'
import { release } from './release.mjs'
import {
  assertNewer,
  compareInstaller,
  manifest,
  hashFile,
  packages,
  repo,
} from './release-core.mjs'
import { releaseVersion } from './release-version.mjs'

const version = '1.10.0',
  tag = 'v' + version,
  commit = 'a'.repeat(40),
  object = 'b'.repeat(40)
function installer() {
  const file = Buffer.alloc(501)
  file.write('MZ')
  file.writeUInt32LE(64, 60)
  file.write('PE', 64)
  file.writeUInt16LE(0x10b, 88)
  file.write('NSIS payload', 400)
  return file
}

// No process is spawned. A synthetic Mac, Desktop result and GitHub API share this state.
function mock(t, overrides = {}) {
  mkdirSync('.tools', { recursive: true })
  const root = mkdtempSync('.tools/release-')
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const state = { calls: [], logs: [], main: commit, head: commit, ci: 'success', ...overrides }
  const run = (tool, args) => {
    const [op, sub] = args
    const key = tool + ' ' + op
    state.calls.push(key)
    switch (key) {
      case 'git branch':
        return 'main'
      case 'git status':
        return state.dirty ? ' M file' : ''
      case 'git remote':
        return state.origin ?? 'git@github.com:eomis/umi.git'
      case 'git rev-parse':
        return sub === 'refs/tags/' + tag ? object : commit
      case 'git tag':
        if (sub === '--list') return state.annotation ? tag : ''
        assert(!state.annotation && args.includes(commit))
        state.annotation = args.at(-1)
        return ''
      case 'git cat-file':
        return 'tag'
      case 'git for-each-ref':
        return state.annotation
      case 'git ls-remote':
        return state.remote ? object + '\trefs/tags/' + tag : ''
      case 'git push':
        assert.deepEqual(args, [
          'push',
          '--no-follow-tags',
          'origin',
          `refs/tags/${tag}:refs/tags/${tag}`,
        ])
        state.remote = true
        return ''
      case 'uname -s':
        return 'Darwin'
      case 'node -p':
        return '24'
      case 'gh variable':
        return sub === 'get' ? 'TEAM000001' : '[]'
      case 'gh run':
        assert.equal(args[2], '42')
        writeFileSync(join(args.at(-1), 'umi-setup.exe'), installer())
        return ''
      case 'bash scripts/package-macos.sh':
        if (state.refuse) throw Error('Apple rejected build')
        for (const name of packages(version).slice(0, 2))
          writeFileSync(join(root, 'release', version, name), name)
        return ''
      case 'bash scripts/verify-macos.sh':
        if (state.invalid) throw Error('Missing ticket')
        return ''
      case 'gh release':
        if (sub === 'create') {
          assert(args.includes('--draft') && args.includes('--verify-tag'))
          state.draft = { draft: true, id: 555, tag_name: tag, assets: [] }
        } else {
          assert(sub === 'upload' && !args.includes('--clobber'))
          if (state.draft.assets.length === state.failAt) throw Error('Disconnected')
          const file = args.at(-1)
          state.draft.assets.push({
            name: basename(file),
            state: 'uploaded',
            digest: 'sha256:' + hashFile(file),
          })
        }
        return ''
      case 'gh api': {
        assert(sub.startsWith('repos/' + repo + '/'))
        const path = sub.slice(('repos/' + repo + '/').length).split('?')[0]
        switch (path) {
          case 'git/ref/heads/main':
            return JSON.stringify({ object: { sha: state.main } })
          case 'actions/workflows/release.yml':
            return '{"state":"active"}'
          case 'actions/workflows/desktop.yml/runs':
            return JSON.stringify({
              workflow_runs: [
                {
                  id: 42,
                  head_sha: state.head,
                  event: 'push',
                  head_branch: 'main',
                  head_repository: { full_name: repo },
                  status: 'completed',
                  conclusion: state.ci,
                },
              ],
            })
          case 'actions/runs/42/artifacts':
            return JSON.stringify({
              artifacts: [
                {
                  name: 'umi-Windows-X64',
                  expired: Boolean(state.expired),
                  workflow_run: { head_sha: commit },
                },
              ],
            })
          case 'git/ref/tags/' + tag:
            return JSON.stringify({ object: { sha: object } })
          case 'releases':
            return JSON.stringify([state.draft ? [state.draft] : []])
          case 'releases/555':
            return JSON.stringify(state.draft)
          case 'actions/workflows/release.yml/dispatches':
            assert(
              args.includes('ref=main') &&
                args.includes('inputs[draft]=555') &&
                args.includes('inputs[tag]=' + tag),
            )
            return '{"workflow_run_id":99}'
          case 'actions/runs/99':
            if (!state.failed) state.draft.draft = false
            return JSON.stringify({
              status: 'completed',
              conclusion: state.failed ? 'failure' : 'success',
            })
        }
      }
    }
    throw Error('Unexpected call: ' + key)
  }
  return {
    state,
    root,
    go: (options = {}) =>
      release(options, {
        root,
        run,
        version,
        pause: async () => {},
        log: (text) => state.logs.push(text),
      }),
  }
}

test('dry run is offline and read only', async (t) => {
  const { go, state } = mock(t)
  await go({ 'dry-run': true })
  assert(
    state.calls.every((key) =>
      ['git branch', 'git rev-parse', 'git remote', 'git status'].includes(key),
    ),
  )
})

test('preflight and signing failures stop before creating a tag', async (t) => {
  for (const fault of [
    { dirty: true },
    { origin: 'other' },
    { main: object },
    { head: object },
    { ci: 'failure' },
    { expired: true },
    { refuse: true },
    { invalid: true },
  ]) {
    const { go, state } = mock(t, fault)
    await assert.rejects(go())
    assert(!state.annotation && !state.draft && !state.remote)
  }
})

test('resume uploads missing files only and waits for the exact run', async (t) => {
  const { go, state } = mock(t, { failAt: 2 })
  await assert.rejects(go(), /Disconnected/)
  assert.equal(state.draft.assets.length, 2)
  assert.match(state.annotation, /macOS: notarized\nWindows: unsigned/)
  await assert.rejects(go(), /already exists/)
  state.failAt = undefined
  state.failed = true
  await assert.rejects(go({ resume: true }), /Release failed/)
  state.failed = false
  await go({ resume: true })
  await go({ resume: true })
  assert.equal(state.draft.draft, false)
  assert.equal(state.draft.assets.length, 4)
  assert.equal(state.calls.filter((c) => c === 'git push').length, 1)
  assert.equal(state.calls.filter((c) => c === 'bash scripts/package-macos.sh').length, 1)
})

test('changed files and draft digests are never overwritten', async (t) => {
  const { go, state, root } = mock(t, { failAt: 1 })
  await assert.rejects(go(), /Disconnected/)
  state.draft.assets[0].digest = 'sha256:' + object
  await assert.rejects(go({ resume: true }), /changed asset/)
  writeFileSync(join(root, 'release', version, packages(version)[0]), 'replaced')
  await assert.rejects(go({ resume: true }), /original packages/)
})

test('release versions, lockfiles, annotations and downgrades', () => {
  const current = releaseVersion()
  for (const file of ['src-tauri/Cargo.lock', 'package-lock.json', 'src-tauri/tauri.conf.json']) {
    assert.throws(() =>
      releaseVersion((name) => {
        const text = readFileSync(name, 'utf8')
        return name === file ? text.replaceAll(current, '0.0.0') : text
      }),
    )
  }
  assertNewer('1.10.0', [{ tag_name: 'v1.9.9' }])
  assert.throws(() => assertNewer('1.10.0', [{ tag_name: 'v1.11.0' }]))
  assert.throws(() => manifest(version, 'unknown', []))
  const hashes = Array(3).fill('a'.repeat(64))
  const { message, sums } = manifest(version, 'authenticode', hashes)
  assert.equal(
    message,
    `umi v1.10.0\n\nmacOS: notarized\nWindows: authenticode\n\n${sums.trimEnd()}`,
  )
})

test('Authenticode may only add the certificate table and modify its PE bookkeeping', () => {
  const raw = installer()
  const signed = Buffer.concat([raw, Buffer.alloc(35)])
  signed.writeUInt32LE(12345, 88 + 64)
  signed.writeUInt32LE(504, 88 + 96 + 32)
  signed.writeUInt32LE(32, 88 + 96 + 36)
  compareInstaller(raw, signed, true)
  assert.throws(() => compareInstaller(raw, signed, false))
  signed[409]++
  assert.throws(() => compareInstaller(raw, signed, true))
})

test('writers have no checkout or application execution, release is main-dispatch only', () => {
  const source = readFileSync('.github/workflows/release.yml', 'utf8')
  assert(!source.includes('push:') && source.includes("github.ref == 'refs/heads/main'"))
  for (const job of ['transfer', 'publish']) {
    const body = source.split('\n  ' + job + ':')[1].split(/\n {2}\w+:/)[0]
    assert(body.includes('contents: write'))
    assert.doesNotMatch(body, /checkout@|\*main|scripts\/|npm |unzip|ditto /)
  }
  assert.doesNotMatch(readFileSync('scripts/package-macos.sh', 'utf8'), /sign-only/)
})

test('gate pins the main source, version files, notarization, signatures and exact Desktop run', () => {
  const v = releaseVersion()
  const env = {
    TAG: 'v' + v,
    DRAFT: '555',
    APPLE_TEAM: 'TEAM000001',
    WINDOWS_CERT: '',
    GITHUB_SHA: commit,
    GITHUB_REPOSITORY: repo,
    GITHUB_REF: 'refs/heads/main',
  }
  const hashes = ['1', '2', '3'].map((c) => c.repeat(64))
  const annotation = {
    object: { type: 'commit', sha: commit },
    tag: env.TAG,
    message: manifest(v, 'unsigned', hashes).message,
  }
  const service = {
    releases: () => [],
    api: (path) => {
      if (path === 'git/ref/tags/' + env.TAG) return { object: { type: 'tag', sha: object } }
      if (path === 'git/tags/' + object) return annotation
      if (path === 'compare/' + commit + '...' + commit)
        return { merge_base_commit: { sha: commit } }
      if (path.startsWith('contents/')) {
        assert(path.endsWith('?ref=' + commit))
        return {
          type: 'file',
          encoding: 'base64',
          content: readFileSync(path.split('?')[0].slice(9), 'base64'),
        }
      }
      if (path.startsWith('actions/workflows/desktop.yml/runs?'))
        return {
          workflow_runs: [
            {
              id: 42,
              head_sha: commit,
              event: 'push',
              head_branch: 'main',
              head_repository: { full_name: repo },
              status: 'completed',
              conclusion: 'success',
            },
          ],
        }
      if (path.startsWith('actions/runs/42/artifacts?'))
        return {
          artifacts: [
            {
              name: 'umi-Windows-X64',
              expired: false,
              workflow_run: { head_sha: commit },
            },
          ],
        }
      throw Error('Unexpected API call ' + path)
    },
  }
  const verified = gate(env, service)
  assert.equal(verified.arm, hashes[0])
  assert.equal(verified.exe, hashes[2])
  assert.equal(verified.id, '42')
  assert.equal(verified.object, object)
  for (const changed of [
    { GITHUB_REF: 'refs/tags/' + env.TAG },
    { WINDOWS_CERT: 'a'.repeat(64) },
    { APPLE_TEAM: '' },
    { TAG: 'v1.0.0/invalid' },
    { DRAFT: '1\nextra=2' },
  ]) {
    assert.throws(() => gate({ ...env, ...changed }, service))
  }
  annotation.message = annotation.message.replace('notarized', 'sign-only')
  assert.throws(() => gate(env, service))
})
