// Regression gate for invocation counts and policy parity. Wall time, total
// child CPU and the largest single child's RSS are diagnostics on Linux.
// The concurrent and serial runs have intentionally different schedules.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdtempDisposableSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join, resolve } from 'node:path'

const root = resolve(import.meta.dirname, '../..')
const bin = join(root, 'target/debug')
export const cli = join(bin, 'seikika')
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')
const digest = value => sha256(JSON.stringify(value))

// Count actual launches independently of CLI diagnostics. No Ruff cache.
const command = ['python3', '-I', '-c',
  'import os,sys; open("invocations","ab",buffering=0).write(b"x"); os.execvp("ruff",sys.argv[1:])',
  'ruff', 'check', '--isolated', '--select', 'F401', '--no-cache', '--exit-zero',
  '--output-format', 'sarif', '--', '{files}']

function prepare(dir) {
  const files = {}
  for (const path of ['maintained-python-inventory.py', 'distribution/collect.py', 'distribution/verify.py']) {
    files[basename(path)] = readFileSync(join(root, '.seikika', path), 'utf8')
  }
  files['clean.py'] = 'x = 1\n'
  files['control.py'] = 'import os\n'
  for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, name), text)
  const state = { scheme: 'tree', value: digest(files) }
  const config = { name: 'lint', root: '.', jobs: [{ name: 'lint', parse: 'sarif', files: ['*.py'], command }] }
  const portal = {
    apiVersion: 'seikika.com/v1alpha1',
    portal: { name: 'example', owner: 'group:owners', seikika: '0.1' },
    connectors: [{ name: 'lint', package: 'builtin:runner', runtime: 'in-image', records: ['lint'], config }],
    kinds: [{
      name: 'File', identityFrom: ['connector:lint'], fields: { active: { type: 'integer' } },
      sources: { default: ['connector:lint'] },
      map: [{ from: 'lint/lint', id: "'lint:' + record.path", set: "{'active': record.active}" }],
    }],
    scorecards: [{
      name: 'quality', kind: 'File', owner: 'group:owners', levels: ['clean'],
      rules: [{ name: 'imports', level: 'clean', check: 'entity.active == 0', fix: 'Remove unused imports.' }],
    }],
  }
  const ids = Object.keys(files).map(name => 'lint:' + name).sort()
  const ruff = execFileSync('ruff', ['--version'], { encoding: 'utf8' }).trim()
  const plan = {
    format: 'seikika.plan/1', portal: 'example', scope: 'lab', state,
    sources: [{
      connector: 'lint', issuer: 'local', task: digest({ config, ruff }), procedure: 'sarif.v1',
      maxAgeSeconds: 3600, expected: { lint: ids }, fields: { active: 'integer' },
    }],
  }
  writeFileSync(join(dir, 'seikika.yaml'), JSON.stringify(portal))
  writeFileSync(join(dir, 'request.json'), JSON.stringify(plan))
  return { ids, ruff, state: 'tree:' + state.value }
}

// Measure only children of a fresh process for each batch. Each CLI
// evaluates its own report and the external counter spans the whole batch.
const batch = `
import concurrent.futures, json, resource, subprocess, sys, time
def report(index):
    result = subprocess.run(sys.argv[2:], capture_output=True, timeout=30)
    if result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace"))
    doc = json.loads(result.stdout)
    return [doc["scores"], doc["results"]]
start = time.monotonic()
with concurrent.futures.ThreadPoolExecutor(max_workers=int(sys.argv[1])) as pool:
    reports = list(pool.map(report, range(10)))
elapsed = time.monotonic() - start
usage = resource.getrusage(resource.RUSAGE_CHILDREN)
print(json.dumps(dict(reports=reports, elapsedMs=round(1000*elapsed),
    cpuMs=round(1000*(usage.ru_utime+usage.ru_stime)),
    peakChildKiB=usage.ru_maxrss if sys.platform == "linux" else None)))
`

function verifyCapture(cwd) {
  const plan = readFileSync(join(cwd, 'capture/plan.json'))
  const pin = JSON.parse(plan).sources[0].sha256
  assert.match(pin, /^[0-9a-f]{64}$/)
  const input = readFileSync(join(cwd, 'capture', pin + '.json'))
  assert.equal(sha256(input), pin)
  // An actual Rust-produced packet must survive both generations intact.
  const dir = join(import.meta.dirname, 'compatibility')
  for (const [bin, ...args] of [
    ['go', 'run', '-trimpath', 'frozen.go'], ['python3', '-B', 'future.py'],
  ]) {
    assert.deepEqual(execFileSync(bin, [...args, 'relay'], { cwd: dir, input, timeout: 90000 }), input)
  }
  return { packetBytes: input.length, planDigest: sha256(plan) }
}

