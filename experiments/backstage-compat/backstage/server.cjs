// A Backstage backend with only the catalog plugin: what each company's deployment exposes to
// the federator. BS_MODULES (comma-separated paths) adds backend modules, such as the
// Seikika-connector provider in ../adapters/backstage-module-seikika.
const { createBackend } = require('@backstage/backend-defaults');

const backend = createBackend();
backend.add(require('@backstage/plugin-catalog-backend'));
for (const path of (process.env.BS_MODULES ?? '').split(',').filter(Boolean)) {
  backend.add(require(path));
}
backend.start();
