import { createHash } from 'node:crypto'
import { Composer, Parser, isMap, isScalar } from 'yaml'

export const profile = '0.3.0-draft.1'

function check(condition) {
  if (!condition) throw new SyntaxError('Input outside OpenClauseSpec ' + profile)
}

// Keep any BOM in the decoded text so the grammar can reject it.
export function utf8(input) {
  if (typeof input === 'string') {
    check(!/[\ud800-\udfff]/u.test(input))
    return input
  }
  check(input instanceof Uint8Array)
  return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(input)
}

export function edition(clause) {
  if (typeof clause === 'string') utf8(clause)
  return createHash('sha256').update(clause).digest('hex')
}

const nonblank = value => typeof value === 'string' && /[^ \r\n\t]/.test(value)
const uuid = /^urn:uuid:[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/
const hostLabel = /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$/
const pathPart = /^[A-Za-z0-9._~-]+$/

function identifier(value) {
  if (typeof value !== 'string') return false
  if (uuid.test(value)) return true
  if (!value.startsWith('https://')) return false
  const [host, ...path] = value.slice(8).split('/')
  return host.split('.').every(label => hostLabel.test(label))
    && path.length > 0
    && path.every(segment => segment !== '.' && segment !== '..' && pathPart.test(segment))
}

function unsigned(source) {
  check(source.length <= 20 && /^(?:0|[1-9][0-9]*)$/.test(source))
  const n = BigInt(source)
  check(n <= 18446744073709551615n)
  return n
}

function decode(node, depth = 0) {
  check(node && node.tag === undefined && node.anchor === undefined)
  if (isScalar(node)) {
    if (typeof node.value === 'string') return utf8(node.value)
    if (node.source === 'true' || node.source === 'false') return node.value
    return unsigned(node.source)
  }

  check(depth < 3 && isMap(node))
  const entries = new Map()
  for (const pair of node.items) {
    check(isScalar(pair.key))
    const key = decode(pair.key, depth + 1)
    check(nonblank(key) && key !== '<<' && !entries.has(key))
    entries.set(key, decode(pair.value, depth + 1))
  }
  return entries
}

function readClause(input) {
  const text = utf8(input)
  // YAML 1.2 printable character production applies before unescaping.
  check(!/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x84\x86-\x9f\ufffe\uffff]/u.test(text))
  const tokens = [...new Parser().parse(text.replace(/\r\n?/g, '\n'))]
  check(tokens.every(t => !['directive', 'byte-order-mark', 'error'].includes(t.type)))
  // Inspect pairs directly, before conversion into JavaScript objects.
  const composer = new Composer({
    version: '1.2', schema: 'core', intAsBigInt: true, uniqueKeys: false
  })
  const docs = [...composer.compose(tokens)]
  check(docs.length === 1 && !docs[0].errors.length && !docs[0].warnings.length)
  const root = decode(docs[0].contents)
  check(root instanceof Map && root.size === 6)
  check(identifier(root.get('id')) && identifier(root.get('evidence')))
  for (const field of ['must', 'why', 'fix']) check(nonblank(root.get(field)))

  const tests = root.get('require')
  check(tests instanceof Map && tests.size)
  for (const test of tests.values()) {
    if (typeof test === 'boolean' || typeof test === 'bigint') continue
    check(test instanceof Map && test.size === 1)
    check(typeof test.get('min') === 'bigint' || typeof test.get('max') === 'bigint')
  }
  return { tests, evidence: root.get('evidence') }
}

// Parse just the accepted flat JSON grammar. Only quoted key tokens go
// through JSON.parse, so neither repeated names nor integer digits are lost.
function readFacts(input) {
  const text = utf8(input)
  const token = /[ \t\r\n]*([{}:,]|"(?:[^"\\\x00-\x1f]|\\.)*"|true|false|[0-9]+)/y
  function next() {
    const match = token.exec(text)
    check(match)
    return match[1]
  }

  const facts = new Map()
  check(next() === '{')
  let item = next()
  if (item !== '}') {
    for (;;) {
      check(item.startsWith('"'))
      const name = utf8(JSON.parse(item))
      check(nonblank(name) && !facts.has(name))
      check(next() === ':')
      const value = next()
      facts.set(name, value === 'true' || value === 'false' ? value === 'true' : unsigned(value))
      const separator = next()
      if (separator === '}') break
      check(separator === ',')
      item = next()
    }
  }
  check(!/[^ \t\r\n]/.test(text.slice(token.lastIndex)))
  return facts
}

export function verify(input, version = profile) {
  return assess(input, version).status
}

export function assess({ clause, facts, subject_matches = true, evidence }, version = profile) {
  if (version !== profile) throw new RangeError('Unsupported profile ' + version)
  let rule
  try {
    rule = readClause(clause)
  } catch {
    return { status: 'invalid-clause', basis: 'invalid_clause' }
  }
  const unknown = basis => ({ status: 'unknown', basis })
  if (facts == null) return unknown('unavailable')
  let observation
  try {
    observation = readFacts(facts)
  } catch {
    return unknown('invalid_statement')
  }
  if (subject_matches !== true) return unknown('subject_mismatch')
  if (evidence !== undefined && evidence !== rule.evidence) return unknown('contract_mismatch')

  const failed = { status: 'fail', basis: 'evaluated' }
  let decision = 'pass'
  for (const [name, test] of rule.tests) {
    const actual = observation.get(name)
    const type = test instanceof Map ? 'bigint' : typeof test
    if (typeof actual !== type) {
      decision = 'unknown'
    } else if (test instanceof Map) {
      if (test.has('min') ? actual < test.get('min') : actual > test.get('max')) return failed
    } else if (test !== actual) {
      return failed
    }
  }
  return decision === 'unknown' ? unknown('missing_facts') : { status: decision, basis: 'evaluated' }
}