export function measure() {
  const work = mkdtempDisposableSync(join(tmpdir(), 'seikika-invocations-'))
  try {
    const cwd = work.path
    const { ids, ruff, state } = prepare(cwd)
    const env = { ...process.env, SEIKIKA_CONNECTORS_DIR: bin }
    delete env.SEIKIKA_INTERNAL_SELF_PLAN
    delete env.SEIKIKA_INTERNAL_SELF_SHA256
    delete env.SEIKIKA_INTERNAL_SELF_CAPTURE
    delete env.SEIKIKA_CONNECTOR_CONFIG_OVERRIDES
    const runs = []
    let baseline
    function run(mode, workers, args) {
      const counter = join(cwd, 'invocations')
      writeFileSync(counter, '')
      const { reports, ...metrics } = JSON.parse(execFileSync('python3', [
        '-I', '-c', batch, workers, cli, 'report', '.', '-o', 'json',
        '--skip', 'seikika,seikika-assessments', ...args,
      ], { cwd, env, encoding: 'utf8', timeout: 60000 }))
      assert.equal(reports.length, 10)
      baseline ??= reports[0]
      const quality = baseline[0].quality
      assert.deepEqual(Object.keys(quality).sort(), ids)
      assert.equal(quality['lint:clean.py'].rules.imports, 'pass')
      assert.equal(quality['lint:control.py'].rules.imports, 'fail')
      for (const report of reports) assert.deepEqual(report, baseline)
      runs.push({ mode, evaluations: reports.length, lintStarts: statSync(counter).size, ...metrics })
    }
    run('live', '1', [])
    run('capture', '10', ['--observations', 'request.json', '--observation-state', state,
      '--collection', 'live', '--capture-observations', 'capture'])
    const { packetBytes, planDigest } = verifyCapture(cwd)
    run('replay', '1', ['--observations', 'capture/plan.json', '--observation-state', state,
      '--observations-sha256', planDigest, '--collection', 'require-existing'])
    assert.deepEqual(runs.map(row => row.lintStarts), [10, 1, 0])
    // Valid JSON from a failed tool cannot be projected as clean files.
    const manifest = join(cwd, 'seikika.yaml')
    const portal = JSON.parse(readFileSync(manifest))
    function reject(argv, reason, dest) {
      portal.connectors[0].config.jobs[0].command = argv
      writeFileSync(manifest, JSON.stringify(portal))
      assert.throws(() => execFileSync(cli, ['report', '.', '--skip', 'seikika,seikika-assessments',
        '--observations', 'request.json', '--observation-state', state, '--collection', 'live',
        '--capture-observations', dest], { cwd, env, stdio: 'pipe' }), e => e.status === 2 && reason.test(e.stderr))
    }
    reject([
      'python3', '-c', `import sys; print('{"version":"2.1.0","runs":[{"results":[]}]}'); sys.exit(2)`,
      ...command.slice(4),
    ], /Ruff capture failed/, 'failed')
    // Directory discovery excludes the known failing file. Zero exit cannot prove it was clean.
    writeFileSync(join(cwd, 'ruff.toml'), 'exclude = ["control.py"]\n')
    reject(['ruff', 'check', '--no-cache', '--exit-zero', '--output-format', 'sarif', '.'],
      /explicit Ruff/, 'excluded')
    reject([...command.slice(4, -2), '--force-exclude', '--', '{files}'], /explicit Ruff/, 'force')
    // Ruff interprets a leading @ as an argument file even after the delimiter.
    writeFileSync(join(cwd, '@app.py'), 'import os\n')
    writeFileSync(join(cwd, 'app.py'), 'clean.py\n')
    portal.connectors[0].config.jobs[0].files = ['@app.py']
    const request = join(cwd, 'request.json')
    const plan = JSON.parse(readFileSync(request))
    plan.sources[0].expected.lint = ['lint:@app.py']
    writeFileSync(request, JSON.stringify(plan))
    reject(command, /explicit Ruff/, 'response')
    return { state, ruff, packetBytes, runs }
  } finally {
    work.remove()
  }
}

if (import.meta.main) console.log(JSON.stringify(measure(), null, 2))
