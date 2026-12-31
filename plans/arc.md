# Proposal: `arc`

Written 2026-12-31, against `b0495d8`. An arc is an open shape: part of a circle, with the attributes that lines already have.

## Syntax

```
arc                                 # quarter circle from the cursor, turns left
arc cw                              # turns right
arc rad 1cm                         # radius, 0.5in by default
arc.a1 from a.n end b.n cw          # between two shapes
arc from a.n end b.n cw rad 5cm     # same, but flatter
arc 3cm right cw                    # end point relative to the start
arc from a.n end b.n cw -> "next" above color red thick
```

New keywords: `arc`, `cw` and `ccw`. `ccw` is the default, as in PIC. The rest exists already: `from`, `end`, `rad`, movements, endings, captions, `color`, thickness, `same` and ids.

```
arc = { "arc" ~ identified? ~ arc_attributes }
arc_attributes = { arc_attribute* }
arc_attribute = _{ turn | radius | stroke | source | target | rel_movement | caption | endings | same | thickness }
turn = { "ccw" | "cw" }
```

## Layout

- **Without an end point:** a quarter circle. It starts in the flow direction and turns left (`ccw`) or right (`cw`). When the flow is right, `arc` ends up and to the right, and `arc cw` ends down and to the right.
- **With an end point:** a circle through both points. Going from left to right, `cw` passes over the top and `ccw` along the bottom.
- **Default radius with an end point:** the one that makes a quarter circle. The arc then rises about a fifth of the distance between the points.
- **Radius with an end point:** always the short way around, so at most half a circle. A radius that is too small to reach becomes half the distance, which gives half a circle.
- **Space:** the box around the visible part of the curve, plus its caption. Captions and references such as `last arc.n` use the box around the curve.
- **Next shape:** starts at the end point of the arc. Other shapes continue from an edge of their box, which for an arc is usually not on the curve.
- **Arrowheads:** follow the curve at the end point.

## Decisions

1. **Default direction:** `ccw`, as in PIC. The alternative is `cw`, which passes over the top from left to right.
2. **Flow after an arc:** stays the same. In PIC the flow turns along with the arc. Here `continue` sets the flow, so an arc should not change it silently.
3. **End point keyword:** `end`, as for `line` and `arrow`. PIC uses `to`, which here only works in `path` and `move`.

## Not included

- `dotted` and `dashed`, because no open shape supports them yet.
- `set arc`, and points along the curve such as `1/3 a1`.

## Done when

- Tests cover all four flow and turn combinations, both kinds of end point, a radius that is too small, and a start and end at the same point.
- A reference image shows the examples above, and SVG output matches PNG.
- The README describes `arc`.
