import { execFileSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'

test('SQLite backup, interrupted commit, rotation and a three-level federation', {
  skip: process.env.CI || existsSync(join(import.meta.dirname, '../../target/debug/seikika'))
    ? false : 'build the CLI before the deployment rehearsal',
}, t => {
  const stdout = execFileSync('python3', ['-B', join(import.meta.dirname, 'operation.py')], {
    cwd: join(import.meta.dirname, '../..'), encoding: 'utf8', timeout: 60000,
  })
  t.diagnostic(stdout.trim())
})

test('the published LCOV and Ruff example scores existing exports', {
  skip: process.env.CI || existsSync(join(import.meta.dirname, '../../target/debug/seikika'))
    ? false : 'build the CLI before running the operator example',
}, () => {
  const root = join(import.meta.dirname, '../..')
  execFileSync('python3', ['-B', 'examples/portable-observations/smoke.py'], {
    cwd: root, timeout: 60000, stdio: 'inherit',
    env: { ...process.env, PATH: join(root, 'target/debug') + ':' + process.env.PATH },
  })
})

test('private replay moves a complete component tree without refreshing its public child', {
  skip: process.env.CI || existsSync(join(import.meta.dirname, '../../target/debug/seikika'))
    ? false : 'build the CLI before running the federation example',
}, () => {
  const root = join(import.meta.dirname, '../..')
  execFileSync('python3', ['-B', 'examples/portable-observations/federation.py'], {
    cwd: root, timeout: 60000, stdio: 'inherit',
    env: { ...process.env, PATH: join(root, 'target/debug') + ':' + process.env.PATH },
  })
})

test('retained datasets cross-read with Python, SQLite and the CLI', {
  skip: process.env.CI || existsSync(join(import.meta.dirname, '../../target/debug/seikika'))
    ? false : 'build the CLI before running the portable dataset example',
}, () => {
  const root = join(import.meta.dirname, '../..')
  execFileSync('python3', ['-B', 'examples/portable-datasets/demo.py'], {
    cwd: root, timeout: 60000, stdio: 'inherit',
    env: { ...process.env, PATH: join(root, 'target/debug') + ':' + process.env.PATH },
  })
})
