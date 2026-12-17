// Rehearse the entire draft, then score only checks run in this invocation.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, realpathSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { conformance } from './conformance.mjs'
import { check } from './model.mjs'
import { shadow } from './shadow.mjs'
import { simulate } from './topologies.mjs'

const here = import.meta.dirname
const root = resolve(here, '../..')
const cli = join(root, 'target/debug/seikika')
const output = resolve(process.argv[2])
const seed = Number(process.argv[3] ?? 708)
const { SEIKIKA_TRIAL_INPUTS: inputs, SEIKIKA_TRIAL_SHA256: pin } = process.env
const env = { ...process.env }
delete env.SEIKIKA_INTERNAL_SELF_SHA256
delete env.SEIKIKA_INTERNAL_SELF_PLAN

function run(name, args) {
  return execFileSync(name, args, { cwd: here, env, encoding: 'utf8', timeout: 120000 })
}

function score(summary) {
  const { matrix, minors } = summary.interop
  const { backupRestored, oldReaderRecovered } = summary.recovery
  const data = {
    name: 'draft', measured: summary.shadow.length === 5, scenarios: summary.scenarios.length,
    sequences: summary.model.sequences, combinations: matrix.length, versions: minors.length,
    recovered: backupRestored && oldReaderRecovered,
    // Local processes, CI and simulated tenants do not count as independent operators.
    operators: 0,
  }
  const portal = join(output, 'portal')
  mkdirSync(portal)
  mkdirSync(join(portal, 'fixtures'))
  copyFileSync(join(here, 'portal/seikika.yaml'), join(portal, 'seikika.yaml'))
  const record = { type: 'record', kind: 'result', externalId: 'trial:draft', data }
  writeFileSync(join(portal, 'fixtures/trial.ndjson'), JSON.stringify(record) + '\n')
  run(cli, ['validate', portal])
  const report = JSON.parse(run(cli, ['report', portal, '--fixtures', '-o', 'json']))
  const result = report.results['evidence-readiness']['trial:draft']
  assert.equal(result.level, data.measured ? 'gold' : 'none')
  assert.deepEqual(Object.keys(result.failing).sort(), data.measured
    ? ['independent-operations'] : ['existing-measurements', 'independent-operations'])
  return report
}

assert(Number.isInteger(seed) && seed >= 0 && seed < 2 ** 32)
const parent = realpathSync(dirname(output))
assert(parent !== root && !parent.startsWith(root + '/'), 'write the report outside this checkout')
mkdirSync(output, { mode: 0o700 })
const start = performance.now()
run('bats', ['implementations/produce.bats'])
run('cargo', ['test', '--locked', '--quiet', '--manifest-path', 'implementations/rust/Cargo.toml',
  '--target-dir', join(root, 'target/evidence-trial')])
const tests = readdirSync(here).filter(name => name.endsWith('.test.mjs'))
execFileSync(process.execPath, ['--test', ...tests], { cwd: here, env, stdio: 'inherit', timeout: 120000 })
const scenarios = await simulate(seed)
const interop = conformance()
const recovery = JSON.parse(run(process.execPath, ['deployment.mjs']))
const model = check({ seed })
const revision = run('git', ['rev-parse', 'HEAD']).trim()
const dirty = Boolean(run('git', ['status', '--porcelain', '--untracked-files=all']).trim())
if (inputs || pin) assert(!dirty, 'measured trials require a clean checkout')
const summary = {
  revision, dirty,
  seed, scenarios, interop, recovery, model,
  shadow: inputs !== undefined || pin !== undefined ? shadow(inputs, pin, revision) : [],
  elapsedMs: Math.round(performance.now() - start),
}
summary.report = score(summary)
writeFileSync(join(output, 'results.json'), JSON.stringify(summary, null, 2) + '\n')
const template = readFileSync(join(here, 'dashboard.html'), 'utf8')
const payload = JSON.stringify(summary).replaceAll('<', '\\u003c')
writeFileSync(join(output, 'index.html'), template.replace('/*TRIAL_DATA*/null', () => payload))
console.log('Trial report', join(output, 'index.html'))
console.log(JSON.stringify(summary.report.results))
