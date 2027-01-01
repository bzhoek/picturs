# picturs: A PIC like grammar in Rust

* https://pikchr.org/home/doc/trunk/homepage.md
* https://pikchr.org/home/doc/trunk/doc/grammar.md
* https://excalidraw.com/

## Usage

```
picturs --input diagram.pic --output diagram.svg
```

Writes SVG when the output file ends in `.svg`, and PNG otherwise. Without `--input` it reads the diagram from stdin.

Text in an SVG file is drawn as outlines, so it looks the same without the fonts installed, but it cannot be selected or searched. Emoji are left out of SVG files.

## Operation

`Diagram::parse_string` -> recurses `Diagram::nodes_from` and lays them out.
`Renderer::render_to_canvas` just draws.

## Shapes

Fundamentally there are two shape types: open and closed. Closed shapes claim an area with width and height and can be filled, for example a `circle` or a `box`. Captions are rendered inside the area of the closed shape.

Open shapes form connections between closed shapes. They can snake around and bend like an `arc` and have different endpoints like arrows.

Open and closed shaped share many attributes, but some only apply to one type:

| Closed    | Open      |
|-----------|-----------| 
| id        | id        |
| stroke    | stroke    |
| thickness | thickness |
| effect    | effect    |
| title     | caption   |
| location  | movement  |
| width     | source    |
| height    | target    |
| padding   | arrows    |

An `id` starts with a letter, followed by letters, digits and underscores: `box.my_box`.

`#` and `//` start a comment that runs to the end of the line, after a complete statement. `/* */` can be anywhere, except inside a name, a number or a string:

```pic
# Two connected shapes
box "A" /* color red */ thick
arrow
box "B" // the last one
```

### Connections

`line`, `sline`, `arrow` and `arc` go `from` one shape `to` another. `end` means the same as `to`:

```pic
box.a "A"
box.b "B" 1in right
arrow from a.e to b.w
arrow from a.e end b.w
```

In a `path`, `to` adds a point, so it can be used more than once. It starts at the cursor without `from`, and `end` is always the last point:

```pic
box.a "A"
box.b "B" 1in right
path from a.s 1cm down to b.s
```

Without an edge, a connection runs to the center of a shape. `chop` stops it at the outline instead. This works for `line`, `sline`, `arrow` and `path`:

```pic
circle.a "A"
diamond.b "B" 1in right 1in down from a.c
arrow from a to b chop
```

![Connections that stop at the outline](tests/snapshots/diagram-chop.png)

`route` gives a `line` or `arrow` square corners. It goes around the two shapes it connects when it would cross them or run along their sides, but not around other shapes:

```pic
box.a "A"
box.b "B" 1in right .25in up from a.ne
arrow route from a.e to b.n
```

![Routes around the connected shapes](tests/snapshots/diagram-route_around_shapes.png)

`close` connects the end of a `path` to its start. Only then it can have a `fill`:

```pic
path 1in right 1in down close fill yellow color red
```

![Closed paths](tests/snapshots/diagram-closed_paths.png)

A `line` or `arrow` is straight, so several movements add up to one. A `path` turns a corner at every movement:

```pic
arrow 1in right 1cm down
path 1in right 1cm down
```

`->`, `<-` and `<->` draw arrowheads and `*-*` dots at the ends of a `path`, `line` or `arc`.

Connections and paths can be `dashed` or `dotted`, like the outline of closed shapes:

```pic
box.a "A"
box.b "B" 1in right
arrow from a.e to b.w dashed "dashed" above
```

![Dashed and dotted](tests/snapshots/diagram-dashed_and_dotted.png)

### Arcs

An `arc` is a part of a circle. It turns left, or right with `cw`:

```pic
box.a "A"
box.b "B" 1in right
arc                                 # quarter circle from the cursor
arc cw rad 1cm                      # turns right, radius is 0.25in by default
arc from a.n end b.n cw             # quarter circle between two shapes
arc from a.n end b.n cw rad 5cm     # same, but flatter
arc 3cm right cw -> "next" above    # end point relative to the start
```

Going from left to right, `cw` passes over the top and `ccw` along the bottom. The arc is never more than half a circle, so a radius that is too small becomes half the distance between the points.

The next shape starts where the arc ends. The flow stays the same.

