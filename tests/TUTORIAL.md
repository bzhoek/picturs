https://pikchr.org/home/doc/trunk/doc/userman.md

## Size

The size of the canvas is derived automatically from the bounds of all the shapes on it, plus the `inset`. You can also force the canvas to a certain size with the `canvas` directive. 

```pic
canvas 0.75x0.5in
grid
```

![](snapshots/placement-sized.png)

The `grid` directive divides the canvas in cells relative from the `inset`. It will be omitted from further examples.

## Placement

The origin for each shape is its center. 

![](snapshots/placement-grid_center.png)

When you add more shapes, they continue in a `flow` direction. The default flows right from the `center` of the last shape.

```pic
line
box "box"
arrow
```

![](snapshots/flow-flow_default_is_right.png)

### Shapes


![](snapshots/placement-closed_shapes.png)


### Captions

Captions are also centered. Both in closed and open shapes. For open shapes the default is `above` the center.

```pic
line "line"
box "Hello," "World!"
arrow "arrow"
```
![](snapshots/placement-captions_multiple.png)
