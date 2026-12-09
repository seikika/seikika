import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { defineCollection } from 'astro:content';
import { docsLoader, i18nLoader } from '@astrojs/starlight/loaders';
import { docsSchema, i18nSchema } from '@astrojs/starlight/schema';
import { docsChannel, readInventory, releaseProvides, requirements, stableRelease } from './lib/doc-availability.mjs';

const loader = docsLoader();
const channel = docsChannel();
const release = stableRelease(readInventory());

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
  docs: defineCollection({
    schema: docsSchema({ extend: z.object({
      availability: z.object({ requires: z.array(z.string()).min(1) }).strict().optional(),
    }) }),
    loader: {
      ...loader,
      async load(context) {
        await loader.load(context);
        for (const [id, entry] of context.store.entries()) {
          const explicit = entry.data.availability as { requires: string[] } | undefined;
          const keys = requirements(id, explicit?.requires);
          if (channel === 'stable' && !releaseProvides(release, keys)) context.store.delete(id);
        }
      },
    },
  }),
  i18n: defineCollection({ loader: i18nLoader(), schema: i18nSchema() }),
};
