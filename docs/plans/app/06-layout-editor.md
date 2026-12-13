# 06 A layout editor: building chart layouts with guidance

Status: **E1–E5 done** (2026-12-13: E1–E3 in `7c3e2e1` and `4bb5096`; then E4 and E5). Planned 2026-12-12.
Recommendation B + C + D was chosen. Builds on chart layouts (views): the format is in
[the Chart layouts page](../../network-language/chart-layouts.md), the code in `apps/spikes-ui/src/chartView.ts`.

## What was built

- **The drawer** (`components/layout/LayoutEditor.tsx`): **Edit layout** beside Save layout, or a chart's pencil,
  opens it beside the Run page.
  - It's not modal, and is at most half the window wide, so the page (which draws from the draft) stays in view as
    the preview.
  - The left side lists General, Colours, and the charts in order, which can be moved, removed and added.
  - The right side shows the chosen section's form, with a **?** that opens the Chart layouts help at that section.
  - The footer has Save and Discard. A new layout's name is asked for there.
- **Guidance:**
  - Every selector shows what it picks in the built network (`12 neurons: inhibitory-0, …`), and has a **Pick**
    menu of populations and numbered name families (`SelectorField.tsx`).
  - A rate chart's groups show their sizes and name their overlaps. Each has a colour that colours its line and
    neurons alike.
  - Groups can be added one per population or one per name family, and coloured by palette, in colours the layout
    doesn't use yet (`ChartForm.tsx`).
  - Warnings are marked on their charts (`layoutHelpers.ts`).
- **Starting points:** **Start from** offers the default, by population, and one per family set: for engrams, *By
  engram* gives a line and colour per symbol (`layoutTemplates.ts`).
- **The Text tab** (E4): the draft as TOML in Monaco (`language/viewLanguage.ts`, over the pure `viewText.ts`):
  - It's applied as soon as it's valid. Save writes the text as typed, comments and all, until the form changes
    something.
  - Suggestions fit where the cursor is: the table's keys (a chart's by its type), a key's choices, table headers,
    and the network's populations and names inside a selector's quotes.
  - Hovering a key gives its help.
  - The error is shown below and marked at its key: `lineOfError` maps `viewErrorPath`'s key path to a line.
  - Escape there closes the editor's popups, not the drawer.
- **A new layout's scope** (open question 3, done): the name prompt, on the page and in the drawer
  (`NewLayoutForm.tsx`, over the pure `viewScope.ts`), offers this input file, input files like it (an editable
  glob, suggested from the name it shares with others), or any. It says which input files that covers and which keep
  an earlier entry's layout, and refuses a pattern that misses the selected input file. `saveView` takes the pattern.
- **A broken file:** **Fix in the editor** beside the Run page's layout error opens the Text tab on the file's own
  text, with the error marked. A valid edit becomes the draft, and Save writes it.
- **Run page side** (`activeView.ts`, `RunPage.tsx`, `ChartStack.tsx`, by the spikes-app session):
  - the draft store
  - `useActiveView` returns the draft while there is one
  - "modified" covers a differing draft
  - Save writes the draft, or the Text tab's text
- **Tests:** unit tests of the helpers and templates; `e2e/layout-editor.spec.ts` covers the whole flow. The chart
  layout fixtures are shared in `e2e/viewFixtures.ts`.

## Still to do

- **E5** is done: the Chart layouts page's [Editing the layout](../../network-language/chart-layouts.md#editing-the-layout)
  section.
- **Errors at their fields in the form:** the form can't hold an invalid layout, so a file's errors are fixed in the
  Text tab, marked at their key (above).
- **Templates from the input file:** groups from the sources' targets. Open question 4: deferred (2026-12-13).
  Sources often drive a whole layer and pick neurons by formula (engrams' `symbols` and `teacher`), where the name
  family templates already do better.

## The problem

A chart layout (`*.view.toml`) is written by hand today. The Run page can save its window, filter, 3D view and
stream settings, but not charts, groups or styles. Writing one means knowing:

- the format
- the network's neuron names
- regular expressions, for groups and colours

The engram layouts show what that costs. Colouring an assembly's cells and its rate line alike takes
`regex = "^(A|exc-([0-9]|[1-7][0-9]))$"`, and nothing tells you whether a group caught the cells you meant until you
run it.

An editor should make the common layouts quick and the unusual ones possible. It should also tell you, as you go,
what each choice picks out of *this* network.

## Ideas

### A. Edit on the Run page itself

Each chart gets a small toolbar:
- edit (a popover with its title, height, legend, bands, neurons and groups)
- move up or down
- remove

An **Add chart** menu sits between the charts.

The page is the preview: change a group and the line appears.

- **For:** direct, and no second view of the same thing.
- **Against:** the Run page is already busy. Popovers are cramped for a rate chart's groups, and there's no single
  place to see the styles or the whole layout.

### B. A layout editor drawer

**Edit layout** opens a drawer, like the help and notes drawers, beside the Run page, laid out like the Inputs page:
- **A list on the left:** the layout's charts in order, plus *Colours* and *Stream* entries. Drag to reorder;
  *Add chart* at the bottom.
- **The selected item's form on the right**, with guidance (below).
- **The Run page stays visible**, drawn from the draft, so every change shows at once.

**Save layout** writes the draft. **Discard** drops it.

- **For:** room for real forms and guidance. It's the same pattern as the Inputs page's source list and editor, and
  the page still previews live.
- **Against:** a new component of some size.

### C. A text editor with help

The view file in Monaco, as the Network page edits `.boo`:
- **Typing help:** completion for keys and values, and hover help taken from the Chart layouts page.
- **Errors as you type:** `parseView`'s messages, underlined at their key.
- **Neuron-name help:** the network's neuron names, populations and prefixes as completions inside selectors, and a
  hover on a selector showing how many neurons it matches.

- **For:** keeps comments and formatting, which saving otherwise loses. Suits people who like files.
- **Against:** still the format and regular expressions to learn. The least guidance.

### D. Starting points

A new layout shouldn't start empty. *New layout* offers:
- **Default:** today's charts.
- **By population:** a rate line and a colour per population, and a raster of all of them.
- **By name pattern:** the app finds a numbered family in the names (`engram-L-0..7`, `engram-T-0..7`, … →
  `engram-(L|T|…)-`). It proposes one group and one colour per member: the engrams layout in one step.
- **Assemblies from the input file:** groups from the input sources' targets (encode-A's neurons become group
  A), with bands for those sources.
