# uni

Uni is a small, native workspace for manipulating text.

It draws inspiration from the simplicity, responsiveness and ergonomics of Sublime Text, while reconsidering the role of text editors in a world where AI participates in writing code.

## Principles

- Prefer simplicity over completeness.
- Add functionality in response to demonstrated needs.
- Keep text and documents central to the experience.
- Treat responsiveness and visual refinement as core functionality.
- Prefer existing Rune primitives over custom implementations.
- Introduce abstractions only when they solve an existing problem.
- Do not anticipate unrequested features.
- Keep the application local and usable independently of AI services.

## Development

- Use Rust, Cargo, Nix and Rune.
- Study upstream source and examples before implementing unfamiliar functionality.
- Pin dependencies and preserve reproducibility.
- Use Rune's headless rendering and inspection tools to verify UI changes.
- Inspect rendered output rather than relying on compilation alone.
- Keep changes small, understandable and reversible.
- Report limitations, assumptions and significant implementation decisions.

Do not expand the scope of a task without discussion.
