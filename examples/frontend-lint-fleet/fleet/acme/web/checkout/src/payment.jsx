import { request } from '@acme/legacy-http';
import { Spinner } from '@acme/ui/src/spinner/Spinner';

export function PayButton({ order, busy }) {
  if (busy) return <Spinner />;
  return <button onClick={() => request('POST', '/pay', order)}>Pay</button>;
}
