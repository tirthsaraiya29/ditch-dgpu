# Website

The Ditch dGPU project site is a lightweight, static website published with GitHub Pages.

- Target URL (after GitHub Pages activation): https://tirthsaraiya29.github.io/ditch-dgpu/
- Source branch for this redesign: `website`
- Publishing workflow: `.github/workflows/pages.yml`
- Entry point: `index.html`

## Product-accuracy policy

This repository currently documents an early-stage architecture and design direction. The website must distinguish intended architecture from implemented and validated software.

Do not add download buttons, compatibility promises, performance numbers, screenshots of a non-existent application, or claims of working features until they are supported by code, repeatable tests, and documented release evidence.

The hero architecture, memory map and interface previews are expressly labelled conceptual. Hardware paths are design targets, not confirmed compatibility.

## Publishing

The GitHub Actions workflow builds no framework bundle: it uploads the repository's static site files directly to GitHub Pages. The repository's Pages publishing source must be set to **GitHub Actions** before the first deployment. Initial activation requires a repository administrator and cannot be performed by this workflow's default `GITHUB_TOKEN`.

To activate it, open **Repository Settings → Pages → Build and deployment → Source** and select **GitHub Actions**. Then run the **Publish Ditch dGPU website** workflow from the Actions tab (or push a site change to `website` or `main`). The workflow uses the official `actions/configure-pages`, `actions/upload-pages-artifact`, and `actions/deploy-pages` actions.

## Design references

The site uses the information hierarchy and technical clarity of OpenRouter, the typographic restraint and developer focus of OpenCode, and the product-led storytelling of Tiiny AI as high-level inspiration. All site copy, diagrams, marks, layouts and styling are original to Ditch dGPU.
