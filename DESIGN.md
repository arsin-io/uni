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

The navigator currently represents the filesystem. The editor currently represents files and untitled documents.

Neither is intended to be permanently limited to those representations.

The composition inspector currently exposes language-aware source code statistics. We may extend this to examine code at the symbol level.

## Evolution

Uni develops through small, functional experiments.

The immediate direction is to investigate symbol discovery, navigation and independent editing surfaces before attempting composition and reconciliation.

Python and Rust are our initial languages of interest.

This document records the direction of our investigation, not a fixed architecture or feature specification.
