import { readFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { scenarios } from '../tests/eval/scenarios.mjs'
import { evaluate } from '../tests/eval/local.mjs'

const [mode = 'offline', file] = process.argv.slice(2)
const print = (value) => console.log(JSON.stringify(value))
const blank = {
  action: 'none',
  task: 0,
  status: '',
  next: '',
  day: '',
  time: '',
  kind: '',
  agent: '',
  steps: [],
  complete: '',
  parent: 0,
  space: 0,
  title: '',
  description: '',
  reply: '',
  report: '',
  memory: '',
  memoryBasis: '',
  memoryCategory: '',
  memoryTarget: 0,
}
function score({ expected, context }, decision) {
  if (!decision || typeof decision !== 'object' || Array.isArray(decision))
    return ['missing or invalid decision']
  const errors = []
  for (const [key, value] of Object.entries(blank)) {
    const actual = decision[key]
    if (
      Array.isArray(value)
        ? !Array.isArray(actual) || actual.some((x) => typeof x !== 'string')
        : typeof actual !== typeof value
    )
      errors.push(key)
  }
  for (const key of Object.keys(decision)) if (!Object.hasOwn(blank, key)) errors.push(key)
  for (const [key, value] of Object.entries(expected)) {
    const actual = decision[key]
    if (key === 'action') {
      if (!value.split('|').includes(actual)) errors.push(key)
    } else if (key === 'contains') {
      if (
        ![decision.title, decision.description].some(
          (s) => typeof s === 'string' && s.toLowerCase().includes(value.toLowerCase()),
        )
      )
        errors.push(key)
    } else if (['description', 'next', 'reply', 'report'].includes(key)) {
      if (typeof actual !== 'string' || !actual.includes(value)) errors.push(key)
    } else if (key === 'steps') {
      if (
        !Array.isArray(actual) ||
        actual.length !== value.length ||
        !value.every((word) => actual.some((s) => typeof s === 'string' && s.includes(word)))
      )
        errors.push(key)
    } else if (actual !== value) errors.push(key)
  }
  for (const key of [
    'memory',
    'memoryBasis',
    'memoryCategory',
    'memoryTarget',
    'agent',
    'day',
    'time',
    'kind',
    'parent',
    'space',
    'complete',
    'status',
    'next',
    'steps',
  ]) {
    if (!(key in expected) && JSON.stringify(decision[key]) !== JSON.stringify(blank[key]))
      errors.push(key)
  }
  if (
    ['none', 'overview', 'clarify', 'inspect'].includes(decision.action) &&
    decision.description !== ''
  )
    errors.push('description')
  if (
    (decision.action === 'create' || (decision.action === 'delegate' && !decision.task)) &&
    !decision.title?.trim?.()
  )
    errors.push('title')
  if (context.mode === 'worker' && !decision.title?.trim?.()) errors.push('title')
  return [...new Set(errors)]
}
function replay(rows) {
  const decisions = new Map()
  const ids = new Set(scenarios.map((s) => s.id))
  for (const row of rows) {
    if (!ids.has(row?.id) || decisions.has(row.id)) throw Error('Unknown or duplicate case ID')
    decisions.set(row.id, row.decision)
  }
  return scenarios.map((s) => {
    const errors = score(s, decisions.get(s.id))
    return { id: s.id, group: s.group, pass: !errors.length, errors }
  })
}
function report(path, results) {
  const groups = {}
  for (const { group, pass } of results) {
    const counts = (groups[group] ??= { passed: 0, total: 0 })
    counts.total++
    if (pass) counts.passed++
  }
  const failures = results.filter((r) => !r.pass)
  print({ path, total: results.length, passed: results.length - failures.length, groups, failures })
  if (failures.length) process.exitCode = 1
}
switch (mode) {
  case 'bench':
    print(await evaluate(true))
    break
  case 'export': {
    const rust = readFileSync('src-tauri/src/harness.rs', 'utf8')
    const prompts = Object.fromEntries(
      Array.from(
        rust.matchAll(/const (INSTRUCTION|MEMORY|RESPONSE): &str = r#"([\s\S]*?)"#;/g),
        (m) => [m[1], m[2]],
      ),
    )
    assert.ok(prompts.INSTRUCTION && prompts.RESPONSE && prompts.MEMORY)
    for (const { id, context } of scenarios) {
      const system = [
        prompts.INSTRUCTION,
        context.learning ? prompts.MEMORY : '记忆字段全部留空或0。',
        prompts.RESPONSE,
      ].join('\n')
      print({ id, system, input: JSON.stringify(context), template: blank })
    }
    break
  }
  case 'score': {
    const rows = readFileSync(file, 'utf8')
      .trim()
      .split(/\r?\n/)
      .map((line) => JSON.parse(line))
    report('imported decisions', replay(rows))
    break
  }
  case 'offline': {
    assert.equal(new Set(scenarios.map((s) => s.context.input)).size, scenarios.length)
    const rows = scenarios.map(({ id, expected }) => {
      const { contains, ...fields } = expected
      return {
        id,
        decision: {
          ...blank,
          title: contains ?? '示例',
          ...fields,
          action: expected.action.split('|')[0],
        },
      }
    })
    assert.ok(replay(rows).every((r) => r.pass))
    assert.ok(replay([]).every((r) => !r.pass))
    assert.throws(() => replay([rows[0], rows[0]]))
    for (const [i, s] of scenarios.entries()) {
      for (const key of ['action', 'task', 'memory', 'agent', ...Object.keys(s.expected)]) {
        const bad = {
          ...rows[i].decision,
          [key === 'contains' ? 'title' : key]:
            typeof rows[i].decision[key] === 'number' ? 999 : 'INVALID',
        }
        assert.ok(score(s, bad).length, s.id + ' ' + key)
      }
    }
    print({ path: 'synthetic scorer self-test', cases: rows.length, modelCalls: 0 })
    report('production functions', await evaluate(false))
    break
  }
  default:
    throw Error('Expected offline, bench, export or score FILE')
}
