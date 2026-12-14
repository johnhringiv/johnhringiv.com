# Icons

Every icon the site uses, as committed SVGs. `scripts/generate_sprite.py` builds
`www/generated/sprite.svg` from the ones the pages reference (the server lists them:
`site --manifest`); a referenced name with no SVG here fails the build.

To add an icon, put its SVG here as `<name>.svg`, reference it (`{{ c.icon("name") }}`
in a template, `icon("name")` in `server/src`, or a research link's `icon`), add a row
below, and rerun the script. Colour must come from `fill`/`stroke` attributes: the
script strips inline `style` and refuses a `<style>` element (the sprite's CSP allows no
inline styles), and gradient logos need a solid fallback layer for Safari (see CLAUDE.md,
"Icon System"). Ids inside an icon (gradients) get the icon's name as a prefix in the
sprite, so two icons can use the same id. svgo optimises each icon on the way in and drops a default
black fill, so a plain black logo takes the text colour.

| Icons                                                                                                                                                                                       | Source                                                                                  | License                                                                           |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| chat-square-text, code-slash, cpu, envelope, exclamation-triangle, file-earmark-pdf, gear, geo-alt, globe2, gpu-card, hdd-network, lightbulb, moon-stars-fill, robot, shield-lock, sun-fill | [Bootstrap Icons](https://icons.getbootstrap.com/) 1.11.3                               | MIT, [licenses/bootstrap-icons-MIT.txt](licenses/bootstrap-icons-MIT.txt)         |
| acmdl, arxiv, google-scholar, springer, wiley                                                                                                                                               | [Academicons](https://github.com/jpswalsh/academicons) (commit 6b46772)                 | SIL OFL 1.1, [licenses/academicons-OFL-1.1.txt](licenses/academicons-OFL-1.1.txt) |
| github-icon, gitlab-icon, rust, twitter                                                                                                                                                     | [gilbarbara/logos](https://github.com/gilbarbara/logos) (commit de2c1f9)                | CC0 1.0, [licenses/gilbarbara-logos-CC0.txt](licenses/gilbarbara-logos-CC0.txt)   |
| c, cipher-wheel, claude-icon, instagram-icon, linkedin-icon, lm-studio-icon, ollama-icon, python, qwen-icon, reddit-icon, rss-icon, usenix                                                  | Added or edited for this site (several are layered versions of vendor logos for Safari) | Logos remain their owners' trademarks                                             |

For AI-vendor logos, [@lobehub/icons-static-svg](https://www.npmjs.com/package/@lobehub/icons-static-svg)
(MIT) has plain SVGs, e.g. `https://unpkg.com/@lobehub/icons-static-svg/icons/claude-color.svg`.
