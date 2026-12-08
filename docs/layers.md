# The layers of the kit

The kit is cut into layers so that a library or an application takes only what it needs: a graph takes drawing without 3D, a tool with no window takes math and the log alone. Each layer is one crate with one job, and depends only on layers under it. The words are defined in `GLOSSARY.md` (layer, drawing, mesh, component, component library, contract, backend, framework). The crate names may still change; this map changes with them.

## The stack

Row 0 is the bottom; a layer takes only from rows under it, and the next table says which.

| Row | Layers |
| --- | --- |
| 6 | applications (`outpost-tools`), and frameworks later |
| 5 | `mere-ui` (component library), `mere-win32` (backend) |
| 4 | `mere-app` (contract) |
| 3 | `mere-mesh` (3D) |
| 2 | `mere-draw` (2D drawing), `mere-layout`, `mere-measure` (sensor readings) |
| 1 | `mere-log`, which writes its file's lines with `mere-json` and their time with `mere-time` |
| 0 | `mere-math`, `mere-time`, `mere-json`, `mere-grid`, `mere-words`, and `mere-png` apart, for picture tests |

## Each layer

| Crate | Its one job | Depends on | Never enters it |
| --- | --- | --- | --- |
| `mere-math` | The plain values every layer takes: `Vec2`, `Vec3`, `Rect`, `Mat4` (perspective, look-at) and `Color`. | nothing | Anything that draws, any state, any system. |
| `mere-time` | Civil dates from Unix milliseconds: `Utc`, a fixed `Offset` given by the caller, weekdays, ISO 8601 and RFC 5322 written and read. | nothing | Reading the clock, a time-zone database, leap seconds, any system. |
| `mere-json` | JSON (RFC 8259) over a plain `Value` tree: the reader (`parse`, failing with `ParseError { what, byte }`), the writer (`write`, `write_pretty`, `write_into`; a whole number up to 2^53 written as an integer, else the shortest text that reads back to the same bits, a non-finite value as `null`), and `Encode`/`Decode` written by hand with `field` and `field_or`, a `DecodeError` naming its path (`$.places[2].name: expected a string`). | nothing | Derive macros, streaming, an integer beyond 2^53 (an application writes it as a decimal string), any system. |
| `mere-grid` | A rectangular grid of values addressed by row and column, with the orthogonal neighbours of a cell. | nothing | What a value means, drawing, any system. |
| `mere-words` | Interface words under stable keys, in English and French: `Lang`, `Word` (`text`, `fill` with `{name}` arguments, `count` with `singular|plural` forms), `words!` declaring a catalog and its `ALL`, `check` for its completeness, the process's language set once at start. | nothing | Number and date formatting by language, the system's language, any system. |
| `mere-log` | The one hub every runtime observation goes through: owned `Record`s (Unix milliseconds, level, source, a message already formatted with the profile folder masked as `~`), a bounded queue to one worker thread that calls every sink in order (`emit` never waits, a full queue counts the lost records and says how many), `flush` and `flush_on_drop`, a panic hook, `stderr_sink`, the rotating JSON Lines file (`jsonl_sink`), `observe!`; `Hub::with_clock` for tests. | `mere-time`, `mere-json` | A sink tied to one program or one system; structured fields (later); any layer above row 0. |
| `mere-draw` | 2D drawing as plain data: `DrawList` of `Cmd` (fill, frame, text, clip, image, disc, ring, polyline, shape), `Weight`, and `ImageId`, the handle of an uploaded image, and the crisp polyline built from fills (`crisp_polyline`, `crisp_cells`). | `mere-math` | 3D, components, layout, how a system paints. |
| `mere-mesh` | 3D: `Vertex`, `MeshId`, `Material` (an image or a flat translucent colour) and the orbit camera `Orbit`. | `mere-math`, `mere-draw` (for `ImageId` in `Material::Image`) | Components, the window, a shader of a system. |
| `mere-app` | The contract between an application and a backend: `App`, `Gfx`, `Event` and the input types (`Key`, `Mods`, `Button`, `Ime`), the own frame's `Hit`, `Edge`, `Cursor`, `WindowRequest`, `Clipboard`, and `Launcher` (child processes, a folder shown or asked for). | `mere-math`, `mere-draw`, `mere-mesh` | Any system's name or code: a backend implements it. |
| `mere-layout` | Pure layout: reduced flex and grid, absolute boxes, overflow, measured leaves, a debug dump. | `mere-math`, `mere-log` | Drawing, input, components. |
| `mere-ui` | The component library: tokens and themes, the immediate-mode core (ids, pointer, keys, focus) and every component. | `mere-math`, `mere-log`, `mere-draw`, `mere-app`, `mere-layout` | 3D (an application draws it into the rect the library gives), any system. |
| `mere-win32` | The Windows backend: the window and its own frame, Direct3D 11 for meshes, Direct2D and DirectWrite for drawing, offscreen pictures, the system's settings, the input method, the clipboard, the launcher, the integer scale (`Frame::pixel`), the overlay window. The only crate that names Windows and the only one with a third-party crate (`windows`). | `mere-math`, `mere-log`, `mere-draw`, `mere-mesh`, `mere-app` (and `mere-ui`, `mere-png` for its tests) | Components, layout, application logic. |
| `mere-measure` | Sensor readings as one uniform list (`Reading`, `Kind` and its unit, the `Source` trait), read from LibreHardwareMonitor or a recorded trace. | `mere-json`, `mere-log` | Drawing, windows, any system's API (its only I/O is a TCP socket and files). |
| `mere-png` | A PNG writer and a reader for the files it writes, for picture tests. | nothing | Any other layer. |

