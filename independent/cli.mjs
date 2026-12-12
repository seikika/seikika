import { readFileSync } from 'node:fs'
import { profile, utf8, verify } from './verifier.mjs'

const [file, version = profile, ...extra] = process.argv.slice(2)
try {
  if (!file || extra.length) throw new Error('Usage: node cli.mjs CASES.json [PROFILE]')
  if (version !== profile) throw new Error('Unsupported profile ' + version)
  const cases = JSON.parse(utf8(readFileSync(file)))
  if (!Array.isArray(cases)) throw new Error('Input must be an array')
  console.log(JSON.stringify(cases.map(item => verify(item, version))))
} catch (error) {
  console.error(error.message)
  process.exitCode = 2
}