- **Copy from another layout** in the project.

## Recommendation

**B, with C as a second tab and D for new layouts.**

- **The drawer (B) is the main editor.** It has the room for guidance, and live preview comes free because the page
  draws from the draft.
- **A *Text* tab (C) shows the same draft as TOML.** Editing either updates the other. Saving from the text tab
  writes the text as typed, so comments survive. Once the form has changed something, saving re-writes the file,
  with a warning, as Save layout does now.
- **New layouts start from D's choices**, and the suggestions stay available later (*Add groups by population*,
  *Add groups by name pattern*).

A is worth borrowing for one thing: a small **edit** button on each chart that opens the drawer at that chart.

## The guidance

What makes it an editor that helps, rather than a form of the file's keys:

- **Live counts:** every neuron selector shows how many neurons it matches and the first few names (`12 neurons:
  inh-0, inh-1, … inh-11`). The Run page's "Show neurons" field already counts its matches; reuse it.
- **Groups explained:**
  - each rate group shows its size
  - overlaps are named: *B and C share 20 neurons, which count in both*
  - a group that matches nothing is flagged
- **Pick, don't type:** selectors can be picked from the network's populations and name families. The regular
  expression is built for you and shown, so it can be edited if wanted.
- **Colours:** a colour picker per rule, and *Colour by palette* to give each group the next colour of a
  categorical palette. Optionally a dark-theme colour, suggested automatically.
  - **One colour for a group and its neurons:** a group can be coloured directly, and the editor writes the
    combined rule (`^(A|exc-…)$`), so nobody writes that by hand.
- **Warnings that explain:**
  - a raster with more neurons than its row limit, and which are left out
  - grouped rates on a network big enough that the engine sends only per-region counts, so they'll show nothing
  - a band source whose formula is sampled on its first channel only
  - a regular expression rejected as possibly slow, with the reason
- **Help in place:** each section's **?** opens the Chart layouts page at that section. The help drawer would need
  to accept a heading as well as a page.
- **Errors at the field:** `parseView`'s messages are attached to the field they name, not shown as one line.

## Design notes

- **The draft:** the drawer edits a `ChartView` draft in the store, and the Run page draws from it while the drawer
  is open. "Modified" then covers charts and styles too, not just the four settings it tracks now.
- **Text and form in step:**
  - form → text: `serializeView`
  - text → form: `parseView`, applied only when the text parses
  - while the text has errors, the form shows the last good draft and the error
- **Selector support:** a small helper module, pure and unit-tested, that gives a selector's matches, finds name
  families, and builds regexes from picked names and ranges. `chartView.ts` and `neuronMatch.ts` keep the format and
  the matching.
- **Without a network built:** counts and pickers need the network's names. Before a build, the editor still edits,
  and says the counts will show once the network is built.
- **Ownership:** `RunPage.tsx` and `chartView.ts` are spikes-app's. The drawer, the helper module, the templates and
  the docs can be built alongside, as the chart-layout phases were.

## Phases

- **E1: the drawer with forms.**
  - **What it does:** charts list (add, remove, reorder), each chart type's form, the colours and stream sections,
    live preview from the draft, Save and Discard. Errors attached to their fields.
  - **Tests:** e2e tests that build a layout from the default one and save it.
- **E2: guidance.**
  - **What it adds:** live counts, group sizes and overlaps, pickers for populations and name families, palette
    colouring, colouring a group and its neurons together, the warnings, and **?** links into the help.
  - **Tests:** unit tests for the selector helpers.
- **E3: starting points.**
  - **What it adds:** *New layout* with the templates, and *Add groups by …* at any time.
  - **Tests:** the engrams and engram-ei layouts can be rebuilt from templates.
- **E4: the text tab.** Monaco with completions, hover help and errors; kept in step with the form; saving the text
  keeps comments.
- **E5: docs.** The Chart layouts page gets an "Editing on the Run page" section.

E1 and E2 give most of the value. E3 makes new layouts fast. E4 is for people who edit files.

## Open questions

Answered: 1, a drawer, for the live preview. 2, the text tab came with the form; saving its text keeps comments.
3, yes: the name prompt chooses the input files. 4, deferred.

1. **Drawer or page?** The drawer keeps the Run page visible for preview. A separate Layouts page would have more
   room but no live preview.
2. **Text tab now or later?** Without it, editing in the drawer loses a hand-edited file's comments on save.
3. **Should the editor create the `[[views]]` mapping too?** For example "use this layout for all input files
   matching `learn-and-recall*`", not just the current pair.
4. **Templates from the input file (D, last choice):** worth it? They need each source's targets mapped to groups,
   which is easy for prefix and regex targets but not for sets.
