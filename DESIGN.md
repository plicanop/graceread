# GraceRead · Paper / Ink / Glass

This contract applies to headquarters, publications, Kept and the desktop overlay. It implements [F06](PROJECT.md#f06--headquarters), [F13](PROJECT.md#f13--paper-ink-and-glass) and [D-009](DECISIONS.md#d-009--use-the-paper-ink-and-glass-design-language). Use [the shared CSS tokens](src/styles/tokens.css) for every surface, including SVG and interactive figures.

## Materials and geometry

| Material | Required treatment |
| --- | --- |
| **Paper** | Solid warm archival off-white under prose, figures, equations and the overlay’s expanded reading area. Give ideas room through deliberate whitespace. Plates, cards, figure frames and structural containers have **0px** corners. |
| **Ink** | Set titles and prose in geometric editorial sans. Use a dedicated math stack for notation and restrained monospace for metadata and citations. Draw **1px** hairlines. Reserve a single sparse accent for meaning. Pair colour with labels, line styles or shape. Keep contrast readable and keyboard focus clearly visible. |
| **Glass** | Use precision-cut, lightly translucent frost with crisp edges on floating tools, the top-centre capsule and the overlay frame. Keep controls compact. All curved actions and the capsule use **9999px** full pills. Keep glass out of the reading layer. |

## Headquarters and silence at rest

**On the Desk** holds active reading and real composition in progress. **The Archive** sits below. The top-centre capsule switches Desk/Library and Kept, opens settings and expands in place for **+ Add**, optional intention and the reading choice. Accept a file drop anywhere. Only during a drag, recede the canvas and show the inset hairline and drop prompt.

At rest a plate shows its title, artwork and a 1px progress rule only for started works. Use typography alone before composition. Draw verified document structure in SVG for finished plates. Kept cards pair a title with the captured detail.

Reveal authors, year, format, progress or beat and quick actions **only on hover or keyboard focus**. Apply the same rule to Kept origin, timestamp and context. Keep the reveal open while focus moves between actions. Every action must work by keyboard.

## Motion communicates state

| Change | Required behaviour |
| --- | --- |
| Metadata | Reveal in **140–160 ms** (default 150 ms), dismiss in **about 100 ms**. Animate only transform and opacity. |
| Capsule | Interruptible, critically damped spring with zero bounce. Retarget from the current position. |
| Plate to edition | Carry the plate drawing into the opening blueprint in **300–350 ms**. |
| Live blueprint | Advance SVG strokes only as real discoveries arrive. Distinguish provisional links from verified ones. |
| Reduced motion | Replace spatial motion, springs and stroke drawing with **120 ms opacity crossfades**. Preserve every state and focus cue. |

## Banned Patterns

- [ ] No generic dashboards, sidebars, standalone Chat tabs, permanent dropzones or physical bookshelves.
- [ ] No fake book covers, generated raster posters or invented blueprint geometry.
- [ ] No `rounded-xl` cards, intermediate radii, oversized controls or bloated padding.
- [ ] No decorative gradients, glows, heavy shadows, glossy glass or optical distortion.
- [ ] No idle loops, staggered entrances, decorative scroll fades or bouncing transitions.
