# Terminals without a workspace never show

## Goal

A terminal run with no workspace (core puts it in `bg`) appears in the
sidebar and the window, so `aval ctl ls` and the app agree.

## Root cause

- Core puts a terminal with no workspace in `bg`, named "background"
  (`docs/core-contract.md` section on `run`). `Tree::from_ls` builds that
  space correctly.
- `SidebarModel::new` (`sidebar.rs`) and `FrameModel::new` (`frame.rs`)
  filter `bg` out unconditionally ("never drawn"). A user whose terminals all
  come from `aval ctl run` has only `bg`, so "Espacios" is empty and the
  window has no tab, while the footer says "Conectado a aval".
- Reproduced against an isolated core: with terminals t1 and t3 in `bg` and
  t2 in `proj`, the sidebar listed only `proj`.

## Evidence for what to show

- Issue #4, Core lifecycle: "Terminals without a workspace appear in the `bg`
  workspace."
- Issue #4, Undrawn states: "Empty core (no spaces): one space `bg` is not
  shown; the window shows the sidebar header and an empty-state row". The
  hidden `bg` is the empty one; it never says to hide a `bg` that holds
  terminals.
- The boards (`design/canvas/Sidebar.dc.html`) draw named spaces only and no
  background space; no board names the fallback. Its label is therefore new
  copy, `sidebar.background` = "Segundo plano" (proposed; core's own name,
  "background", is English).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Show `bg` when it holds a tab, hide it when empty | Terminals must be reachable; the empty case keeps the issue's rule | Hiding it always |
| `bg` after the named spaces | It is the fallback, not a place the user made | Tree order, which puts it first |
| Label from the catalog, "Segundo plano" | No literals in features; core's name is English | Showing core's "background" |
| One `Tree::shown` in the core crate | Sidebar and frame must agree | A filter in each file |

## Steps

1. RED: `Tree::shown` test in `crates/core/tests/workspace.rs`; sidebar and
   frame tests for a tree with only `bg`, and for `bg` with named spaces.
2. GREEN: `Tree::shown`, the catalog key, use it in both models.
3. Run the app against an isolated core (terminals with and without a
   workspace); screenshot.
4. `scripts/check-docs.sh`, clippy, fmt.