![Arcs](tests/snapshots/diagram-arcs.png)

## Flow

These statements determine where the cursor ends for the next statement:

| Statement | Flow                   |
|-----------|------------------------|
| `right`   | middle right (default) |
| `top`     | top right              |
| `down`    | center bottom          |
| `left`    | left bottom            |

A better way is to think about where the cursor *continues*, defined as a point on the edge of the *last* object. The `continue` keyword reflects this better.

```pic
continue from right-top
continue right-top
right-top
```

The first part determines the direction: `right-top` is the same as `top` and flows horizontally, `down-left` is the same as `left` and flows vertically.

`flow` with a length leaves space before the next shape, as in `flow 1cm`.

After a `line`, `sline`, `arrow` or `arc` the next shape continues at its end, in every direction. A distance without `from`, as in `box 1cm right`, counts from there too. A `path` can be the outline of a shape, so it continues at the edge like other shapes.

## Spacing

There are a few ways to create space between shapes: shrinking from the bounding box, expanding the bounding box and 
moving the bounding box.

Shrinking leaves the dimensions of the bounding box intact, so they are known and can be used for math relative to the box size. For example, you want to render a keyboard where the special keys are a ratio of the normal keys. When space between the keys comes from shrinking the boxes, it is easy to make the right and left edges of the rows aligned. `space` does this for every closed shape, in the direction of the flow. A `circle` stays round. A `group` and a shape with `fit` get their size from the content, so they keep it and the space comes after them.

![Space after every shape](tests/snapshots/spacing-space.png)

Expanding the bounding box gives it more space in its container, and leaves space between itself and the next shape. `padding` makes a closed shape higher, and a `circle` also wider, with the same space after it. In a `group` it is the space around the content.

![Padding in every shape](tests/snapshots/spacing-padding.png)

The space after a shape is not part of it, so `line from a.e` starts at the outline.

## Relative placement

```pic
box "box"
circle "circle" 2cm right
ellipse "ellipse" 2cm right
oval "oval" 1cm down last box
file "file" 1cm down last circle
cylinder "cylinder" 1cm down last ellipse
```

![Relative placement](tests/snapshots/hello-hello_statements.png)

The relative `2cm right` places the west edge of `circle` 2 cm to the right of the east edge of the last shape. Since the direction is `right`, the polar opposite `w` is used. For `oval` the polar opposite `n` is used, because the direction is `down`. You can also write the edges yourself:

```pic
box.a "box"
circle "circle" .w 2cm right from a.e
oval "oval" .nw 1cm down last box.sw
```

Shapes without an `id` can also be found by counting: `first box` is the same as `1st box`, followed by `2nd box`, `3rd box` and so on. `last box` and `2nd last box` count back from the end. Shapes inside a `group` count too, and a `group` itself comes after its content. This also works for connections:

```pic
box "1st box"
circle "circle" 2cm right
box "2nd box" 2cm right
oval "oval" 1cm down first box
arrow from first box.e to first circle.w
arrow from last circle.e to last box.w
```

![Counting shapes](tests/snapshots/hello-nth_shape.png)

This works for `line`, `arrow`, `dot` and `path` too, and `last` without a type is the last shape of any type. `at` places the center of a shape, or the edge that you name, on a point:

```pic
box.a "box"
circle at a.ne
oval .nw at a.se
arrow.b from last.e 1cm right
text "end" 1cm right last arrow
```

The first relative component determines direction, `circle 1cm right 1cm down` will be horizontal, and `oval 1cm down` will be vertical.

A number without a unit is in pixels. `set unit cm` changes that for the statements after it.

## Movement

The `move` command moves the current position to a new location. From current position is implied.

```pic
box.a "A"
move                    # default length in the current direction
flow 1cm                # 1cm in the current direction
move 1cm right          # 1cm to the right
move to a.s             # to the south edge of the box
move to a.s 1cm down    # to 1cm below the south edge of the box
```

### Containers

A `group` contains other shapes, and is placed like any other shape. Its size is determined by the content:

```pic
box.a "A"
group "Title" pd 8 color black 1cm right from a.e {
  box "B"
  box "C"
}
```

A `group` has no border without `color`. `fill` is its background, and `text` the color of its title:

