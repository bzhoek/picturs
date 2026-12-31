# Improvement plan

Written 2026-12-30, against `e5c41b7` plus uncommitted changes that remove `Node::Primitive`.

One branch and PR, one commit per step.

## Findings

### Text is not rendered (uncommitted changes)

`text_from` returns `Node::Closed`, but the `Closed` branch in `src/diagram/renderer.rs` has no case for `Shape::Text`. Breaks `text_fit`, `text_shape`, `edge_top_right` and `edge_bottom_left`.

### Layout inside groups is wrong

- `shift_nodes` moves the `used` rect of an open shape, but not its points. Arrows in a group are drawn in the wrong place.
- Cylinder, ellipse, file, oval and text store index `0`. Shifting a group that contains one moves the index entry of the *first* shape instead.
- Nested groups never shift their own index entry (from reading the code, not reproduced).

Reproduce:

```
box.first "first"
group {
 down
 cylinder.cyl "cyl"
 arrow
 box.b "b"
}
line from cyl.s 1cm left
line from first.s 1cm down
```

### Tests are not a usable signal

- 49 tests fail: the 4 above, and 45 with a normalized RMSE of at most 0.0024. Probably font rendering drift from a macOS or Skia change; the cause is not confirmed.
- Reference PNGs are gitignored, so a fresh clone has nothing to compare against, and README and TUTORIAL images are broken on GitHub.
- `compare` is only looked up in two macOS paths, so snapshot tests should panic on Ubuntu CI. GitHub shows no workflow runs.

### Syntax that fails

| Input                  | Result                                   |
|------------------------|------------------------------------------|
| `box width 1cm`        | parse error, `wid` matches first         |
| `box radius 4`         | parse error, `rad` matches first         |
| `box wd 10mm`          | panic, unknown unit                      |
| `box solid`            | panic, unknown effect                    |
| `move to a.s`          | panic                                    |
| `box -> at last box`   | panic in the renderer                    |

### User errors panic

Typos, unknown colours, unknown ids and a missing `-o` all panic. `box 1cm right from nope.e` silently ignores the unknown id.

### Bugs found while writing layout tests

All fixed before step 6.

- `same` does nothing for `cylinder`, `ellipse`, `file` and `oval`.
- A group ignores the edge of its location: `group 10 down from a.s { box }` overlaps `a`.
- `file` takes its attribute defaults from `box`, so `ht 2u` is twice the height of a box.
- `box 10 up from a.n` is a parse error, because `u` is read as the unit. `10px up` works.
- As first shape, `oval 10 right` starts at a different edge than other shapes when flowing down.

### Duplication

- `circle_from`, `cylinder_from`, `ellipse_from`, `file_from` and `oval_from` are near copies.
- Open attributes are parsed twice, by `OpenAttributes` and `Attributes::open_attributes`.
- `ClosedAttributes` mirrors `Attributes::Closed`.

## Steps

- [x] **1. Finish the current work.** Render `Shape::Text`. Remove the unused `common` and `open_attrs`. Commit together with the uncommitted changes.
  - Done when the 4 text tests differ by no more than the font drift.
- [x] **2. Make tests reliable.** Bundle a font, compare images in Rust with a small tolerance instead of calling `compare`, and assert coordinates for layout. Commit the reference PNGs.
  - Done when the suite passes, a deliberate layout change fails it, and README images show on GitHub.
- [x] **3. Fix group shifting.** Lay out each group twice, first to measure and then in its final position, instead of shifting nodes and index entries. Write failing tests first.
  - Done when lines and arrows connect correctly in the example above and in a nested group.
- [x] **4. Fix the grammar.** Put the longest alternatives first. Support `mm`, `solid`, `move to` and `box -> at last box`.
  - Done when every input in the table above has a passing test.
- [x] **5. Return errors.** Make `parse_string` return `Result`, with line and column in messages. Report unknown ids. Changes the public API.
  - Done when no invalid input tested makes the CLI panic.
- [x] **6. Remove duplication.** One builder for closed shapes, one attribute struct per kind. Depends on 2 and 3.
  - Done when the suite passes without changes to reference images.
- [x] **7. Clean up.** Fix clippy warnings, move `src/test.rs` out of the public API, and keep or remove `src/pic.rs`.
  - Done when `cargo clippy --all-targets` has no warnings.
- [x] **8. Features.** SVG output (text as outlines and no emoji), then `arc` (see `arc.md`).

## Open decisions

- **Reference images:** decided on 2026-12-30 to bundle Liberation Sans and Mono. Tests with Japanese text still need system fonts and only run on macOS.
- **`src/pic.rs`:** decided on 2026-12-31 to remove it, only tests used it.
