// Preload for check.cjs against a dev-mode portal on loopback: every request Backstage's client
// makes says who it is (x-seikika-user, SEIKIKA_AS or ada), as a portal's identity-aware proxy
// would. The client fetches through cross-fetch, so that module is wrapped as it loads.
//   NODE_PATH=<backstage install>/node_modules node -r ./sign-in.cjs check.cjs <url> out.json
const Module = require('node:module');
const user = process.env.SEIKIKA_AS ?? 'ada';
const load = Module.prototype.require;
const sign = (fetch) => {
  const signed = (input, init = {}) => {
    const headers = new fetch.Headers(init.headers);
    headers.set('x-seikika-user', user);
    return fetch(input, { ...init, headers });
  };
  return Object.assign(signed, fetch, { default: signed });
};
Module.prototype.require = function (id) {
  const m = load.apply(this, arguments);
  return id === 'cross-fetch' ? sign(m) : m;
};
