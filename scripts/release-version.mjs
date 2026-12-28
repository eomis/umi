import { readFileSync } from 'node:fs'
import { strict as assert } from 'node:assert'
import { pathToFileURL } from 'node:url'

export function releaseVersion(read = (file) => readFileSync(file, 'utf8')) {
  const json = (file) => JSON.parse(read(file))
  const { version } = json('package.json')
  assert.match(version, /^(0|[1-9]\d{0,4})\.(0|[1-9]\d{0,4})\.(0|[1-9]\d{0,4})$/)
  assert(version.split('.').every((n) => Number(n) <= 65535))
  const lock = json('package-lock.json')
  assert.equal(lock.version, version)
  assert.equal(lock.packages[''].version, version)
  assert.equal(json('src-tauri/tauri.conf.json').version, version)
  assert.equal(json('src-tauri/tauri.windows.conf.json').bundle.windows.allowDowngrades, false)
  assert.equal(read('src-tauri/Cargo.toml').match(/^version = "([^"]+)"/m)?.[1], version)
  assert.equal(
    read('src-tauri/Cargo.lock').match(/^name = "umi-desktop"\nversion = "([^"]+)"/m)?.[1],
    version,
  )
  return version
}
if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const version = releaseVersion()
  if (process.argv[2]) assert.equal(process.argv[2], 'v' + version)
  console.log(version)
}
