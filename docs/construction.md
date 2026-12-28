# Construction: variables and drafting steps (prototype)

A garment can carry a `construction` beside its panels: named variables, drafting steps built
from them, and bindings that say which contour points follow which steps. The panels stay the
garment. Everything that edits, sews, grades or simulates them works as before.

## How a change reaches the pieces

When a variable changes, a bound point moves by the difference between the new and the old
construction. It is not set to the constructed position. A piece nobody edited lands on the new
draft; a piece edited by hand keeps its edits on top. Points that are not bound move between
their bound neighbours, as proportional grade points do.

The movement is the grading's, so holes, internal lines, notches, graphics, trims, pins and
steam follow the outline. Seams keep whether they may ease: a change that leaves two sewn sides
unequal is refused.

- `SetConstruction` sets or removes the construction. Binding a drawn piece does not move it.
- `SetVariables` gives variables new expressions.

Both are one undo step, and both are offered to the agent's `edit` tool.

## Garments that keep one

The skirt, T-shirt, trousers, dress and shirt with set-in sleeves of `presets` are drafted with
their construction by `construction::blocks`: from the drafting windows (T-shirt, skirt,
trousers), and by `draft_garment`. The variables carry the limits their drafts have, for example
a waist no wider than the hip. The steps run from a line that stays put (the centre line, or the
crotch point of trousers), so a piece grows away from where it is placed around the body.

A garment worn over another brings its variables along. When one of its names is taken, all of
them get the garment's word in front: `t_shirt_hip`.

## The Garment variables panel

**Window > Garment variables** lists the variables by role: measurements, wearing ease, style
values and calculated ones. Each takes a value or a formula; a formula shows what it comes to. While something typed
is not applied yet:

- the board shows the outline it gives, dashed over the pieces that would move;
- the panel lists the seams whose sides would no longer match, with both lengths, and Apply is
  off;
- an expression that cannot be worked out, or a value outside its limits, says why.

Apply is one undo step. Applying also compiles the garment, so it can still refuse what the
preview does not check, such as an outline that crosses itself.

## Expressions

`74`, `740 mm`, `(hip + ease)/4 + 1`, `angle(A, B) + 90deg`, `dist(A, B)/3`, `len(cap)`.

- Units: `mm`, `cm`, `m`, `in`, `deg`, `°`. A number without one takes the construction's unit
  beside a length, and degrees beside an angle. Adding a length to an angle is an error.
- Functions: `min`, `max`, `clamp`, `abs`, `sqrt`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`;
  and of steps `dist`, `angle`, `x`, `y`, `len`.
- The decimal sign is a point in every language.

## Steps

Point, offset, polar, along, foot, cross, mirror, curve, and solve. A solve finds the length for
which a value reaches a goal, for example the cap height at which the cap is as long as the
armhole. The order of the list does not matter; steps that need each other are reported with the
way round.

## Sizes

`sizes` gives variables other values per size. The growth of every bound point is written as an
ordinary grade rule, so DXF and `.rul` export do not change.

## Command line

```bash
cloth-template parametric-skirt skirt.json
cloth-template variables skirt.json
cloth-template set-variables skirt.json wider.json waist=84 "hip=waist*1.3"
```

## Limits

- Steps and bindings cannot be edited in the window, only variables. Variables per size are set
  with `SetConstruction`.
- The bundled T-shirt and dress, garments from `garment_spec` and imported patterns have no
  construction.
- The 3D arrangement is not drafted again: a sleeve keeps the wrap it started with.
- A point added by hand between two bound points follows by its share of the outline's length as it
  is then. Changing a variable and changing it back returns such a point to within 0.1 mm in the
  tests, not exactly. Points of the draft return exactly.
- Expression errors are in English in every language.
- Bindings follow boundary names. An edit that renames or removes a boundary drops its binding.
- A piece in a linked mirrored pair may be bound on one side only.
- Curve handles that grow differently from each other are approximated in sizes other than the
  base, because a curve rule moves both by the same amount.
- Internal lines that end on a bound curve follow its approximation; when that leaves them off
  the curve, the change is refused.
- Versions without this field cannot open a file that has it.

Code: `src/garment/construction/`; tests: `src/garment/construction/tests.rs`.
Panel: `src/atelier/variables_ui.rs`.
