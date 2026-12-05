import { get } from '@acme/http';

export async function product(sku: string) {
  return get(`/products/${sku}`);
}
