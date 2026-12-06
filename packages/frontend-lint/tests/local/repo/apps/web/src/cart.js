export function total(items) {
  let sum = 0;
  for (const item of items) sum += item.price * quantity;
  return sum;
}

// eslint-disable-next-line no-unused-vars
const legacy = 1;
