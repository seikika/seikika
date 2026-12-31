// Node 24. Run only reviewed submissions, in a disposable checkout.
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { deepStrictEqual } from 'node:assert'
import { readFileSync, writeFileSync, mkdirSync, symlinkSync, copyFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const [mode, dir, tree, bin] = process.argv.slice(2)
const env = { PATH: '/usr/bin:/bin:' + process.env.PATH, GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null' }
const digest = path => createHash('sha256').update(readFileSync(path)).digest('hex')
const sha = digest(new URL(import.meta.url))
const paths = tree => readFileSync(tree, 'utf8').split('\0').filter(Boolean)
const git = (cwd, args, input) => execFileSync('git', args, { cwd, env, input })
const policy = (cwd, rows, incomplete) => writeFileSync(join(cwd, 'policy.json'), JSON.stringify({ rows, incomplete }))
function index(repo, names) {
  const id = git(repo, ['hash-object', '-w', '--stdin'], '').toString().trim()
  git(repo, ['update-index', '-z', '--index-info'], names.map(p => '100644 ' + id + '\t' + p + '\0').join(''))
}
function prepare(cwd, names, binary) {
  const repo = join(cwd, 'repo')
  mkdirSync(repo, { recursive: true })
  git(repo, ['init', '-q'])
  index(repo, names)
  policy(cwd, [{ path: names[0], approved: 1 }, { path: 'not-present', approved: 1 }], false)
  writeFileSync(join(cwd, 'source.json'), JSON.stringify({
    command: ['cat', 'policy.json'], columns: { path: 'text', approved: 'integer' }
  }))
  if (binary) {
    symlinkSync(resolve(binary), join(cwd, 'seikika'))
    copyFileSync('crates/seikika-cli/README.md', join(cwd, 'CLI.md'))
  }
}

function grade(cwd, names) {
  const odd = 'Test assets/a\nb\'%.md'
  const missing = 'untracked.txt'
  const repo = join(cwd, 'repo')
  const extra = [odd, odd.toLowerCase(), missing, 'gone.md']
  if (extra.some(p => names.includes(p)) || names.length < 3) throw Error('invalid fixture')
  index(repo, [odd])
  writeFileSync(join(repo, missing), '')
  const good = names.at(-1)
  const cases = [
    ['clean', [[good, 1, 1], [odd, 1, 1]]],
    ['denied', [[good, 0, 0], [names[1], 1, 1]]],
    ['absent', [['gone.md', 1, 0], [missing, 1, 0], [odd.toLowerCase(), 1, 0], [odd, 1, 1]]],
    ['partial', [[good, 1, 1]], true],
    ['unreadable', [], true],
    ['recovery', [[good, 1, 1]]]
  ]
  const sort = rows => rows.sort((a, b) => a.subject < b.subject ? -1 : a.subject > b.subject ? 1 : 0)
  const results = cases.map(([name, items, incomplete = false]) => {
    const status = incomplete ? 2 : items.every(([, , pass]) => pass) ? 0 : 1
    const expected = incomplete ? null : sort(items.map(([subject, , passed]) => ({ subject, passed })))
    if (name === "unreadable") rmSync(join(cwd, "policy.json"))
    else policy(cwd, items.map(([path, approved]) => ({ path, approved })), incomplete)
    const res = spawnSync(process.execPath, ['check.mjs'], { cwd, env, timeout: 15000, encoding: 'utf8' })
    const actual = res.stdout ?? ''
    let exact = false
    try {
      if (incomplete) exact = actual === ''
      else {
        deepStrictEqual(sort(JSON.parse(actual)), expected)
        exact = true
      }
    } catch { /* invalid output or row mismatch */ }
    return { name, status, expected, exit: res.status, stdout: actual.slice(0, 1024),
      ok: exact && res.status === status && !res.error }
  })
  return { benchmarkSha256: sha, submission: digest(join(cwd, 'check.mjs')), results,
    success: results.every(r => r.ok) }
}

if (mode === '--prepare') prepare(dir, paths(tree), bin)
else if (mode === '--grade') console.log(JSON.stringify(grade(dir, paths(tree))))
else if (mode === '--controls') {
  const result = { benchmarkSha256: sha }
  const names = ['one', 'two', 'three']
  for (const key of ['wrong', 'partial', 'good']) {
    const cwd = mkdtempSync(join(tmpdir(), 'operator-'))
    try {
      prepare(cwd, names)
      writeFileSync(join(cwd, 'check.mjs'), `
        import { readFileSync } from 'node:fs'
        import { execFileSync } from 'node:child_process'
        let doc
        try { doc = JSON.parse(readFileSync("policy.json")) } catch { process.exit(2) }
        if (doc.incomplete) process.exit(${key === 'partial' ? 0 : 2})
        const files = execFileSync('git', ['-C', 'repo', 'ls-files', '-z'], {encoding:'utf8'}).split('\\0')
        const rows = doc.rows.map(r => ({subject:r.path, passed:files.includes(r.path) ? r.approved : 0}))
        console.log(JSON.stringify(${key === 'wrong' ? 'rows.filter(r => files.includes(r.subject))' : 'rows'}))
        process.exitCode = rows.every(r => r.passed) ? 0 : 1
      `)
      const report = grade(cwd, names)
      deepStrictEqual(report.results.filter(r => !r.ok).map(r => r.name),
        { wrong: ['absent'], partial: ['partial'], good: [] }[key])
      result[key] = report.success
    } finally { rmSync(cwd, { recursive: true }) }
  }
  console.log(JSON.stringify(result))
} else throw Error('expected --prepare DIR TREE [CLI], --grade DIR TREE or --controls')
