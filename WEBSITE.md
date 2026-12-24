# Ditch dGPU website

A lightweight, dependency-free static landing page served from the repository root.

## Preview

Serve the repository root with any static HTTP server. For example:

```sh
python -m http.server 4173
```

Open `http://localhost:4173`.

## Files

- `index.html` — semantic landing page and product architecture explanation.
- `assets/site.css` — responsive design system, layout and reduced-motion support.
- `assets/site.js` — accessible mobile navigation.
- `favicon.svg` — project mark.
- `site.webmanifest` — web app metadata.
- `robots.txt` — crawler policy.

## Accuracy

This website intentionally presents Ditch dGPU as an early-stage project. It distinguishes intended architecture from released functionality. The repository currently has no application implementation, validated hardware compatibility matrix, stable release artifacts or user installation steps. Update these claims only after implementation and reproducible verification.

## Deployment

The site is static and requires no build command or environment variables. On Vercel, use the repository root as the project root, Framework Preset **Other**, and leave Build Command and Output Directory empty/default for static serving. Configure the final canonical URL and social preview only after a production domain is selected.
