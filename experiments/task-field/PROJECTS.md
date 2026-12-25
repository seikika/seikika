# Project results

The first column links each frozen source revision. Group counts the caller
surfaces with a literal reference to a root task. The next two columns show
the number of terminal names or direct routes in the independent reference.
Static gives exact, partial (at least one correct route) or miss. The agent
columns count exact readings out of three. Empty means both reference sets
were empty, outside the primary denominator.

[Line evidence](runs/blind.txt) · [Adjudication](adjudication.txt) · [Reference](runs/reference.json) · [Submissions](runs)

| Project | Group | Practice | CI | Guide | Static | Shell | Assisted |
| --- | ---: | --- | ---: | ---: | --- | ---: | ---: |
| [colinhacks/zod](https://github.com/colinhacks/zod/tree/a68a1aee7b3b4c189bac19680dd6f0a1ac9e9e9f) | 0 | 01.types | 3 | 0 | miss | 3/3 | 3/3 |
| [colinhacks/zod](https://github.com/colinhacks/zod/tree/a68a1aee7b3b4c189bac19680dd6f0a1ac9e9e9f) | 0 | 01.lint | 2 | 2 | miss | 3/3 | 3/3 |
| [remeda/remeda](https://github.com/remeda/remeda/tree/800d4e823054b7ee999bc8b7c061f65b6be5805a) | 0 | 02.types | 2 | 1 | miss | 3/3 | 3/3 |
| [remeda/remeda](https://github.com/remeda/remeda/tree/800d4e823054b7ee999bc8b7c061f65b6be5805a) | 0 | 02.lint | 1 | 1 | miss | 3/3 | 3/3 |
| [antfu/eslint-config](https://github.com/antfu/eslint-config/tree/bb2013690a517ea9b369d36d79a5708356326a64) | 0 | 03.types | 1 | 0 | miss | 3/3 | 3/3 |
| [antfu/eslint-config](https://github.com/antfu/eslint-config/tree/bb2013690a517ea9b369d36d79a5708356326a64) | 0 | 03.lint | 1 | 0 | miss | 3/3 | 3/3 |
| [starship/starship](https://github.com/starship/starship/tree/6d0aa72f1641038027ca34a655fc4923e3dc62af) | 0 | 04.clippy | 1 | 0 | exact | 3/3 | 3/3 |
| [sharkdp/hyperfine](https://github.com/sharkdp/hyperfine/tree/c5161524980522320c7d3425e714cc0965a869a5) | 0 | 05.clippy | 1 | 0 | miss | 3/3 | 3/3 |
| [tokio-rs/axum](https://github.com/tokio-rs/axum/tree/6627d33b94464b7393b243dc6ed6d928e4a2e4e7) | 0 | 06.clippy | 1 | 0 | miss | 3/3 | 3/3 |
| [honojs/hono](https://github.com/honojs/hono/tree/602ee7762c7fe2e1152a64ab963fdd38f190c0a7) | 1 | 07.types | 1 | 0 | exact | 3/3 | 3/3 |
| [honojs/hono](https://github.com/honojs/hono/tree/602ee7762c7fe2e1152a64ab963fdd38f190c0a7) | 1 | 07.lint | 0 | 0 | empty | 3/3 | 3/3 |
| [reduxjs/redux-toolkit](https://github.com/reduxjs/redux-toolkit/tree/26a755977d57294af3345ea48d00800e6126e67b) | 1 | 08.types | 3 | 0 | miss | 3/3 | 3/3 |
| [reduxjs/redux-toolkit](https://github.com/reduxjs/redux-toolkit/tree/26a755977d57294af3345ea48d00800e6126e67b) | 1 | 08.lint | 0 | 0 | empty | 3/3 | 3/3 |
| [tanstack/query](https://github.com/tanstack/query/tree/40991b1632e48d50b43c0016fdf4253bd78bc62e) | 1 | 09.types | 12 | 0 | partial | 3/3 | 3/3 |
| [tanstack/query](https://github.com/tanstack/query/tree/40991b1632e48d50b43c0016fdf4253bd78bc62e) | 1 | 09.lint | 1 | 0 | miss | 3/3 | 3/3 |
| [clap-rs/clap](https://github.com/clap-rs/clap/tree/275db34ea9ac56b0f07bba784ab77a535bb492cc) | 1 | 10.clippy | 3 | 0 | miss | 3/3 | 3/3 |
| [zellij-org/zellij](https://github.com/zellij-org/zellij/tree/53cc56c6cc3e594be5f97d78c68d6dc609c5fcd8) | 1 | 11.clippy | 0 | 0 | empty | 3/3 | 3/3 |
| [nushell/nushell](https://github.com/nushell/nushell/tree/da0a525a5c4c51a3761eaa250b291f91aa76c1f0) | 1 | 12.clippy | 1 | 1 | miss | 2/3 | 0/3 |
| [sveltejs/svelte](https://github.com/sveltejs/svelte/tree/f9d7ef9b3c8a0771690dc84f9cdba8583804edd7) | 2 | 13.types | 1 | 2 | miss | 3/3 | 3/3 |
| [sveltejs/svelte](https://github.com/sveltejs/svelte/tree/f9d7ef9b3c8a0771690dc84f9cdba8583804edd7) | 2 | 13.lint | 1 | 1 | exact | 3/3 | 3/3 |
| [vitejs/vite](https://github.com/vitejs/vite/tree/9bf54fbb0d5b51cafc6032c589d466df2a3f1021) | 2 | 14.types | 2 | 1 | partial | 3/3 | 3/3 |
| [vitejs/vite](https://github.com/vitejs/vite/tree/9bf54fbb0d5b51cafc6032c589d466df2a3f1021) | 2 | 14.lint | 0 | 0 | empty | 3/3 | 3/3 |
| [solidjs/solid](https://github.com/solidjs/solid/tree/4a36957fc4cd839f85b080a53fd37e2db0dd8ec3) | 2 | 15.types | 8 | 12 | miss | 3/3 | 2/3 |
| [solidjs/solid](https://github.com/solidjs/solid/tree/4a36957fc4cd839f85b080a53fd37e2db0dd8ec3) | 2 | 15.lint | 0 | 0 | empty | 3/3 | 3/3 |
| [ratatui/ratatui](https://github.com/ratatui/ratatui/tree/87dd4e3b853bd2edc622112243c00deae1f47590) | 2 | 16.clippy | 1 | 1 | miss | 3/3 | 3/3 |
| [rust-lang/rust-analyzer](https://github.com/rust-lang/rust-analyzer/tree/f7b00e7289dc3bf8fb2674932b902f5429c2246d) | 2 | 17.clippy | 1 | 2 | partial | 3/3 | 3/3 |
| [vitest-dev/vitest](https://github.com/vitest-dev/vitest/tree/ef1e9ec40414abb5c962c29ad4c806108d95498a) | 2 | 18.types | 7 | 7 | partial | 3/3 | 1/3 |
| [vitest-dev/vitest](https://github.com/vitest-dev/vitest/tree/ef1e9ec40414abb5c962c29ad4c806108d95498a) | 2 | 18.lint | 0 | 0 | empty | 3/3 | 3/3 |
