// Rehearse the entire draft, then score only checks run in this invocation.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, realpathSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { measure as measureReports } from './economics.mjs'
import { conformance } from './conformance.mjs'
import { compareDesigns } from './alternatives/compare.mjs'
import { measured } from './alternatives/corpus.mjs'
import { qualify } from './alternatives/qualifications.mjs'
import { conformance as typedExchange } from './candidate/conformance.mjs'
import { measure, provenance } from './candidate/measurement.mjs'
import { exerciseRetention } from './candidate/retention.mjs'
import { replay } from './candidate/shadow.mjs'
import { verifySites } from './sites/verify.mjs'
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
  const portal = join(output, 'portal')
  mkdirSync(portal)
  mkdirSync(join(portal, 'fixtures'))
  copyFileSync(join(here, 'portal/seikika.yaml'), join(portal, 'seikika.yaml'))
  const records = summary.qualifications.map(data => ({
    type: 'record', kind: 'result', externalId: 'trial:' + data.name, data,
  }))
  writeFileSync(join(portal, 'fixtures/trial.ndjson'), records.map(r => JSON.stringify(r)).join('\n') + '\n')
  run(cli, ['validate', portal])
  const report = JSON.parse(run(cli, ['report', portal, '--fixtures', '-o', 'json']))
  const scores = report.scores['evidence-readiness']
  assert.equal(Object.keys(scores).length, 24)
  for (const { externalId, data } of records) {
    assert.equal(scores[externalId].rules['lab-check'], data.exercised ? 'pass' : 'fail', externalId)
  }
  // Preserve the CI regression gate independently of the generated fixtures.
  // Deliberate improvements require reviewing the evidence and this inventory.
  const expected = [
    'observation-semantics', 'observation-interoperability', 'observation-evolution', 'native-semantics', 'native-operations',
    'signature-security', 'delivery-semantics', 'delivery-interoperability', 'delivery-operations',
    'delivery-evolution', 'delivery-security',
  ]
  if (inputs !== undefined) expected.push('observation-operations')
  const exercised = Object.keys(scores).filter(id => scores[id].rules['lab-check'] === 'pass')
  assert.deepEqual(exercised.sort(), expected.map(name => 'trial:' + name).sort())
  return report
}

// Keep private inputs and assertion diagnostics out of CI artifacts and logs.
function compareInputs(revision) {
  const { SEIKIKA_TRIAL_EXPORT: dest, SEIKIKA_TRIAL_NATIVE: nativePin } = process.env
  if (inputs === undefined && pin === undefined) {
    assert(dest === undefined && nativePin === undefined)
    const { pairs, rejections } = typedExchange()
    const candidate = { pairs, rejections, captured: 0, retention: exerciseRetention() }
    return { shadow: [], candidate, ...compareDesigns() }
  }
  const extra = []
  let capture
  try {
    const results = shadow(inputs, pin, revision, (name, raw) => {
      extra.push(measured(name, raw))
      if (name === 'rust-coverage') capture = measure(inputs, JSON.parse(raw), nativePin)
    })
    const { values, retention } = capture
    const { pairs, packets, rejections } = typedExchange(values)
    replay(values, revision, Math.floor(Date.now() / 1000), nativePin ?? provenance(values))
    if (dest !== undefined) {
      assert(nativePin && realpathSync(dirname(dest)) === realpathSync(dirname(inputs)))
      writeFileSync(dest, JSON.stringify(packets) + '\n', { flag: 'wx', mode: 0o600 })
    }
    const candidate = { pairs, rejections, captured: values.length, retention }
    return { shadow: results, candidate, ...compareDesigns(extra) }
  } catch {
    throw new Error('Private receipt or comparison failed. Inspect the pinned inputs in the capture job.')
  }
}

assert(Number.isInteger(seed) && seed >= 0 && seed < 2 ** 32)
const parent = realpathSync(dirname(output))
assert(parent !== root && !parent.startsWith(root + '/'), 'write the report outside this checkout')
mkdirSync(output, { mode: 0o700 })
const start = performance.now()
run('bats', ['implementations/produce.bats'])
run('cargo', ['test', '--locked', '--quiet', '--manifest-path', 'implementations/rust/Cargo.toml',
  '--target-dir', join(root, 'target/evidence-trial')])
run('python3', ['-B', 'candidate/handoff_test.py'])
// Collect this integration test's measurements here so the lab never repeats the workload.
const reports = measureReports()
assert.deepEqual(reports.runs.map(row => row.lintStarts), [10, 1, 0])
assert.ok(reports.packetBytes > 0)
const tests = ['', 'candidate'].flatMap(folder => readdirSync(join(here, folder))
  .filter(name => name.endsWith('.test.mjs')).map(name => join(folder, name)))
  .filter(name => name !== 'economics.test.mjs')
execFileSync(process.execPath, ['--test', ...tests], { cwd: here, env, stdio: 'inherit', timeout: 120000 })
const scenarios = await simulate(seed)
const interop = conformance()
const recovery = JSON.parse(run(process.execPath, ['deployment.mjs']))
const model = check({ seed })
const revision = run('git', ['rev-parse', 'HEAD']).trim()
const dirty = Boolean(run('git', ['status', '--porcelain', '--untracked-files=all']).trim())
if (inputs !== undefined || pin !== undefined) assert(!dirty, 'measured trials require a clean checkout')
const { samples, ...comparison } = compareInputs(revision)
const sites = await verifySites(samples)
const summary = {
  revision, dirty,
  seed, scenarios, interop, recovery, model, reports,
  sites, ...comparison,
  elapsedMs: Math.round(performance.now() - start),
}
summary.qualifications = qualify(summary)
summary.report = score(summary)
writeFileSync(join(output, 'results.json'), JSON.stringify(summary, null, 2) + '\n')
const template = readFileSync(join(here, 'dashboard.html'), 'utf8')
const payload = JSON.stringify(summary).replaceAll('<', '\\u003c')
writeFileSync(join(output, 'index.html'), template.replace('/*TRIAL_DATA*/null', () => payload))
console.log('Trial report', join(output, 'index.html'))
console.table(summary.candidate.pairs)
console.table(summary.designs)
console.table(summary.sites)
console.table(summary.qualifications.map(({ title, dimension, exercised }) => ({ title, dimension, exercised })))
