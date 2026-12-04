import { post } from '@acme/http';

export function Pairing({ code }) {
  return <button type="button" onClick={() => post('/pair', { code })}>Pair device</button>;
}
