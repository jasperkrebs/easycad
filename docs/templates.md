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
- **Edit**, then tap a template: takes it out of the gallery. Its file stays (and is listed under
  `removed` in `index.json`), so projects made from it still open and still get its updates.

The same are commands (`makeTemplateDefault`, `saveAsTemplate`, `removeTemplate`,
`templateChanges` on `window.easycad`, `web/js/api.js`).

### How it gets published

The page can't write to the repository, so:
1. The app files the change as a GitHub issue labelled `template-change` through the AI proxy
   (`POST /template-change`, password-protected like the chat; `agent-proxy/worker.js`). The
   file travels compressed inside the issue (`web/js/template-changes.js`).
2. The **Template change** workflow (`.github/workflows/template-change.yml`) takes every open
   change from the owner, oldest first: applies it (`scripts/template-change.mjs`), checks that
   every template still opens and prints (`templates_tests`), commits it to `main` and runs CI
   there, which deploys. If CI fails, the commit is undone.
3. It answers on the issue ("live", or why not). The page shows each change as publishing, live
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
`templates_tests.rs` opens and prints whatever ships in `web/templates/`.

### Setup

Nothing beyond the feature requests' setup (`docs/feature-requests.md`): the proxy's
`GITHUB_TOKEN` (the `FEATURE_REQUEST_TOKEN` secret) files the issues, so it must belong to the
repository's owner; the workflow runs with the repository's own token.
