import { request } from '@acme/legacy-http';
import { Field } from '@acme/ui/dist/form';

export function Address({ onSave }) {
  const unused = 1;
  return <Field onBlur={(value) => request('PUT', '/address', value).then(onSave)} />;
}
