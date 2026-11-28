import { defineConfig } from 'astro/config';

export default defineConfig({
  site: process.env.SITE_URL || 'https://good-standard-bad-standard.pages.dev',
  output: 'static',
  devToolbar: { enabled: false },
});
