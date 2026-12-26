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

- No window interface yet. Only the skirt is drafted with its construction.
- Bindings follow boundary names. An edit that renames or removes a boundary drops its binding.
- A piece in a linked mirrored pair may be bound on one side only.
- Curve handles that grow differently from each other are approximated in sizes other than the
  base, because a curve rule moves both by the same amount.
- Internal lines that end on a bound curve follow its approximation; when that leaves them off
  the curve, the change is refused.
- Versions without this field cannot open a file that has it.

Code: `src/garment/construction/`; tests: `src/garment/construction/tests.rs`.
