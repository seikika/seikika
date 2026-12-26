import { satteri } from '@astrojs/markdown-satteri';

/**
 * The site's Markdown processor, new for each reading of the configuration: Starlight adds its plugins
 * to it, so one shared across dev-server restarts would collect them twice. Smart punctuation also reaches a `<code>` element written as HTML,
 * where a dash or an ellipsis breaks the command a reader copies (#582). Type those characters.
 */
export const createProcessor = () => satteri({
  features: { smartPunctuation: { quotes: true, dashes: false, ellipses: false } },
});
