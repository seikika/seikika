import test from 'node:test'
import { verifySites } from './verify.mjs'

test('two local sites enforce stream identity, recover from crashes and preserve revocation across retries',
  () => verifySites())
