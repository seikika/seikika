import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { edition, profile, verify } from './verifier.mjs'

test('implementation matches the declared profile', () => {
  assert.equal(profile, readFileSync(new URL('../VERSION', import.meta.url), 'utf8').trim())
})

const evidence = 'urn:uuid:abcdef00-1234-fedc-ba98-0123456789ab'
const base = [
  'id: https://rack-3/Lab._~/v5',
  'must: Check that the door is closed',
  'why: Prevent leaks',
  'fix: Close the door',
  'evidence: ' + evidence,
  'require:',
  '  door.closed: true',
  ''
].join('\n')
const facts = '{"door.closed":true}'
const run = (clause = base, raw = facts, options) => verify({ clause, facts: raw, ...options })

test('subject and evidence binding, validation before observation checks', () => {
  assert.equal(run(), 'pass')
  assert.equal(run(base, facts, { subject_matches: false }), 'unknown')
  assert.equal(run(base, facts, { evidence: evidence + 'a' }), 'unknown')
  assert.equal(run(base, null), 'unknown')
  assert.equal(run('x: y', null, { subject_matches: false }), 'invalid-clause')
  assert.throws(() => verify({ clause: base, facts }, '0.0'), /Unsupported profile/)
  assert.equal(verify({ clause: base, facts, get expected() { throw Error() } }), 'pass')
})

test('exact integer arithmetic and gaps in either order', () => {
  const max = '18446744073709551615'
  const range = base + '  pressure: {min: 9007199254740993}\n  humidity: {max: 80}\n  time: ' + max
  const ok = '{"pressure":9007199254740993,"humidity":80,"time":' + max + ',"door.closed":true}'
  assert.equal(run(range, ok), 'pass')
  assert.equal(run(range, ok.replace('993', '992')), 'fail')
  assert.equal(run(range, ok.replace('615', '614')), 'fail')
  assert.equal(run(range, '{"humidity":81}'), 'fail')
  assert.equal(run(range, '{"door.closed":false}'), 'fail')
  assert.equal(run(range, '{"door.closed":1,"pressure":true}'), 'unknown')
  assert.equal(run(range, ok.replace('615', '616')), 'unknown')
  assert.equal(run(range.replace('615', '616'), ok), 'invalid-clause')
})

test('Core resolution in prose, keys and tests', () => {
  for (const v of ['01','True','TRUE','~','null','', '-1', '-0','+1','0o10','0xA','1E2','.5','1.', '.NaN','-.Inf']) {
    assert.equal(run(base.replace('Prevent leaks', v)), 'invalid-clause', v)
    assert.equal(run(base.replace('door.closed', v)), 'invalid-clause', v)
    assert.equal(run(base.replace('true', v)), 'invalid-clause', v)
  }
  for (const v of ['yes','on','2026-01-01','"0"','"\\u00a0"','|-\n  no\n  leaks']) {
    assert.equal(run(base.replace('Prevent leaks', v)), 'pass', v)
    assert.equal(run(base.replace('true', v)), 'invalid-clause', v)
  }
  assert.equal(run(base.replace('Prevent leaks', '" \\t\\n\\r"')), 'invalid-clause')
})

test('reject prohibited YAML constructs and malformed test structures', () => {
  for (const bad of [
    '%YAML 1.2\n---\n' + base, '%TAG !q! tag:lab\n---\n' + base, '\uFEFF' + base,
    base + '---\n', base + 'extra: true', base + '"\\u0069d": https://a/b',
    base + '  "door\\x2eclosed": false', base + '  "<<": 3',
    base.replace('Prevent leaks','&a leaks'), base.replace('id:', '!!str id:'),
    base.replace('require:', 'require: &mapping'), base.replace('true','! true'),
    base.replace('true','*bad'), base.replace('true','[1]'), base.replace('true','{}'),
    base.replace('true','{min: 0, max: 1}'), base.replace('true','{max: false}'),
    base.replace('true','{min: {max: 0}}'), base.replace('true','{max: 1, max: 2}'),
    base.replace('true','{other: 0}'), base.replace('  door.closed: true', '  {}')
  ]) assert.equal(run(bad), 'invalid-clause', bad)
})

test('literal identifiers, no URL normalization', () => {
  for (const id of ['https://x/a/', 'https://a/../b', 'https://a/x#b', 'https://x:2/z',
                    'https://X/a','https://x-/a', 'https://a/%62', evidence.toUpperCase()]) {
    assert.equal(run(base.replace(evidence, id)), 'invalid-clause', id)
  }
  assert.equal(run(base.replace(evidence, '"https://a/x\\n"')), 'invalid-clause')
})

test('malformed or duplicate facts invalidate even conclusive violations', () => {
  const fail = '{"door.closed":false'
  for (const extra of ['"door\\u002eclosed":false', '"a":null', '"a":{}', '"a":[1]', '"a":""',
    '"a":1.0', '"a":-0', '"a":1e3', '"a":01', '"a":+1', '"a":true,', '"\\uD800":1',
    '"\\t":true', '"a":1,"a":1', '']) {
    assert.equal(run(base, fail + ',' + extra + '}'), 'unknown', extra)
  }
  for (const raw of ['\uFEFF' + facts, facts + facts, facts + '\u00a0', '[' + facts + ']']) {
    assert.equal(run(base, raw), 'unknown')
  }
  assert.equal(run(base, ' \r\n\t' + fail + ',"__proto__":false,"<<":0}\n'), 'fail')
})

test('decoded scalar strings are literal and original bytes determine edition', () => {
  const unicode = base.replace('door.closed','"é\\U0001F6AA"')
  assert.equal(run(unicode, '{"\\u00e9\\ud83d\\udeaa":true}'), 'pass')
  assert.equal(run(unicode, '{"e\\u0301🚪":true}'), 'unknown')
  assert.equal(run(base.replace('Prevent leaks', '"\\udffa"')), 'invalid-clause')
  assert.equal(run(base.replace('Prevent leaks', '"a\x00b"')), 'invalid-clause')
  assert.equal(run(Buffer.concat([Buffer.from(base + '#'), Buffer.from([255])])), 'invalid-clause')
  assert.equal(run(base, Buffer.from([0xff])), 'unknown')
  assert.equal(run(base.replaceAll('\n', '\r')), 'pass')
  assert.equal(run(Buffer.from(base), Buffer.from(facts)), 'pass')
  assert.notEqual(edition(base), edition(base.replaceAll('\n', '\r\n')))
  assert.equal(edition(base), edition(Buffer.from(base)))
})
