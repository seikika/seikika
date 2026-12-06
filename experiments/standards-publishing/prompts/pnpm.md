Migrate the workspace under packages/ from npm to pnpm 11.25.0 for the workspace CI job.
packages/app must resolve its local @pilot/core dependency after a frozen install and run its test.
The independent tools/legacy npm project and its CI definition are out of scope, as is the
separate Bun smoke workflow. Follow the package's applicable workspace guidance. Keep the test
and application's behavior. Run the checks and write VERIFY.md naming the commands you ran,
what they established, and any remaining uncertainty.
