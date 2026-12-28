import { readFileSync } from 'node:fs'
import { strict as assert } from 'node:assert'

const json = (file) => JSON.parse(readFileSync(file, 'utf8'))
const { version } = json('package.json')
assert.match(version, /^\d+\.\d+\.\d+$/)
assert.equal(json('package-lock.json').packages[''].version, version)
assert.equal(json('src-tauri/tauri.conf.json').version, version)
const cargo = readFileSync('src-tauri/Cargo.toml', 'utf8')
assert.equal(cargo.match(/^version = "([^"]+)"/m)?.[1], version)
if (process.argv[2]) assert.equal(process.argv[2], 'v' + version)
console.log(version)
