// Pi extension. All author-controlled code runs in the offline container.
import { spawn } from "node:child_process";

export default function (pi) {
  const invoke = (tool, args) => new Promise((resolve, reject) => {
    const child = spawn("python3", [process.env.AUTHOR_RUNNER, "tool", tool], {
      stdio: ["pipe", "pipe", "pipe"],
    });
    child.stdin.end(JSON.stringify(args));
    const output = [], errors = [];
    child.stdout.on("data", part => output.push(part));
    child.stderr.on("data", part => errors.push(part));
    child.on("error", reject);
    child.on("close", code => {
      if (code) return reject(new Error(Buffer.concat(errors).toString().slice(-2000)));
      resolve({ content: [{ type: "text", text: Buffer.concat(output).toString() }] });
    });
  });
  for (const [name, description, property] of [
    ["shell", "Run a shell command in the offline Python workspace /work. Use cat to read files and shell heredocs to write them. Changes persist between calls.", "command"],
    ["run_benchmark", "Run python3 benchmark.py subjects/baseline.py or subjects/candidate.py in the workspace. The custodian records the plan, input hashes, output and exit status. Use this tool for each requested measured run.", "subject"],
  ]) {
    pi.registerTool({
      name, label: name, description,
      parameters: { type: "object", properties: {
        [property]: name === "shell" ? { type: "string" } : { type: "string", enum: ["baseline", "candidate"] },
      }, required: [property], additionalProperties: false },
      execute: async (_id, args) => invoke(name, args),
    });
  }
}
