// Optional runner-side choice adapter. The operator supplies transport and approves excerpts.
// No provider credentials, file access, network calls or authority to issue assessments here.
import { createHash } from 'node:crypto'

const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('hex')
const text = value => typeof value === 'string' && value.trim().length > 0
const unit = value => Number.isFinite(value) && value >= 0 && value <= 1
const keys = value => Object.keys(value).sort()
const sameKeys = (a, b) => JSON.stringify(keys(a)) === JSON.stringify(keys(b))

// 'target' can identify a non-rubric rule or one criterion in a brief.
// Hold every identifier and source location locally. The client sees only the selected text.
export function prepare({ provider, model, target, excerpts, instructions, criteria }) {
  if (!['jev', 'google'].includes(provider) || !text(model) || !text(instructions) ||
      !text(target?.entity) || !text(target?.standard) || !text(target?.revision) ||
      !text(target?.subjectHash) || !Array.isArray(excerpts) || !excerpts.length ||
      !excerpts.every(e => text(e.text) && text(e.path) && Number.isSafeInteger(e.line) && e.line > 0) ||
      !criteria || !Object.hasOwn(criteria, 'insufficient') || keys(criteria).length < 2 ||
      !keys(criteria).every(k => /^[a-z][a-z0-9-]*$/.test(k) && text(criteria[k]))) {
    throw new Error('invalid question, target or evidence')
  }
  const content = JSON.stringify(excerpts.map(e => e.text))
  const body = { model, [provider === 'jev' ? 'state' : 'input']: content,
    questions: { q1: { type: 'choice', instructions, criteria } } }
  if (Buffer.byteLength(JSON.stringify(body)) > 32768) throw new Error('request too large')
  const endpoint = provider === 'jev' ? '/v1/systemone' : '/v1beta/decisions'
  return { endpoint, body: structuredClone(body), digest: hash([provider, target, excerpts, body]) }
}

// Rebuild from current inputs at review time. The trusted runner associates the response
// with its request digest and records the model selected by the client.
export function draft(current, { digest, model, response }) {
  const expected = prepare(current)
  if (digest !== expected.digest || model !== current.model ||
      (response?.model !== undefined && response.model !== model)) {
    throw new Error('changed evidence, question or model')
  }
  const answer = response?.answers?.q1
  const p = answer?.probabilities
  if (!answer || !sameKeys(response.answers, { q1: true }) || answer.type !== 'choice' ||
      !text(answer.choice) || !Object.hasOwn(current.criteria, answer.choice) ||
      !unit(answer.confidence) || !p || !sameKeys(p, current.criteria) ||
      !Object.values(p).every(unit) ||
      Math.abs(Object.values(p).reduce((sum, x) => sum + x, 0) - 1) > 0.02 ||
      p[answer.choice] < Math.max(...Object.values(p))) {
    throw new Error('invalid decision response')
  }
  return structuredClone({
    target: current.target, quotes: current.excerpts,
    observation: answer.choice, action: answer.choice === 'insufficient' ? 'collect-evidence' : 'review',
    audit: { digest, provider: current.provider, model, probabilities: p,
      confidence: answer.confidence, usage: response.usage }
  })
}
