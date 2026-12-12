import { defineConfig } from 'astro/config';
import react from '@astrojs/react';

export default defineConfig({
  site: 'https://bykit.bycoda.codes',
  integrations: [react()],
  output: 'static',
  build: { format: 'file', inlineStylesheets: 'never' },
  devToolbar: { enabled: false },
});
