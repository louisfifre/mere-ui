# Glossary

The project's words, each confirmed with the maintainer. Name things this way in code, docs, prompts and conversation.

- **bar**: the strip across the very top of the launcher's window, in place of the system's title bar: the pack icon, the tools, the selected tool's tabs, and the window buttons (minimise, maximise, close). Not the strip, which belongs to the preview page. Rejected: title bar, header, toolbar.
- **tool**: one of the two things the bar switches between, **Home** (the profiles and the dev server) and **World preview**. Rejected: mode, app, page.
- **view**: one way of showing the world: Biomes, Flat, Relief, Temperature, Structures, Section. Rejected: mode, layer.
- **strip**: the row of view tabs at the top of the world preview page; inside the launcher these tabs are drawn in the bar instead. Rejected: tab bar, toolbar.
- **tab**: an option of the strip or of the bar that stays pressed while it is chosen.
- **More**: the last tab of the bar's views when the window lacks room; it opens a list of the views that no longer fit (the greyed ones shown disabled). Not a menu of the bar's other things. Rejected: overflow menu, ellipsis menu.
- **give way**: what the bar does when it lacks room: it drops parts in a set order, worked out from measured widths: in Home the account, then the word MINECRAFT; in the world preview the greyed views, then the other views, then the tools stop being centred and sit left, then 2D and 3D go into More. It is not a breakpoint: nothing is fixed at a number of pixels.
- **panel**: the left side (settings) or the right side (figures, history, list) of the world preview, each as wide as its content wants (or as dragged), beside the stage or, when the window is narrow, stacked under it; the bar's two icon actions open and close them. Rejected: column, sidebar.
- **grip**: the invisible zone in the gap between a panel and the stage that a drag resizes the panel from; a 1 px line shows on hover, in the text colour while dragging, and a double-click gives the panel back its natural width. Rejected: handle, splitter.
- **stage**: the centre of the world preview, where the view is drawn (2D map, 3D, or cut); it scales with the window by one continuous rule. Rejected: canvas, viewport, map slot.
- **map**: the 2D view from above, drawn in the stage. Not the 3D view, not the cut.
- **cut**: one vertical slice of the world, drawn by the Section view. Rejected: section (the view's name, not the slice), slice.
- **probe**: the line under the stage that describes the point under the pointer. Rejected: caption, tooltip.
- **band**: one range of heights in the relief's key ("63 to 100"). Rejected: level, range.
- **figures**: the numbers at the top of the right panel (Flat land, Sea, Highest peak…). Rejected: stats, metrics.
- **history**: the small trend lines of the runs before, under the figures.
- **run**: one generation started by Generate preview, with its progress and its stop. Rejected: job, build.
- **out folder**: the folder a run produces and the preview reads (named by `--data`, or by the `PREVIEW_DATA_DIR` environment variable). Rejected: data dir.
- **export**: what the Export link writes: the pictures and `export.json`.
- **fold**: a section of a panel that opens and closes (WORLD, SETTINGS…). Rejected: accordion, collapsible.
- **breakpoint**: a window width at which the layout changes form. Kept as few as possible: none in the world preview, at most one in the launcher's Home.
- **shot**: a PNG rendered offscreen, the same frame the window shows. Rejected: screenshot, capture.
- **PLACEHOLDER**: a provisional value shown until the real one exists, always marked as such in the handoff.
- **menu**: the container of an open list: a trigger (a line with a chevron, or a strip tab) opens, above or under it, a framed box that holds groups of rows. The menu brings the frame and the fill; its groups and rows have none. Confirmed by the maintainer on 2026-11-23 (the trigger and the groups are words chosen by the session, below). Rejected: dropdown.
- **single selector**: the round mark of one choice among several, a dot when it is selected; it is never alone, always one among others. It is the mark alone, without its label. Confirmed by the maintainer on 2026-11-23. Rejected: radio, radio button.
- **multiple selector**: the square mark of one of several choices that can be taken together, a check when it is selected. It is the mark alone, without its label. Confirmed by the maintainer on 2026-11-23.
- **selection row**: a row of a menu that selects: a selector facing its label, with a muted detail line under the label or not. Confirmed by the maintainer on 2026-11-23.
- **action row**: a row of a menu that runs something ("Browse…"), with no selector; its text lines up with the labels. Confirmed by the maintainer on 2026-11-23.

## Words chosen by the session

Words the atomic rebuild of the kit introduced. The maintainer left their choice to the rebuilding session on 2026-11-23; each is chosen by the session and applied in the code, and `docs/naming.md` gives the usual name beside it.

- **action**: what runs something when pressed (Generate preview, Browse…, the stop square), in any look; named apart from an option, which selects something. Chosen by the session. Rejected: button (a physical object).

- **trigger**: what opens a menu: a line with a chevron (the select's look) or a strip tab with a chevron (More). Chosen by the session. Rejected: button, opener.
- **group**: rows stacked with no frame and no fill, placeable anywhere (a menu's list, a panel); a group that follows another is parted from it by a thin separator, which the group places itself. Chosen by the session. Rejected: section (a panel's fold is one).
- **titled group**: a group with a title in capitals and a separator under it, the panel's group of settings; parted from the group before by space, not by a separator. Chosen by the session.
- **immediate-selection row**: a row that applies its choice as soon as it is pressed, with no selector and nothing to validate after; the selected one is lit as under the pointer and marked by an indicator bar on its side. The select's options and More's rows are these. Chosen by the session. Rejected: option, menu item.
- **indicator**: the small bar on the side of the selected immediate-selection row. Chosen by the session.
- **rule**: the one 1 px line of the kit, of two kinds: a section rule (edge colour) opens a panel's section, a separator (line colour) parts things inside one. Chosen by the session. Rejected: divider, hairline (kept for the drawing itself).
- **value row**: a panel's setting: a label with its help mark, an optional note, and the control at the right, every row's control in one column. Chosen by the session. Rejected: setting row, field row.
- **stage template**: the page's layout: the stage in the centre and up to two panels, beside it with a grip in each gap or stacked under it. Chosen by the session. Rejected: layout, shell.

## Words of the layers

Words the split of `mere-base` rests on (2026-12-01). They come from the maintainer's words of that night (layers, 2D drawing apart from 3D, components and their library, frameworks later) and from the words the code already used (the platform contract, the backend). Proposed by the splitting session and not yet confirmed; the crate names may change, the words stay.

- **kit**: this repository, every crate of it together. Not the component library, which is one of its crates.
- **layer**: one crate of the kit with one job, that a library or an application takes alone, with only the layers under it. The layers are `mere-math`, `mere-log`, `mere-draw`, `mere-mesh`, `mere-app`, `mere-layout`, `mere-ui`, and a backend; `docs/layers.md` maps them. Proposed. Rejected: module (a part of one crate), brick (the same thing in conversation; the code says layer).
- **drawing**: the 2D layer, `mere-draw`: a list of flat commands (fill, frame, text, clip, image, disc, ring, polyline, shape) in device-independent pixels, which a backend paints in order over what is already there. It knows nothing of components or of 3D. Proposed. Rejected: canvas (the stage is the page's), graphics, render.
- **mesh**: the 3D layer, `mere-mesh`: triangles in space uploaded once and drawn by id, seen through a camera's matrix, with a material (an image or a flat translucent colour), and the orbit camera. Proposed. Rejected: model, scene (what an application builds from meshes).
- **component**: one piece of the interface made from the tokens, at any level of the kit's design (atom, molecule, organism, template): an action, a selector, a selection row, a menu, the stage template. It places itself with the layout and shows itself as drawing commands. Proposed. Rejected: widget (the code's older word, still in `demos/widgets`), control (one kind of component, the ones a person acts on).
- **component library**: the crate `mere-ui`: every component, the tokens and themes they take, and the immediate-mode core under them (ids, pointer, keys, focus). It draws only through the drawing layer; 3D is drawn by the application into a rect the library gives it (the stage, a canvas). Proposed. Rejected: toolkit (the kit is the repository), UI framework.
- **contract**: what an application and a backend agree on, the layer `mere-app`: the `App` trait the application implements, the `Gfx` trait the backend implements, the events the backend sends and the requests the application makes (window, cursor, clipboard, child processes). Named the platform contract in the code. Proposed. Rejected: API, platform layer.
- **backend**: the one layer that speaks to a system and implements the contract there: `mere-win32` for Windows; a Linux backend would be one sibling crate. It is the only crate that names a system. Proposed. Rejected: platform, driver, port.
- **framework**: a library, not built yet, that will sit on several layers to mix 3D, drawing and components for one kind of program (a screensaver's scenes, a system's shell). Proposed, from the maintainer's word. Rejected: engine.

## Words of the screensaver

Words the pure core of the screensaver introduces (`demos/screensaver`, 2026-12-01). They come from the maintainer's words of that night ("pixel, caractère, code", thin fluids that pass and fade, small pixels that spread from one side until all is black). Proposed by the building session and not yet confirmed.

- **screensaver**: the maintainer's own idle picture, a window of ours over the desktop: an entry, then a scene, until the first move. Not the system's `.scr`. Proposed.
- **cell**: one place of the screensaver's grid, a square of the display that holds one glyph or nothing and one grey level. A cell is sharp by nature: fineness comes from the choice of glyph and grey, never from blur. Proposed. Rejected: pixel (a cell is many pixels), tile.
- **grid**: every cell of one display, columns by rows, at one cell size. Proposed.
- **frame**: what the grid holds at one time, computed from a seed, the parameters and that time alone, so that the same inputs give the same frame. Not the window's own frame (its border, `mere-win32`'s `Frame`). Proposed. Rejected: image, picture.
- **seed**: the number every random choice of the screensaver is drawn from, so that a frame can be computed again. Proposed.
- **entry**: how the screensaver arrives over the desktop: the front reaches grains one after another, from a line on one side (and, for some seeds, later lines on other sides), at speeds that change from place to place, and each grain goes down its ramp to black, until the whole display is black. It lives on grains, not on cells. Proposed. Rejected: transition, intro.
- **grain**: one square of the entry, a few device pixels wide (2 by default, 1 to 4), much finer than a cell and independent of it. Proposed, from the maintainer's "small pixels". Rejected: pixel (a grain can be several), cell (the scene's square).
- **arrival map**: the time at which each grain turns, one value per grain, computed once per display; a window compares it with its clock to draw the entry. Proposed. Rejected: mask (it holds times, not a shape).
- **front**: the line where the entry reaches new grains; a grain the front reaches starts its ramp, opaque at once in the grey look, still rising in the black look. Proposed. Rejected: edge.
- **shade**: what one grain shows over the desktop, an opacity of black and a grey (`desktop x (1 - alpha) + grey x alpha`); a pure function of its arrival, its place value, its dither spot and the clock. Proposed, 2026-12-01. Rejected: level (said of a grey alone), colour.
- **ramp**: a grain's way from the front to black over the ramp's time, along its bend: in the grey look opaque, its grey falling from the peak grey to 0; in the black look its opacity rising to 1. Dithered if the look says so. Proposed, 2026-12-01. Rejected: fade (said of the scene), decay.
- **bend**: the shape of a ramp: the grey is peak x (1 - x)^bend, or the opacity 1 - (1 - from) x (1 - x)^bend in the black look; 0 holds then drops, 1 goes straight, 2 comes fast then leaves a long slow tail. Proposed, 2026-12-01. Rejected: curve (too general), gamma (says something else on a display).
- **place value**: a number from 0 to 1 per grain, smooth over a few hundred pixels, that lets the ramp's time change from place to place; the second thing a window uploads with the arrival map. Proposed, 2026-12-01.
- **dither**: the spreading of a few levels (of grey in the grey look, of opacity in the black look) over neighbouring grains by a fixed 4 x 4 pattern of thresholds (ordered dither, Bayer), so that the band reads as a texture of grains. Proposed, 2026-12-01. Rejected: noise (random, not ordered).
- **veil**: black at a rising opacity over the desktop ahead of the front, so that the desktop dims before it goes. In the black look it is the early part of a grain's one curve, which the ramp goes on from, not a layer of its own. Proposed, 2026-12-01. Rejected: shadow.
- **grey look**: the entry's look of the first round: the front turns a grain to an opaque grey that falls to black. It can lighten a dark desktop at the front. Proposed, 2026-12-01.
- **black look**: the entry's look where each grain is black at one opacity that rises from 0 (the desktop itself) to 1 with no step, the veil being its start. Only black at a rising opacity is sure never to lighten a desktop the window cannot read. Proposed, 2026-12-01. Rejected: fade (said of the scene).
- **passage grey**: in the black look, a grey a grain passes through on its way, highest at half opacity and 0 at both ends; it can lighten a desktop darker than it. Proposed, 2026-12-01.
- **one-bit**: a black look dithered in one level, where each grain is either the desktop or black; only the density grows. Proposed, 2026-12-01. Rejected: binary.
- **density**: the share of black grains in a 4 x 4 block of the dither, what the eye reads of a one-bit entry as an opacity. Proposed, 2026-12-01.
- **lead**: the time from the start of the entry to the front of the first grains, the veil's reach, so that the veil too starts from the desktop. Not the veil itself. Proposed, 2026-12-01.
- **step** (of the entry): a change of a grain's shade so large from one frame to the next that it reads as a jump, such as the desktop to an opaque grey at the front; the black look has none. Proposed, 2026-12-01. Rejected: jump.
- **range** (of a parameter): a pair `_min` and `_max` from which each seed draws one value, so that no two starts of the entry fill the screen the same way while one seed always gives the same entry. Proposed, 2026-12-01.
- **stand-in desktop**: the false desktop a page draws under the entry, light or dark, since a window cannot read the real one. Proposed, 2026-12-01. Rejected: fake desktop, wallpaper.
- **covered**: said of a grain the entry has reached; an uncovered grain lets the desktop show through. Proposed.
- **hand-over**: the moments after the entry, while the scene fades in over the black. Proposed. Rejected: transition.
- **scene**: what the screensaver shows once the entry is over: things in a light 3D space, seen by a camera that never moves, written into the grid as glyphs. Proposed. Rejected: effect, animation.
- **flow**: one thin line that passes through a scene's space and fades: a head that moves along a wavy way and a trail behind it, born, seen for some seconds, then gone. Proposed. Rejected: particle (a point, and the blur of the reference screensaver), fluid (the maintainer's image, not the thing).
- **trail**: the part of a flow behind its head, dimmer towards its end, drawn with glyphs that follow its direction. Proposed. Rejected: tail.
- **shoal**: flows that travel together, sharing one way and one timing, each a little apart and a little behind the first. Proposed. Rejected: group (too general), swarm.
- **variant**: a named set of parameter changes from the reference, made to answer one question about the look. A scene variant changes the scene; an entry variant changes only the entry's look, never when a grain is reached. Proposed. Rejected: preset, theme.
- **reference**: the scene variant that changes nothing, against which the others are compared. The entry's defaults are still its first look, but since the second round no entry variant names them. Proposed.
- **board**: one small self-contained page that shows variants side by side, sized for a phone, so that the maintainer can compare them: the scene board shows every scene variant, the entry board every entry variant with three seeds, on a light and a dark stand-in desktop. Not the full-screen preview. Proposed. Rejected: gallery, dashboard.