![Groups with a background](tests/snapshots/diagram-group_background.png)

### Sizes

The default sizes are the same as in [Pikchr](https://pikchr.org/home/doc/trunk/doc/userman.md):

| Shape     | Size                                           |
|-----------|------------------------------------------------|
| box       | 0.75" wide by 0.5" high                        |
| cylinder  | 0.75" wide by 0.5" high, 0.075" radius         |
| ellipse   | 0.75" wide by 0.5" high                        |
| oval      | 1" wide by 0.5" high                           |
| diamond   | 1" wide by 0.75" high                          |
| file      | 0.5" wide by 0.75" high, 0.15" fold (`radius`) |
| circle    | 0.5" diameter                                  |
| arc       | 0.25" radius                                   |
| line      | 0.5" long                                      |
| arrow     | 0.5" long                                      |
| move      | 0.5" long                                      |

A `diamond`, `ellipse` and `oval` have no `radius`, so there it is an error.

`set` changes the defaults of a closed shape for the statements after it. It accepts `width`, `height`, `radius`, `padding`, `space`, `color`, `fill`, `text`, a thickness, `dashed` and `dotted`. A `circle` takes its size from `height`, otherwise `width`, otherwise `radius`.

`set line` changes the `length`, `color`, thickness and style of every `line`, `sline`, `arrow`, `arc` and `path`. `set arrow` only changes arrows:

```pic
set oval wd 2cm ht 1cm color blue fill blue
set line ln 1cm thick
set arrow color red
oval "start"
arrow
oval "middle"
line
oval "end"
```

![Defaults](tests/snapshots/diagram-set_defaults.png)

An inch is 144 pixels, and text is 16 pixels high. That is the same as `set font 8pt`, because a point is 2 pixels. Lines of text are 20 pixels apart, and that distance grows with the size of the font.

`bold`, `italic`, `mono`, `big` and `small` change the string before them. `big big` and `small small` go one step further:

```pic
box "Title" bold "subtitle" small italic
arrow ln 3cm "fast" bold "mostly" small
box "code" mono "LARGE" big big fit
```

![Text styles](tests/snapshots/diagram-text_styles.png)

Text wraps inside a closed shape, and makes it higher when needed. `fit` makes the shape as large as its text instead. Together with a width, the text wraps and only the height fits:

```pic
box "Fits a long line of text" fit
box "Wraps in the given width" wd 1in fit
```

![Shapes that fit their text](tests/snapshots/units-shapes_fit.png)

Lines are 2 pixels thick, `thin` is 1 pixel, `thick` 3, `thicker` 4 and `thickest` 6. `thickness` takes a size, like `thickness 5px` or `thickness 1mm`, and rounds it to whole pixels to keep the edges sharp. Arrowheads grow with the thickness of the line.

### Colors

The named colors come from [Excalidraw](https://excalidraw.com). `fill` uses a lighter shade than `color` and `text`, so the same name works for all three:

```pic
box "red" color red fill red text red thick
```

![Named colors](tests/snapshots/colors-palette.png)

`grey`, `dgrey` and `lgrey` also work. All three accept hex values too, such as `color #645590 fill #E0DDE9 text #645590`. A hex value is used as it is, so `fill` does not make it lighter.

For a `text` statement, `color` is the color of the letters and `fill` the background, as in `text "Note" color red fill yellow`.

### Alignment

The position of captions on lines and arrows is determined by the alignment suffix, like `above` and `below` for horizontal lines.

![Above and below](tests/snapshots/align-above_below.png)

For vertical lines the alignment is `left` and `right`. Without a suffix the caption is just above the center, and `center` puts it on the line.

![Left and right](tests/snapshots/align-left_right.png)

With more than one caption, the first one without a suffix goes above the center and the others below it. When a caption is already above, they all go below. Captions in the same place become lines of text:

```pic
line "first" "second"
line "two lines" above "above" above "below" below
```

![Multiple captions](tests/snapshots/align-multiple_captions.png)

On a line with corners, captions for the center go to the segment that is halfway its length. When that segment is vertical, the first caption goes to the right of it and the others to the left. Suffixes like `above` and `left` are for the sides of the whole line:

![Captions on lines with corners](tests/snapshots/align-corners.png)

### Edges

The edges of a block object can be identified in three ways, each offering more granularity:
- 8 compass points `n`, `ne`, `e`, `se`, `s`, `sw`, `w`, and `nw`
- 12 clock hours `1:` - `12:`
- 360 degree angles `0` - `360`

In combination with the block `id`, they indicate exact positions on the block's edge:

```pic
box.a "A"
dot at a.ne
dot at a.1:
dot at a.200
```

The compass points `n`, `e`, `s` and `w` are the midpoints of the sides, and `nw`, `ne`, `se` and `sw` the corners. `c` is the center.

![Degree angles](tests/snapshots/edges-all_edges.png)

Edges are always on the outline of the shape, also at round corners and at the fold of a `file`:

![Edges on the outline](tests/snapshots/edges-outline_edges.png)

For a `diamond`, `ne` is the middle of the side at the top right:

![Diamonds](tests/snapshots/diagram-diamonds.png)

Clock hours give you 12 positions on the edge of a block, and might be more natural. The `:` suffix is used to distinguish them from degree angles. Degree angles divide the edge in 360 parts, with 0 pointing up.

## Diagram

1. ~Render all rectangles~
2. ~Wrap the text in a rectangle~
3. ~Save primitive bounds in AST on parsing first pass~
4. ~Onderscheid tussen `rect` en `used`, met eventueel een transform bij het renderen~
5. ~Helper functies in Diagram type~
6. ~Positioneren met `@nw 1cm from left.ne`~
7. ~Unit string in Distance vervangen door enum~
8. ~Hele voorgaande layout beschikbaar~
9. ~Lijn trekken van `now` naar `future`~
10. ~Lijn met pijlpunt~
11. ~Move met meerdere offsets~
12. ~Tekst centreren in een rechthoek~
13. ~dot at edge~
14. ~Automatisch topleft bepalen~
15. ~Renderer uitsplitsen~
16. ~Index als type met #last~
17. ~Circle shape~
18. ~Ellipse shape~
19. ~Cylinder shape~
20. ~Oval shape~
21. ~Units met decimalen~

22. File shape
23. Tekstgrootte zonder canvas bepalen
24. Arc
25. Automatisch grootte bepalen
26. `arrow` met offset
27. `nnw` en uren op de klok, met horizontal en vertical
28. Richting binnen container, zoals flex

De topleft wordt het nieuwe centrum voor een rechter rij, waardoor er overlap ontstaat. De oplossing is om de container te positioneren nadat de inhoud is bepaald en de grootte bekend is.

Daarvoor moet de inhoud van de container relatief gepositioneerd worden.

Dat heeft wel gevolgen voor lookups, omdat de positie niet meer absoluut bekend is.

Een tweede pass lost het probleem niet op, omdat hier element relatief geplaatst kunnen zijn die weer gevolgen hebben voor andere elementen.

Een tweede pass kan werken als alleen wordt verwezen naar items die al hun absolute positie hebben.

Het makkelijkste is misschien om top alignment te houden.

`.nw 1cm right 2cm down from left.ne`
`.nw=left.ne 1cr 2cd`

## pest

* https://docs.rs/pest/latest/pest/
* https://pest.rs/book/intro.html
* https://github.com/pest-parser/pest

https://blog.logrocket.com/understanding-rust-option-results-enums/

```
box.left "This goes to the left hand side"
box.right "While this goes to the right hand side" @nw 2cm right 2cm up from left.ne

box.now "Now" {
  box.step3 "What do we need to start doing now"
}
box.future "March" {
  box.step1 "Imagine it is four months into the future"
  box.step2 "What would you like to write about the past period"
  box.note "IMPORTANT: write in past tense"
}
line from now.n end future.n

balloon
list
```

## Setup

```sh
cargo add skia-safe --features metal
```

## Drawing

How to [draw an arrow](https://stackoverflow.com/questions/72714333/flutter-how-do-i-make-arrow-lines-with-canvas) with
Rust [trigonometry](https://rust-lang-nursery.github.io/rust-cookbook/science/mathematics/trigonometry.html).

### Timeline

https://speakerdeck.com/nihonbuson/agile-testinghaxin-siigai-nian-nanoka-pin-zhi-bao-zheng-noli-shi-wota-maetekao-eru-number-scrumniigata?slide=28
