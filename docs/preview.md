# Preview of Brunos-branch

A draft of the app, built from `Brunos-branch`, to try before a pull request into `main`.

GitHub Pages has one site per repository and `main` owns this one, so the preview lives in a
second repository's Pages site. `.github/workflows/preview.yml` builds the web app on every push
to `Brunos-branch` (the same build as `ci.yml`, without its tests) and replaces the preview with
it. Nothing touches `main` or the live site.

- Address: `https://jasperkrebs.github.io/easycad-preview/`, the sketcher at `…/sketcher/`.
- A push shows up a few minutes later (the wasm build, then Pages).
- The Chat tab uses the live app's AI proxy, which accepts calls from the same `github.io` owner.

## Set up once

1. **The preview repository.** Create an empty public repository `jasperkrebs/easycad-preview`
   (another name or owner: set the repository variable `PREVIEW_REPO` here to `owner/name`).
   After the first published preview, in that repository: Settings → Pages → Source: "Deploy
   from a branch", branch `gh-pages`, folder `/ (root)`.
2. **The token.** A fine-grained personal access token with access only to the preview
   repository and the permission Contents: Read and write. Add it here as the repository
   secret `PREVIEW_TOKEN` (Settings → Secrets and variables → Actions).
3. **Run it:** push to `Brunos-branch`, or Actions → "Preview (Brunos-branch)" → Run workflow.

Without the secret the workflow still builds, leaves a notice and stays green.
