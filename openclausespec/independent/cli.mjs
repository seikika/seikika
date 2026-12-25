import { readFileSync } from 'node:fs'
import { assess, profile, utf8, verify } from './verifier.mjs'

const args = process.argv.slice(2)
const reader = args[0] === '--structured' ? assess : verify
if (reader === assess) args.shift()
const [file, version = profile, ...extra] = args
try {
  if (!file || extra.length) throw new Error('Usage: node cli.mjs [--structured] CASES.json [PROFILE]')
  if (version !== profile) throw new Error('Unsupported profile ' + version)
  const cases = JSON.parse(utf8(readFileSync(file)))
  if (!Array.isArray(cases)) throw new Error('Input must be an array')
  console.log(JSON.stringify(cases.map(item => reader(item, version))))
} catch (error) {
  console.error(error.message)
  process.exitCode = 2
}
