import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { readFileSync, lstatSync } from 'node:fs'

export const repo = 'eomis/umi'
export function execute(tool, args, options = {}) {
  const result = spawnSync(tool, args, {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
    maxBuffer: 16 * 1024 * 1024,
    env: { ...process.env, GH_HOST: 'github.com', GH_REPO: repo, GH_PROMPT_DISABLED: '1' },
    ...options,
  })
  assert(result.status === 0, `${tool} ${args[0]} failed. Check permissions and tool versions.`)
  return result.stdout?.trimEnd() ?? ''
}
export function github(run) {
  const gh = (...args) => run('gh', args)
  const api = (path, ...args) => JSON.parse(gh('api', `repos/${repo}/${path}`, ...args))
  const releases = () => api('releases?per_page=100', '--paginate', '--slurp').flat()
  return { gh, api, releases }
}
export const sha = (bytes) => createHash('sha256').update(bytes).digest('hex')
export function hashFile(file) {
  const s = lstatSync(file)
  assert(s.isFile() && s.size > 0 && s.size <= 512 * 1024 * 1024, 'Missing or unsafe package')
  return sha(readFileSync(file))
}

export function packages(v) {
  return [
    `umi-${v}-macos-arm64.zip`,
    `umi-${v}-macos-x86_64.zip`,
    `umi-${v}-windows-x86_64-setup.exe`,
  ]
}
export function manifest(v, windows, hashes) {
  assert(['unsigned', 'authenticode'].includes(windows))
  assert.equal(hashes.length, 3)
  const sums = packages(v)
    .map((name, i) => {
      assert.match(hashes[i], /^[a-f0-9]{64}$/)
      return `${hashes[i]}  ${name}\n`
    })
    .join('')
  return {
    sums,
    message: `umi v${v}\n\nmacOS: notarized\nWindows: ${windows}\n\n${sums}`.trimEnd(),
  }
}

export function assertNewer(v, releases) {
  for (const r of releases) {
    if (r.draft || r.prerelease || !/^v\d+\.\d+\.\d+$/.test(r.tag_name)) continue
    const rank = (s) => s.split('.').reduce((n, part) => n * 65536 + Number(part), 0)
    assert(
      rank(v) > rank(r.tag_name.slice(1)),
      'Refusing to republish or downgrade a stable release',
    )
  }
}

export function desktop(api, commit) {
  assert.match(commit, /^[a-f0-9]{40}$/)
  const [run] = api(
    `actions/workflows/desktop.yml/runs?branch=main&event=push&head_sha=${commit}&per_page=1`,
  ).workflow_runs
  assert(
    run &&
      run.head_sha === commit &&
      run.event === 'push' &&
      run.head_branch === 'main' &&
      run.head_repository?.full_name === repo &&
      run.status === 'completed' &&
      run.conclusion === 'success' &&
      Number.isSafeInteger(run.id),
    'Wait for the Desktop push on main to pass for this exact commit',
  )
  const files = api(`actions/runs/${run.id}/artifacts?name=umi-Windows-X64`).artifacts
  assert(
    files.length === 1 &&
      files[0].name === 'umi-Windows-X64' &&
      !files[0].expired &&
      files[0].workflow_run?.head_sha === commit,
    'Missing or expired Desktop installer',
  )
  return String(run.id)
}

// Compare the entire installer including the NSIS payload. Signing may change only the PE
// checksum, security directory and trailing zero padding + WIN_CERTIFICATE table.
export function compareInstaller(source, candidate, signed) {
  assert.equal(source.subarray(0, 2).toString(), 'MZ')
  const pe = source.readUInt32LE(60)
  assert(pe >= 64 && source.readUInt32LE(pe) === 0x4550)
  if (!signed) {
    assert(candidate.equals(source), 'Unsigned installer differs from Desktop')
    return
  }
  const optional = pe + 24
  const magic = source.readUInt16LE(optional)
  assert([0x10b, 0x20b].includes(magic))
  const directory = optional + (magic === 0x10b ? 96 : 112) + 32
  assert.equal(source.readBigUInt64LE(directory), 0n)
  const offset = candidate.readUInt32LE(directory)
  const length = candidate.readUInt32LE(directory + 4)
  assert(
    offset === Math.ceil(source.length / 8) * 8 &&
      length > 8 &&
      offset + length === candidate.length,
  )
  assert(candidate.subarray(source.length, offset).every((x) => x === 0))
  const bytes = Buffer.from(candidate.subarray(0, source.length))
  source.copy(bytes, optional + 64, optional + 64, optional + 68)
  source.copy(bytes, directory, directory, directory + 8)
  assert(bytes.equals(source), 'Signed installer payload differs from Desktop')
}
