# Templates: the gallery, and changing them from the app

The templates are recipes in `web/templates/`, listed in `web/templates/index.json` (their order
and names in the gallery). They ship with the app: every push to `main` deploys them.

## The Templates page

**Templates** (on the Settings tab) opens a page with every template as a picture of its default
toolpath, its name underneath. Tapping one starts a new project from it (asking first if the
open project has unsaved changes). The pictures are drawn in the app: each template runs once in
an engine of its own, and the picture is kept on the device until the template changes.

## Changing templates from the app

From the same page, for everyone who uses the app:
- **Make these settings the default of "X"** (when the project came from template X): asks
  first. If the recipe itself was changed too (by the chat or by hand), it asks whether to
  publish only the setting values (onto the template's current recipe) or the values and the
  recipe changes. The printer settings go with it either way.
- **Save as new template:** under a name of its own.
- **Save as variant of "X":** a copy under a name of its own that remembers X (`"parent"` in
  `index.json`). The gallery shows it right after X ("variant of X"). It changes on its own:
  X stays as it is.
- **Merge into "X"** (when the project came from a variant): the same as making these settings
  X's defaults (only the values, or with the recipe changes; the recipe keeps X's name), and
  optionally takes the variant out after.
- **Edit**, then tap a template: its panel, with
  - **History:** every version of its file, newest first (the repository's history, read from
    GitHub's public API, no password). **Open** starts a project from that version (as it was
    then; the app then offers the newest version, as for any older project). **Restore** makes
    that version the default again, as a new version, so nothing in the history is lost.
  - **Take out of the gallery:** its file stays (listed under `removed` in `index.json`), so
    projects made from it still open and still get its updates. Its variants then stand alone.

The same are commands on `window.easycad` (`web/js/api.js`): `makeTemplateDefault`,
`saveAsTemplate(name, { variant })`, `mergeVariant({ recipe, remove })`, `removeTemplate`,
`templateHistory(id)`, `openTemplateVersion(id, sha)`, `restoreTemplateVersion(id, sha)`,
`templateChanges`.

Variants are the app's branches: real git branches wouldn't help, since only `main` is
deployed. Trying a variant on a preview site before it goes live is not built (it would publish
to the pull-request preview instead).

### How it gets published

The page can't write to the repository, so:
1. The app files the change as a GitHub issue labelled `template-change` through the AI proxy
   (`POST /template-change`, password-protected like the chat; `agent-proxy/worker.js`). The
   file travels compressed inside the issue (`web/js/template-changes.js`).
2. The **Template change** workflow (`.github/workflows/template-change.yml`) takes every open
   change from the owner, oldest first: applies it (`scripts/template-change.mjs`), checks that
   every template still opens, prints, makes its files and starts on the bed (the
   `every_template_*` tests), commits it to `main` and runs CI there, which deploys. If CI fails,
   the commit is undone. The check doesn't judge the settings: overhangs and the like are the
   app's warnings, shown while designing.
3. It answers on the issue ("live", or why not, in the failed check's own words:
   `scripts/template-refusal.mjs`). The page shows each change as publishing, live
   or not published, and picks up the new template list once it's live.

It takes a few minutes (CI and the deploy). The app stays usable meanwhile.

**Two people at once:** a project is always its own copy (kept on the device, saved as a file),
so a template changing never changes anyone's open project. When someone opens a project whose
template changed since, the app offers to update it to the new version, keeping its setting
values (`findTemplateUpdate` in `web/js/app.js`); saying no keeps theirs. Two changes filed at
the same time are published one after the other.

### Tests

The tests that need a particular template's recipe and defaults read frozen copies in
`fixtures/templates/` (see its README), so changing defaults from the app never breaks a test.
In `templates_tests.rs`, the `every_template_*` tests open and print whatever ships in
`web/templates/`; the stricter ones (sliders off by default, nothing hanging in the first layers)
read the frozen copies too. A new recipe of ours needs a copy there to get those.

### Setup

Nothing beyond the feature requests' setup (`docs/feature-requests.md`): the proxy's
`GITHUB_TOKEN` (the `FEATURE_REQUEST_TOKEN` secret) files the issues, so it must belong to the
repository's owner; the workflow runs with the repository's own token.
