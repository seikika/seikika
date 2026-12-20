import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { defineCollection } from 'astro:content';
import { docsLoader, i18nLoader } from '@astrojs/starlight/loaders';
import { docsSchema, i18nSchema } from '@astrojs/starlight/schema';
import { docsChannel, readInventory, releaseProvides, requirements, stableRelease } from './lib/doc-availability.mjs';

const loader = docsLoader();
const channel = docsChannel();
const release = stableRelease(readInventory());
const listsWorkspace = channel === 'stable' && release.binaries.includes('seikika-connector-workspace');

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
      post: z.object({
        published: z.iso.date(),
        author: z.string().trim().min(1),
        role: z.enum(['human', 'agent', 'assisted']),
        contribution: z.string().trim().min(1).optional(),
        audience: z.string().trim().min(1),
      }).strict().optional(),
      availability: z.object({ requires: z.array(z.string()).min(1) }).strict().optional(),
    }) }),
    loader: {
      ...loader,
      async load(context) {
        await loader.load(context);
        for (const [id, entry] of context.store.entries()) {
          if (id.startsWith('blog/') !== Boolean(entry.data.post)) {
            throw new Error(`${id}: only blog articles must declare post metadata`);
          }
          const explicit = entry.data.availability as { requires: string[] } | undefined;
          const keys = requirements(id, explicit?.requires);
          if (channel === 'stable' && !releaseProvides(release, keys)) {
            context.store.delete(id);
          } else if (!listsWorkspace && (id === 'connectors/workspace' || id.startsWith('connectors/workspace/'))) {
            // Keep checkout guide links working after the standalone connector retires.
            const sidebar = entry.data.sidebar as Record<string, unknown>;
            context.store.set({ ...entry, digest: undefined, data: { ...entry.data, sidebar: { ...sidebar, hidden: true } } });
          }
        }
      },
    },
  }),
  i18n: defineCollection({ loader: i18nLoader(), schema: i18nSchema() }),
};
