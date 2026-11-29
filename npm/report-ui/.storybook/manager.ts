import { addons } from "storybook/manager-api";

// Give the canvas room by default. Reviewers can open the addon panel from the toolbar.
addons.setConfig({ showPanel: false });
