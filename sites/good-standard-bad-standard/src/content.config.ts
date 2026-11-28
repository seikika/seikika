import { defineCollection } from "astro:content";
import { z } from "astro/zod";
import { file } from "astro/loaders";

export const collections = {
  standards: defineCollection({
    loader: file("src/data/standards.json"),
    schema: z.object({
      name: z.string().min(1),
      standard: z.string().min(1),
      description: z.string().min(1),
      category: z.string().min(1),
      languages: z.array(z.string()).nonempty(),
      source: z.url(),
      command: z.string().optional(),
      prompt: z.string().min(1),
      package: z
        .object({ name: z.string(), source: z.string(), install: z.string() })
        .optional(),
    }),
  }),
};
