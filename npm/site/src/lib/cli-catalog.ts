export type CliArg = {
  name: string;
  long: string | null;
  positional: boolean;
  described: boolean;
  help?: string | null;
};

export type CliCommand = {
  name: string;
  slug: string;
  about: string | null;
  args: CliArg[];
  mcpTool: string | null;
  structuredOutput: boolean;
  usage?: string | null;
  helpText?: string | null;
};

export type McpTool = {
  name: string;
  description: string | null;
  cliCommands: string[];
  inputSchema: {
    properties: Record<string, { type?: string; enum?: string[]; description?: string }>;
    required: string[];
  };
};

export type CliCatalog = {
  commands: CliCommand[];
  mcpTools: McpTool[];
};

/** A kind the core declares in every portal, as `seikika describe reserved-kinds` prints it. */
export type ReservedKind = {
  name: string;
  description: string;
  id: string;
  question: string;
  source: string;
  /** `portal`: always filled by the core. `languages`: when the manifest has that section. `connectors`: by yours. */
  fedBy: 'portal' | 'languages' | 'connectors';
  fields: Record<string, { type: string; items?: string; to?: string; description: string; deprecated?: string }>;
  relations: Record<string, { to: string; many?: boolean }>;
};
