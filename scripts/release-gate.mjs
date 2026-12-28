// Read-only job. This script always comes from the main dispatch SHA.
// A release tag supplies data only. Never check out or execute its source.
import assert from 'node:assert/strict'
import { pathToFileURL } from 'node:url'
import { appendFileSync } from 'node:fs'
import { assertNewer, desktop, execute, github, manifest, repo, sha } from './release-core.mjs'
import { releaseVersion } from './release-version.mjs'

export function gate(env, { api, releases }) {
  const { TAG: tag, DRAFT: draft, APPLE_TEAM: team, WINDOWS_CERT: cert } = env
  assert.equal(env.GITHUB_REPOSITORY, repo)
  assert.equal(env.GITHUB_REF, 'refs/heads/main')
  assert.match(tag, /^v\d+\.\d+\.\d+$/)
  assert.match(draft, /^[1-9]\d{0,17}$/)
  assert.match(team, /^[A-Z0-9]{10}$/)
  if (cert) assert.match(cert, /^[0-9a-f]{64}$/i)
  const ref = api('git/ref/tags/' + tag).object
  assert.equal(ref.type, 'tag')
  assert.match(ref.sha, /^[a-f0-9]{40}$/)
  const annotation = api('git/tags/' + ref.sha)
  assert.equal(annotation.tag, tag)
  assert.equal(annotation.object.type, 'commit')
  const commit = annotation.object.sha
  assert.match(commit, /^[a-f0-9]{40}$/)
  assert.equal(api(`compare/${commit}...${env.GITHUB_SHA}`).merge_base_commit.sha, commit)
  const version = releaseVersion((file) => {
    const entry = api(`contents/${file}?ref=${commit}`)
    assert.equal(entry.type, 'file')
    assert.equal(entry.encoding, 'base64')
    return Buffer.from(entry.content, 'base64').toString()
  })
  assert.equal(tag, 'v' + version)
  assertNewer(version, releases())
  const id = desktop(api, commit)
  const windows = cert ? 'authenticode' : 'unsigned'
  const hashes = annotation.message
    .trimEnd()
    .split('\n')
    .slice(5)
    .map((line) => line.slice(0, 64))
  const { sums, message } = manifest(version, windows, hashes)
  assert.equal(annotation.message.trimEnd(), message)
  return {
    tag,
    object: ref.sha,
    draft,
    id,
    windows,
    arm: hashes[0],
    intel: hashes[1],
    exe: hashes[2],
    sums: sha(sums),
  }
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  for (const [key, value] of Object.entries(gate(process.env, github(execute)))) {
    assert.match(value, /^[a-z0-9.]+$/)
    appendFileSync(process.env.GITHUB_OUTPUT, `${key}=${value}\n`)
  }
}
