export function Button({ children, ...props }) {
  return <button type="button" className="acme-button" {...props}>{children}</button>;
}

export function Spinner() {
  return <span role="status" className="acme-spinner" />;
}
