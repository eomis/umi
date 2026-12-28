import assert from 'node:assert/strict'
import {
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'
import { setTimeout as wait } from 'node:timers/promises'
import {
  assertNewer,
  compareInstaller,
  desktop,
  execute,
  github,
  hashFile,
  manifest,
  packages,
  repo,
  sha,
} from './release-core.mjs'
import { releaseVersion } from './release-version.mjs'

function cleanMain(git, commit) {
  assert.equal(git('branch', '--show-current'), 'main', 'Switch to main')
  assert(
    !git('status', '--porcelain', '--untracked-files=all'),
    'Commit or set aside local changes first',
  )
  assert.equal(git('rev-parse', 'HEAD'), commit, 'Checkout changed')
  const allowed = [
    'https://github.com/eomis/umi',
    'git@github.com:eomis/umi',
    'ssh://git@github.com/eomis/umi',
  ]
  for (const flags of [[], ['--push']]) {
    const url = git('remote', 'get-url', ...flags, '--all', 'origin')
    assert(
      allowed.includes(url.replace(/\.git$/, '')),
      'Use a single eomis/umi origin on github.com',
    )
  }
}

function checkAssets(release, files, partial = false) {
  assert(!release.prerelease && release.draft !== undefined)
  const missing = new Map(files)
  for (const asset of release.assets) {
    assert(
      asset.state === 'uploaded' &&
        missing.has(asset.name) &&
        asset.digest === `sha256:${missing.get(asset.name)}`,
      'Unexpected or changed asset. Inspect the draft, never overwrite mismatched packages.',
    )
    missing.delete(asset.name)
  }
  assert(partial || !missing.size, 'Incomplete release')
  return [...missing.keys()]
}

export async function release(
  options,
  { run = execute, root = '.', version = releaseVersion(), pause = wait, log = console.log } = {},
) {
  const git = (...args) => run('git', args)
  const { gh, api, releases } = github(run)
  const commit = git('rev-parse', 'HEAD')
  const tag = 'v' + version
  const names = packages(version)
  const out = join(root, 'release', version)
  const signed = options['windows-signed']
  log(`umi ${tag} · ${commit} · ${repo}`)
  if (options['dry-run']) {
    log('Offline preview. No network, Keychain, build, tag or release changes.')
    try {
      cleanMain(git, commit)
    } catch (error) {
      log('Preflight would stop: ' + error.message)
    }
    log(
      `Confirm main + Desktop → sign, notarize and verify both Macs → compare Windows (${signed ? 'Authenticode' : 'unsigned'}) → annotated tag → draft + ${[...names, 'SHA256SUMS.txt'].join(', ')} → dispatch Release on main → wait for publication`,
    )
    return
  }

  cleanMain(git, commit)
  assert.equal(run('uname', ['-s']), 'Darwin', 'Use the signing Mac')
  assert.equal(run('node', ['-p', 'process.versions.node.split(".")[0]']), '24', 'Use Node.js 24')
  const ref = `refs/tags/${tag}`
  const local = git('tag', '--list', tag)
  const remote = git('ls-remote', '--refs', 'origin', ref)
  const existing = releases()
  const match = existing.filter((r) => r.tag_name === tag)
  assert(match.length <= 1, 'Duplicate releases for this tag')
  let draft = match[0]
  if (local || remote || draft) {
    assert(options.resume, 'Tag or release already exists. Inspect it before using --resume.')
    assert(
      local === tag &&
        git('cat-file', '-t', ref) === 'tag' &&
        git('rev-parse', ref + '^{}') === commit,
      'Need the original annotated tag for HEAD locally. Fetch it without force.',
    )
    if (remote) assert.equal(remote, git('rev-parse', ref) + '\t' + ref, 'Remote tag differs')
    if (draft) assert(remote, 'Release without original remote tag')
  }
  const ensureMain = () => {
    if (api('git/ref/heads/main').object.sha === commit) return
    assert(
      local && options.resume && api(`compare/${commit}...main`).merge_base_commit.sha === commit,
      'Release from the current GitHub main commit',
    )
  }
  ensureMain()
  if (!draft || draft.draft) assertNewer(version, existing)
  const readHashes = () => names.map((name) => hashFile(join(out, name)))
  const annotation = () => git('for-each-ref', '--format=%(contents)', ref)
  const windows = local
    ? annotation()
        .split('\n')[3]
        ?.replace(/^Windows: /, '')
    : signed
      ? 'authenticode'
      : 'unsigned'
  const expected = () => {
    const hashes = readHashes()
    const { sums, message } = manifest(version, windows, hashes)
    const files = new Map(names.map((n, i) => [n, hashes[i]]))
    files.set('SHA256SUMS.txt', sha(sums))
    return { sums, message, files }
  }
  if (local) {
    const { message, files } = expected()
    assert.equal(annotation(), message, 'Restore the exact original packages to resume')
    if (draft && !draft.draft) {
      checkAssets(draft, files)
      log('Already published: ' + tag)
      return
    }
  }

  const team = gh('variable', 'get', 'UMI_APPLE_TEAM_ID')
  assert.match(team, /^[A-Z0-9]{10}$/, 'Set the public UMI_APPLE_TEAM_ID repository variable')
  const pinned = JSON.parse(gh('variable', 'list', '--limit', '1000', '--json', 'name')).some(
    (v) => v.name === 'UMI_WINDOWS_CERT_SHA256',
  )
  assert.equal(windows === 'authenticode', pinned, 'Windows signing policy and package disagree')
  if (pinned) assert.match(gh('variable', 'get', 'UMI_WINDOWS_CERT_SHA256'), /^[0-9a-f]{64}$/i)
  assert.equal(api('actions/workflows/release.yml').state, 'active', 'Enable Release on main')
  const id = desktop(api, commit)
  log(`Desktop run ${id} passed. Windows: ${windows}.`)
  for (const dir of [join(root, 'release'), out]) {
    if (!existsSync(dir)) mkdirSync(dir)
    assert(lstatSync(dir).isDirectory(), 'Use a real output directory')
  }
  if (!local) {
    for (const name of [...names.slice(0, 2), 'SHA256SUMS.txt']) {
      assert(!existsSync(join(out, name)), 'Set aside prior output before starting a fresh build')
    }
  }
  const stage = mkdtempSync(join(out, '.ci-'))
  try {
    gh('run', 'download', id, '--name', 'umi-Windows-X64', '--dir', stage)
    const installer = join(stage, 'umi-setup.exe')
    const path = join(out, names[2])
    const candidate = local ? path : (signed ?? installer)
    hashFile(installer)
    hashFile(candidate)
    const bytes = readFileSync(candidate)
    compareInstaller(readFileSync(installer), bytes, windows === 'authenticode')
    if (!local) {
      if (existsSync(path))
        assert.equal(hashFile(path), sha(bytes), 'Inspect prior Windows package first')
      else writeFileSync(path, bytes, { flag: 'wx' })
    }
  } finally {
    rmSync(stage, { recursive: true, force: true })
  }
  if (!local) {
    const env = Object.fromEntries(
      Object.entries(process.env).filter(([key]) =>
        [
          'HOME',
          'PATH',
          'TMPDIR',
          'USER',
          'LANG',
          'CARGO_HOME',
          'RUSTUP_HOME',
          'UMI_NOTARY_PROFILE',
          'UMI_SIGN_IDENTITY',
        ].includes(key),
      ),
    )
    run('bash', ['scripts/package-macos.sh', commit], { stdio: 'inherit', env })
  }
  run('bash', ['scripts/verify-macos.sh', version, out, team], { stdio: 'inherit' })
  const { sums, message, files } = expected()
  const sumsFile = join(out, 'SHA256SUMS.txt')
  if (existsSync(sumsFile))
    assert.equal(hashFile(sumsFile), sha(sums), 'Inspect prior checksums first')
  else writeFileSync(sumsFile, sums, { flag: 'wx' })
  cleanMain(git, commit)
  ensureMain()
  assert.equal(desktop(api, commit), id, 'Desktop run changed')
  assertNewer(version, releases())
  if (!local) git('tag', '--no-sign', '-a', tag, commit, '-m', message)
  assert.equal(annotation(), message, 'Annotated tag differs')
  if (!remote) git('push', '--no-follow-tags', 'origin', ref + ':' + ref)
  const tagSha = git('rev-parse', ref)
  assert.equal(api('git/ref/tags/' + tag).object.sha, tagSha, 'Tag did not reach GitHub')
  if (!draft) {
    gh(
      'release',
      'create',
      tag,
      '--verify-tag',
      '--draft',
      '--title',
      'umi ' + tag,
      '--notes',
      'Awaiting package verification.',
    )
    draft = releases().find((r) => r.tag_name === tag)
  }
  assert(draft?.draft && Number.isSafeInteger(draft.id), 'Expected a GitHub draft')
  for (const name of checkAssets(draft, files, true)) {
    const file = join(out, name)
    assert.equal(hashFile(file), files.get(name))
    gh('release', 'upload', tag, file)
  }
  const inspect = () => {
    const release = api('releases/' + draft.id)
    assert.equal(release.tag_name, tag)
    checkAssets(release, files)
    return release
  }
  assert(inspect().draft)
  const { workflow_run_id: runId } = api(
    'actions/workflows/release.yml/dispatches',
    '-H',
    'X-GitHub-Api-Version: 2026-03-10',
    '-f',
    'ref=main',
    '-f',
    'inputs[tag]=' + tag,
    '-f',
    'inputs[draft]=' + draft.id,
  )
  assert(Number.isSafeInteger(runId), 'Upgrade gh and confirm the Release dispatch in Actions')
  log(`Verifying release at https://github.com/${repo}/actions/runs/${runId}`)
  for (let i = 0; i < 180; i++) {
    await pause(10000)
    const status = api('actions/runs/' + runId)
    if (status.status !== 'completed') continue
    assert.equal(status.conclusion, 'success', 'Release failed. Inspect the workflow logs.')
    assert.equal(inspect().draft, false, 'Draft was not published')
    assert.equal(api('git/ref/tags/' + tag).object.sha, tagSha)
    log(`Published https://github.com/${repo}/releases/tag/${tag}`)
    return
  }
  throw Error('Timed out. Check the linked run before resuming.')
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const { values } = parseArgs({
      options: {
        'dry-run': { type: 'boolean' },
        resume: { type: 'boolean' },
        'windows-signed': { type: 'string' },
      },
    })
    await release(values)
  } catch (error) {
    console.error(error.message)
    console.error(
      'Keep release/<version>/ and the tag. After inspection use npm run release -- --resume.',
    )
    process.exitCode = 1
  }
}
