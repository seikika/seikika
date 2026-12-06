import { get } from '@acme/http';

export function Badge({ id }) {
  return <span className="badge" data-id={id} onMouseEnter={() => get(`/badges/${id}`)} />;
}
