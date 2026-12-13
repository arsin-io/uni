# Design

Uni explores a different way of working with code.

Inspired by Unison's approach to working with definitions independently of files, we want to investigate similar ergonomics for existing programming languages, initially Python and Rust.

Rather than organizing every interaction around files, we want users to be able to navigate, manipulate and compose code through its symbols.

Files remain compatible with existing languages, compilers and development tools.

## Symbols

A symbol should be an addressable unit of interaction.

Users should be able to discover a function, type or other definition and interact with it directly, without necessarily opening its containing file.

The filesystem and symbol navigator provide different ways of navigating the same codebase.

We have not yet established how symbols should be identified, tracked or represented internally.

## Composition

Users should be able to assemble symbols into a working surface independently of their physical organization.

For example, a user working on a particular behavior could bring together several related functions from different files and manipulate them within a single editing context.

A composition might contain existing definitions, modified definitions and newly introduced code.

We want to explore how compositions are created, navigated, edited and shared with other processes.

## Reconciliation

Changes made within a composition need a mechanism for being integrated into the underlying codebase.

We want to investigate how deterministic transformations, language tooling and AI can participate in this process.

This may involve resolving imports, updating references, introducing definitions and reconciling changes across files.

The mechanism is not yet defined. We should explore it incrementally rather than commit to a particular architecture.

## Interface

The current interface separates four activities:

- Workspaces establish working contexts.
- The navigator provides ways of locating information.
- The editor provides surfaces for manipulating information.
- The inspector provides ways of understanding information.

The navigator currently represents the filesystem. The editor currently represents a Kakoune session, once per workspace.

Neither is intended to be permanently limited to those representations.

The composition inspector currently exposes language-aware source code statistics. We may extend this to examine code at the symbol level.

## Editing through Kakoune

Editing is delegated to a real editor process rather than reimplemented. A workspace owns one
Kakoune session rooted in its directory, and every document surface in that workspace is a view of
that session. Kakoune owns buffers, selections, undo, saving, configuration, commands and key
bindings; Uni owns the session's lifetime and paints what the session draws.

The boundary is Kakoune's JSON UI protocol: `kak -ui json` exchanges JSON-RPC over stdin and
stdout. Uni receives `draw`, `draw_status`, `menu_show`, `info_show` and `set_ui_options`, and
sends `keys`, `mouse_press`, `mouse_move`, `mouse_release`, `scroll`, `resize`, `paste` and
`menu_select`. No terminal or PTY is involved.

Because there is one source of truth, Uni's own text model is gone. Tabs list Kakoune buffers,
opening a file sends an `edit` command to the session, and there is no second copy of a buffer to
reconcile. Closing a document deletes its Kakoune buffer, which Kakoune refuses while the buffer is
modified, and closing a workspace or Uni ends the session. Since ending a session discards anything
Kakoune has not saved, every close and quit asks first.

### Limits of the protocol

The JSON UI is not a stable public API. Field order and message sets change between releases, so Uni
builds against a pinned Kakoune and wraps it in its Nix shell. The pinned release predates JSON
`paste`, so the wrapper applies the upstream commit that adds it.

What Uni renders is deliberately a subset:

- Faces convey foreground, background, bold, italic, dim and underline. Other attributes and
  terminal decorations are dropped.
- Text is drawn as shaped runs on Kakoune's cell grid, so the grid follows the mono face's real
  advance. Double-width glyphs take two cells but are shaped by whatever font provides them, so
  they can look narrower than the space Kakoune reserves.
- Menus and info boxes are positioned from Kakoune's anchor and placement style (prompt, search,
  modal, inline-above, menu documentation), not from a terminal's layout.
- The cursor is an outlined cell; Kakoune's terminal block cursor is an affordance Uni does not
  reproduce.
- Features built around a terminal have no surface: `:terminal` cannot run, and an interactive
  `:!` prompt has nowhere to appear. Kakoune's `%sh{…}` expansions still run.

## Evolution

Uni develops through small, functional experiments.

The immediate direction is to investigate symbol discovery, navigation and independent editing surfaces before attempting composition and reconciliation.

Python and Rust are our initial languages of interest.

This document records the direction of our investigation, not a fixed architecture or feature specification.
