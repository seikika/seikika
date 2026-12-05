import { Button } from '@acme/ui';
import { post } from '@acme/http';

export function AddToCart({ sku }: { sku: string }) {
  return <Button onClick={() => post('/cart', { sku })}>Add to cart</Button>;
}
