import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { defineCollection } from 'astro:content';
import { docsLoader, i18nLoader } from '@astrojs/starlight/loaders';
import { docsSchema, i18nSchema } from '@astrojs/starlight/schema';

export const collections = {
  examples: defineCollection({
    loader: glob({
      base: '../../examples',
      pattern: '*/story.md',
      generateId: ({ entry }) => entry.split('/')[0],
    }),
    schema: z.object({
      title: z.string().min(3),
      description: z.string().min(1),
      tool: z.string().min(1),
      fixtureReport: z.boolean().default(false),
      evidence: z.object({ label: z.string().min(1), url: z.url() }).optional(),
    }),
  }),
  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
  i18n: defineCollection({ loader: i18nLoader(), schema: i18nSchema() }),
};