`mere-base` held the first five layers in one crate until 0.17.0; at 0.18.0 it only re-exported them, while applications moved their imports, and it was removed at 0.19.0.

## What each layer misses for the screensaver

The screensaver is a window of ours, not a `.scr` (the maintainer's decision of 2026-12-01): character scenes in a light 3D shown as characters, thin fluids that pass and fade, an entry that comes over a transparent window and spreads from one side, and a return at the first move. This list is written, not built; what is uncertain says so.

- `mere-math`: nothing for the projection (`Mat4` perspective and look-at exist). A small seeded random source for the entry's starting side and its uneven speeds, if the scene is to stay a pure function of time that a picture can check (interpretation).
- `mere-log`: nothing.
- `mere-draw`: a path for thousands of characters a frame. Today one text command is one DirectWrite call; one string per row would cut the calls, a glyph atlas drawn as instanced quads would be faster but needs a third shader, which reopens R13 of `docs/design.md`. None of the three is measured; the choice is the maintainer's.
- `mere-mesh`: nothing required. The scene's points and lines can be moved on the processor, projected with `Mat4` and written into a grid of character cells, with no mesh pipeline (interpretation).
- `mere-app`: a way for the application to ask for a hidden cursor (`Cursor` has no hidden shape), and for a window of the saver's kind (borderless, topmost, every display, transparent, not activated); the application can already end itself on any input from the events it gets.
- `mere-win32`: that window kind (today only the overlapped window with its own frame), per-pixel transparency (the swap chain ignores alpha), the hidden cursor, and how the window is kept ready and hidden so it shows with no busy cursor and no jump. Detecting that the person is idle is not decided: the maintainer's rule is no polling ("when inert, inert").
- `mere-layout`, `mere-ui`: nothing for the scene itself.

## Rewrites proposed

Each is a proposal, with its reason, for the maintainer to give a spec or to refuse; none is made by the split.

1. **`Gfx` mixes 2D and 3D.** One trait uploads and draws both images and draw lists and meshes, so the contract depends on `mere-mesh`, and so does every crate that takes the contract, the component library included, though it never draws 3D. Proposal: a 2D surface (begin, end, images, draw lists) and a 3D surface (meshes) as two traits a backend implements, the contract taking 3D only where an application asks for it.
2. **`Launcher` sits in the contract.** Starting child processes and asking for a folder have nothing to do with the window. Proposal: leave it while it is the only system service besides the window; give it a layer of its own (system services) when a second one comes.
3. **`ImageId` lives in drawing and serves 3D.** A textured mesh borrows drawing's image handle, which is why `mere-mesh` depends on `mere-draw`. Proposal: keep it while images are uploaded the same way for both; move it to a shared place if 2D and 3D come to upload images differently.
4. **The component library's tests need the backend.** `mere-ui` takes `mere-win32` as a test dependency to read pixels, so its behaviour tests cannot run where the `windows` crate does not build. Proposal: split its tests into those that read the draw list (no backend) and those that read pixels.
5. **`mere-mesh` holds the camera.** The name says meshes, the crate is the whole 3D layer. Proposal: `mere-3d`, or keep `mere-mesh` and let a camera layer come apart when a second camera does.

## What the saver window added (2026-12-01)

Built on the branch `feat/saver-window`, for the program `demos/saver`; not yet seen on a live desktop.

- `mere-draw`: the dissolve (`Dissolve`, `TimesId`), plain data.
- `mere-app`: `Gfx::upload_times` and `Gfx::draw_dissolve`, so a backend draws the dissolve; the reopening of R13 in `docs/design.md` says why it is a built-in shader.
- `mere-win32`: the dissolve shader, `Renderer::for_composition` (per-pixel transparency through DirectComposition) and the saver window `run_saver` (over every display, topmost, pointer hidden, closed at the first raw input). The window kind is a function of the backend, as `run` and `run_with` are: the contract did not change for it, and the hidden pointer needed no `Cursor` of its own, since the saver window hides it always.
- Not done: idle detection and what must keep the saver from starting (calls, video); a glyph atlas (one text command per lit cell holds the frame time while the scene keeps few cells lit: 2.6 ms a frame at 4K with about 60 lit cells, 91 ms for all 14,400, on this machine's card).

## What the bricks of 2026-12-08 added

- `mere-draw`: the crisp polyline, made of plain filled rects (`crisp_cells` steps from pixel to pixel), so no backend changed.
- `mere-ui`: the point list editor, `Ui::right_pressed` and Delete in `CanvasKeys`; every measure of a widget moved into `tokens.rs`, held there by `tests/measures.rs`.
- `mere-win32`: the integer scale, with no change of the contract (the frame's `scale` is N); a new public field of `Frame`, `pixel`; the overlay window, whose loop repeats the saver's.
- `mere-measure`: a new crate, the sensor reader, with LibreHardwareMonitor and recorded traces as its sources.
- After them: the series graph in `mere-ui` (`series_graph`), on the crisp line cut at the plot's edge (`crisp_polyline_in` in `mere-draw`); it takes plain numbers, and the widgets demo feeds it through `mere-measure`, which `mere-ui` never takes.
