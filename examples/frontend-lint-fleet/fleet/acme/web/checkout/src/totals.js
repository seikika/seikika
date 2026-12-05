import { request } from '@acme/legacy-http';

export const totals = (cart) => request('GET', `/totals/${cart}`);
