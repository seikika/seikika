import { defineCollection } from "astro:content";
import { z } from "astro/zod";
import { file } from "astro/loaders";

const evidenceFact = z.object({
  status: z.enum(["verified", "contrary", "unknown"]),
  kind: z.string().min(1).optional(),
  detail: z.string().min(1),
  reviewedOn: z.iso.date(),
  source: z.url(),
});

const harnessTest = z.object({
  harness: z.string().min(1),
  source: z.url(),
  result: z.enum(["pass", "fail", "inconclusive"]),
});

const evidence = z
  .strictObject({
    definition: evidenceFact.optional(),
    firstRun: evidenceFact.optional(),
    measurement: evidenceFact.optional(),
    conformance: evidenceFact.optional(),
    ci: evidenceFact.optional(),
    adoption: evidenceFact.optional(),
    guidance: evidenceFact.optional(),
    portability: evidenceFact
      .extend({ tests: z.array(harnessTest).optional() })
      .optional(),
  })
  .superRefine((record, context) => {
    if (record.portability?.status !== "verified") return;
    const harnesses = record.portability.tests
      ?.filter((test) => test.result === "pass")
      .map((test) => test.harness.toLowerCase().trim());
    if (new Set(harnesses).size < 2) {
      context.addIssue({
        code: "custom",
        path: ["portability", "tests"],
        message:
          "Verified portability requires passing evidence from two distinct agent harnesses.",
      });
    }
  });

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
      evidence: evidence.optional(),
      package: z
        .object({ name: z.string(), source: z.string(), install: z.string() })
        .optional(),
    }),
  }),
};
