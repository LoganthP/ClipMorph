# ClipMorph — UI/UX and Motion Specification

## Product feel

A refined, friendly desktop productivity workspace: tactile but not toy-like, premium but not sterile, information-dense without clutter. The interface should feel coherent with the craft of IconMorph while being recognisably ClipMorph.

## Brand tokens

- Forest: `#24372F`
- Ivory: `#F7F5EF`
- Teal: `#69B8AE`
- Coral: `#E98F72`
- Sage: `#AFC6B2`
- Secondary text: muted forest-grey
- Dark theme: forest-black surfaces with ivory text and accessible teal/coral accents.

Use colour tokens rather than hard-coded values. Verify contrast for all text, icons and focus states.

## Layout

- Compact top brand bar with ClipMorph mark and wordmark.
- Horizontal workspace navigation: Overview, Clips, Collections, Colours, Privacy.
- Global search/command button with `Ctrl/Cmd + K`.
- Main workspace with a clip list and contextual detail inspector.
- Inspector can collapse to give the list more room.
- No permanently expanded bulky left navigation.
- Keep settings accessible from the top bar.
- Responsive behavior for smaller windows: inspector becomes a drawer, filters collapse into a popover, actions remain reachable.

## Screen composition

### Overview
- Monitoring status card with Pause/Resume and Private Mode.
- Search entry point.
- Recent clip list.
- Pinned items.
- Privacy status and retention summary.
- Empty state with a clear manual-capture action.

### Clips
- Search field.
- Type chips and date/source filters.
- Virtualised list.
- Content-aware preview rows.
- Multi-select toolbar.
- Context menu and keyboard shortcuts.

### Detail inspector
- Text/code/image/colour preview.
- Copy, pin, favourite, tag, collection, translate, mask and delete actions.
- Source/time metadata.
- Sensitive-content banner when relevant.

### Privacy
- Explicit monitoring toggle and consent explanation.
- App exclusions.
- Private Mode.
- Retention.
- Vault lock state.
- Encrypted backup.
- Clear-history action.

## Motion timings

| Interaction | Timing |
|---|---:|
| Tab/page transition | 160–220 ms |
| Inspector drawer | 180–240 ms |
| Search palette | 160–200 ms |
| Clip insertion | 120–180 ms |
| Toast | 160–200 ms |
| Small hover/press | 100–140 ms |

Use opacity and small translations, layout animation for reordering and restrained spring behavior. Avoid large parallax, endless pulsing, noisy gradients, excessive blur and animations that slow down bulk work.

## Accessibility and polish

- Full keyboard navigation and shortcut hints.
- Visible focus ring.
- Screen-reader labels.
- Semantic buttons and headings.
- Contrast at WCAG 2.2 AA.
- Reduced motion.
- Loading, empty, error, unsupported and permission-denied states.
- Tooltips for unfamiliar controls.
- Destructive actions require confirmation.
- No fake progress bars; show actual stage/progress or indeterminate activity.
